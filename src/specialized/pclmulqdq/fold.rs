//! The kernels in safe code: from a CRC to the next one, and from an accumulator to the next one
//! for a `Hasher` that takes its input in pieces. An accumulator holds the input so far as 128
//! unreduced bits. Reducing it after each piece would take three multiplies, one after another.
//!
//! - A kernel does the same work for every length in its range, with keys and masks that it looks
//!   up by length. So when lengths vary, the CPU has few branches to guess wrong.
//! - Each vector folds straight to the end of the input with the keys for its own distance, so no
//!   fold waits for another. Longer input takes streams of vectors, which do that after their last
//!   turn.
//! - The CRC or accumulator of the input before goes in last: a call that waits for it doesn't wait
//!   for every fold of its own input.
//! - Neither inversion of a CRC is a step of its own. What the two add is the CRC of as many zeros,
//!   which a table has by length. A constant on the first or last bytes of the input does the same.
//!
//! Every function here is safe. From Rust 1.87, an intrinsic is safe to call in a function that
//! enables its target features, and `build.rs` compiles this module only from there. To call one of
//! these from outside is still unsafe, as the CPU might lack the features: `State::dispatch` does
//! that.
#![forbid(unsafe_code)]
// `build.rs` gates the `VPCLMULQDQ` intrinsics to rustc >= 1.89.
#![allow(clippy::incompatible_msrv)]

use super::super::tables::{by_bytes, gather, new_by_bytes, over, take_back, Lines, LATE, ZEROS};
use super::arch;
use super::{State, BARRETT_G, BARRETT_MU};
use crate::table::CRC32_TABLE;

const FOLD_128: u128 = over(16);
/// The keys that fold a vector 64 bytes on.
const TURN_64: u128 = over(64);

/// The most whole vectors that go straight to the end of an input, each with its own keys. More
/// take the kernel that folds four vectors at a time.
const SHORT: usize = 16;

/// The most bytes that `fold_tail` takes: four vectors.
pub(super) const TAIL: usize = 64;

/// The most bytes, plus one, after which a CRC state can go in last. Longer input takes so many
/// turns that waiting for them costs little.
pub(super) const NEAR_MAX: usize = 16 * LATE.len();

/// The longest input that `crc_mid` takes.
pub(super) const MID_MAX: usize = 1023;

/// The most whole vectors that `Tables::keys` has the keys for: the first of four vectors of 512
/// bits with up to 64 bytes after them, for `barrett`, which takes 8 bytes more.
const FAR: usize = 19;

/// The entries of `Tables::keys` for one remainder of a byte count by 16.
const ROW: usize = FAR + 4;

/// Where `Tables::keep` starts to keep bytes: halfway through a cache line, where no mask of up to
/// 32 bytes straddles two.
const KEEP: usize = 256 + 96;

/// What kernels look up by length, in one static, so that one address finds it all. With this
/// alignment, no mask of up to 64 bytes straddles two memory pages, which takes 100 cycles before
/// Skylake.
#[repr(C, align(256))]
struct Tables {
    /// `keep[KEEP - m + n..][..m]` is the mask that keeps the last `n` bytes of `m`, up to 256.
    keep: [u8; KEEP + 256],
    /// `rows[n - 17]` is for `up_to_64` with `n` bytes: the keys for the first two vectors, or zero
    /// for one that is also the last, then the masks that keep of the last two only the bytes after
    /// those.
    rows: [[u128; 4]; 48],
    /// `zeros[n - 17]` is the CRC of `n` zeros.
    zeros: [u32; 112],
    /// The keys that fold a vector forward by each count of bytes, up to `FAR` vectors and 15
    /// bytes, where `keys_at` finds them. Those for `n` bytes are followed by those for 16 bytes
    /// fewer, then 32 and so on, and by zeros where that leaves none.
    ///
    /// The first entry and the last ones only pad, which spares bounds checks. In bytes, finding a
    /// row takes three instructions fewer.
    keys: [u8; 16 * (16 * ROW + FAR)],
    /// `far[i]` has the keys that fold a vector 256 `i` bytes on.
    far: [u128; 16],
    /// `tiny[n]` is for `n` bytes, up to 15: the `pshufb` mask for `bytes_at_top`, then the keys
    /// that fold a vector over them.
    tiny: [[[u8; 16]; 2]; 16],
}

static TABLES: Tables = Tables {
    keep: table!(KEEP + 256, i from KEEP => 0xFF),
    rows: {
        let mut rows = [[0; 4]; 48];
        let mut n = 17;
        while n <= TAIL {
            let row = &mut rows[n - 17];
            row[0] = over(n as isize - 8);
            if n > 32 {
                row[1] = over(n as isize - 24);
            }
            let kept = if n > 32 { n - 32 } else { n - 16 };
            row[3] = !0 << (8 * (16 - if kept < 16 { kept } else { 16 }) % 128);
            if kept > 16 {
                row[2] = !0 << (8 * (32 - kept) % 128);
            }
            n += 1;
        }
        rows
    },
    zeros: table!(112, i from 0 => ZEROS[i + 17]),
    keys: {
        let mut keys = [0; 16 * (16 * ROW + FAR)];
        let mut n = 1;
        while n < 16 * (FAR + 1) {
            let (_, entry) = keys.split_at_mut(keys_at(n));
            let (entry, _) = entry.split_at_mut(16);
            entry.copy_from_slice(&over(n as isize).to_le_bytes());
            n += 1;
        }
        keys
    },
    far: table!(16, i from 0 => over(256 * i as isize)),
    tiny: gather(8),
};

/// `ALIGN[n]` is for `next_16` with `n` bytes.
static ALIGN: Lines<[Align; 17]> = Lines({
    let mut align = [Align {
        gather: [0x80; 16],
        zeros: 0,
        over: tables(4),
    }; 17];
    let mut n = 4;
    while n <= 16 {
        let mut i = 0;
        while i < n {
            // They load the last 8 bytes to 0 and the first 8 to 8, or if there are fewer than 8,
            // the first 4 to 0 and the last 4 to 4.
            align[n].gather[(24 - n + i) % 16] = if n <= 8 && i < 4 {
                i
            } else if n > 8 && i < 8 {
                8 + i
            } else {
                8 + i - n
            } as u8;
            i += 1;
        }
        align[n].zeros = ZEROS[n];
        align[n].over = tables(n);
        n += 1;
    }
    align
});

#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct Align {
    /// The `pshufb` mask that puts the bytes in their order, with the last 8 in the low half of a
    /// vector and those before at the end of the high half, and zeroes the rest.
    gather: [u8; 16],
    /// The CRC of as many zeros.
    zeros: u32,
    /// The tables that move a CRC over as many zeros.
    over: &'static [[u32; 256]; 4],
}

/// The tables that move a CRC over `n` zeros, 4 to 16.
const fn tables(n: usize) -> &'static [[u32; 256]; 4] {
    match CRC32_TABLE.split_at(n - 4).1.split_first_chunk::<4>() {
        Some((tables, _)) => tables,
        None => panic!(),
    }
}

/// Generates `fold` and `fold_onto` for the vectors `V`.
macro_rules! folds {
    ($features:literal $clmul:ident $xor:ident) => {
        /// `a` folded forward by `keys`: the sum of the products of their low and high halves.
        #[inline]
        #[target_feature(enable = $features)]
        pub fn fold(a: V, keys: V) -> V {
            arch::$xor(arch::$clmul(a, keys, 0x00), arch::$clmul(a, keys, 0x11))
        }

        /// `a` folded forward by `keys`, onto `b`.
        #[inline]
        #[target_feature(enable = $features)]
        pub fn fold_onto(a: V, b: V, keys: V) -> V {
            let t1 = arch::$clmul(a, keys, 0x00);
            let t2 = arch::$clmul(a, keys, 0x11);
            arch::$xor(arch::$xor(b, t1), t2)
        }
    };
}

/// Vectors of 128 bits.
mod xmm {
    use super::arch;
    pub use arch::{__m128i as V, _mm_and_si128 as and, _mm_xor_si128 as xor};

    pub const BYTES: usize = 16;

    folds!("pclmulqdq,sse2" _mm_clmulepi64_si128 _mm_xor_si128);

    /// The first `BYTES` of `bytes`: one load.
    #[inline]
    #[target_feature(enable = "sse2")]
    pub fn load(bytes: &[u8]) -> V {
        splat(u128::from_le_bytes(bytes[..16].try_into().unwrap()))
    }

    /// `k` in each lane of 128 bits.
    #[inline]
    #[target_feature(enable = "sse2")]
    pub fn splat(k: u128) -> V {
        arch::_mm_set_epi64x((k >> 64) as i64, k as i64)
    }

    /// `x` with zeros above.
    #[inline]
    #[target_feature(enable = "sse2")]
    pub fn widen(x: V) -> V {
        x
    }

    /// The exclusive or of the lanes, and the last lane: here there is one.
    pub use {widen as narrow, widen as top};

    /// The sum of `a` and `b`, each folded forward by its keys, which are in `keys` in that order.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    pub fn fold_two(a: V, b: V, keys: &[u8]) -> V {
        xor(fold(a, load(keys)), fold(b, load(&keys[16..])))
    }

    /// The sum of `a`, `b` and `c`, each folded forward by its keys, which `keys` has in this
    /// order.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    pub fn fold_three(a: V, b: V, c: V, keys: &[u8]) -> V {
        xor(fold_two(a, b, keys), fold(c, load(&keys[32..])))
    }
}

/// Vectors of 256 bits, with the same functions.
#[cfg(stable_vpclmulqdq)]
mod ymm {
    use super::{arch, xmm};
    pub use arch::_mm256_zextsi128_si256 as widen;
    pub use arch::{__m256i as V, _mm256_and_si256 as and, _mm256_xor_si256 as xor};

    pub const BYTES: usize = 32;

    folds!("avx2,vpclmulqdq" _mm256_clmulepi64_epi128 _mm256_xor_si256);

    #[inline]
    #[target_feature(enable = "avx")]
    pub fn load(bytes: &[u8]) -> V {
        arch::_mm256_set_m128i(xmm::load(&bytes[16..32]), xmm::load(&bytes[..16]))
    }

    #[inline]
    #[target_feature(enable = "avx")]
    pub fn splat(k: u128) -> V {
        arch::_mm256_set_m128i(xmm::splat(k), xmm::splat(k))
    }

    #[inline]
    #[target_feature(enable = "avx2")]
    pub fn narrow(v: V) -> xmm::V {
        xmm::xor(arch::_mm256_castsi256_si128(v), top(v))
    }

    #[inline]
    #[target_feature(enable = "avx2")]
    pub fn top(v: V) -> xmm::V {
        arch::_mm256_extracti128_si256(v, 1)
    }

    #[inline]
    #[target_feature(enable = "avx2,vpclmulqdq")]
    pub fn fold_two(a: xmm::V, b: xmm::V, keys: &[u8]) -> xmm::V {
        narrow(fold(arch::_mm256_set_m128i(b, a), load(keys)))
    }

    #[inline]
    #[target_feature(enable = "avx2,vpclmulqdq")]
    pub fn fold_three(a: xmm::V, b: xmm::V, c: xmm::V, keys: &[u8]) -> xmm::V {
        xmm::xor(fold_two(a, b, keys), xmm::fold(c, xmm::load(&keys[32..])))
    }
}

/// Vectors of 512 bits.
#[cfg(stable_vpclmulqdq)]
mod zmm {
    use super::{arch, xmm, ymm};
    pub use arch::_mm512_zextsi128_si512 as widen;
    pub use arch::{__m512i as V, _mm512_and_si512 as and, _mm512_xor_si512 as xor};

    pub const BYTES: usize = 64;

    folds!("avx512f,vpclmulqdq" _mm512_clmulepi64_epi128 _mm512_xor_si512);

    #[inline]
    #[target_feature(enable = "avx512f")]
    pub fn load(bytes: &[u8]) -> V {
        join(ymm::load(&bytes[..32]), ymm::load(&bytes[32..64]))
    }

    /// `x` in each lane.
    #[inline]
    #[target_feature(enable = "avx512f")]
    pub fn spread(x: xmm::V) -> V {
        arch::_mm512_broadcast_i32x4(x)
    }

    /// `v` with `x` in its last lane.
    #[inline]
    #[target_feature(enable = "avx512f")]
    pub fn with_top(v: V, x: xmm::V) -> V {
        arch::_mm512_inserti32x4(v, x, 3)
    }

    /// `low` and `high` as one vector.
    #[inline]
    #[target_feature(enable = "avx512f")]
    pub fn join(low: ymm::V, high: ymm::V) -> V {
        arch::_mm512_inserti64x4(arch::_mm512_castsi256_si512(low), high, 1)
    }

    #[inline]
    #[target_feature(enable = "avx512f")]
    pub fn splat(k: u128) -> V {
        arch::_mm512_broadcast_i32x4(xmm::splat(k))
    }

    #[inline]
    #[target_feature(enable = "avx512f,avx2")]
    pub fn narrow(v: V) -> xmm::V {
        let high = arch::_mm512_extracti64x4_epi64(v, 1);
        ymm::narrow(ymm::xor(arch::_mm512_castsi512_si256(v), high))
    }

    #[inline]
    #[target_feature(enable = "avx512f")]
    pub fn top(v: V) -> xmm::V {
        arch::_mm512_extracti32x4_epi32(v, 3)
    }

    /// The keys of the fourth lane don't matter: it is zero.
    #[inline]
    #[target_feature(enable = "avx512f,avx2,vpclmulqdq")]
    pub fn fold_three(a: xmm::V, b: xmm::V, c: xmm::V, keys: &[u8]) -> xmm::V {
        let low = arch::_mm512_zextsi256_si512(arch::_mm256_set_m128i(b, a));
        narrow(fold(arch::_mm512_inserti32x4(low, c, 2), load(keys)))
    }
}

use xmm::{fold_onto, load, splat as keys};

/// The keys that fold a vector `i` vectors forward, 1 to `FAR`.
#[inline]
#[target_feature(enable = "sse2")]
fn forward(i: usize) -> arch::__m128i {
    load(&TABLES.keys[keys_at(16 * i)..])
}

/// An accumulator as an argument or a result, where the compiler passes vectors in registers.
#[cfg(vectors_in_registers)]
mod passed {
    use super::{arch, fold_fixed, over, xmm};

    pub type Passed = arch::__m128i;

    #[inline]
    #[target_feature(enable = "sse2")]
    pub fn pass(x: arch::__m128i) -> Passed {
        x
    }

    /// The accumulator `x` folded forward by `keys`, onto `sum`.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    pub fn fold_in(x: Passed, sum: arch::__m128i, keys: arch::__m128i) -> arch::__m128i {
        arch::_mm_xor_si128(sum, xmm::fold(x, keys))
    }

    /// The accumulator `x` folded onto `vector`, the next 16 bytes. With the keys of `fold_in`, the
    /// compiler would join both ends of `fold_16`, and this one would take a jump more.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    pub fn fold_one(x: Passed, vector: arch::__m128i) -> arch::__m128i {
        arch::_mm_xor_si128(vector, fold_fixed(x, over(16)))
    }

    #[inline]
    #[target_feature(enable = "sse2")]
    pub fn whole(x: Passed) -> arch::__m128i {
        x
    }
}

/// An accumulator as an argument or a result: its low and its high half. The compiler would pass a
/// vector through memory, and the next call waits for the accumulator. Floats go in registers.
#[cfg(not(vectors_in_registers))]
mod passed {
    use super::{arch, forward};

    pub type Passed = (f64, f64);

    #[inline]
    #[target_feature(enable = "sse2")]
    pub fn pass(x: arch::__m128i) -> Passed {
        let x = arch::_mm_castsi128_pd(x);
        let high = arch::_mm_unpackhi_pd(x, x);
        (arch::_mm_cvtsd_f64(x), arch::_mm_cvtsd_f64(high))
    }

    /// The vector whose low half is `half`.
    #[inline]
    #[target_feature(enable = "sse2")]
    fn low(half: f64) -> arch::__m128i {
        arch::_mm_castpd_si128(arch::_mm_set_sd(half))
    }

    /// The accumulator `x` folded forward by `keys`, onto `sum`: the high half last, as it's ready
    /// last.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    pub fn fold_in(x: Passed, sum: arch::__m128i, keys: arch::__m128i) -> arch::__m128i {
        let sum = arch::_mm_xor_si128(sum, arch::_mm_clmulepi64_si128(low(x.0), keys, 0x00));
        arch::_mm_xor_si128(sum, arch::_mm_clmulepi64_si128(low(x.1), keys, 0x10))
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    pub fn fold_one(x: Passed, vector: arch::__m128i) -> arch::__m128i {
        fold_in(x, vector, forward(1))
    }

    #[inline]
    #[target_feature(enable = "sse2")]
    pub fn whole(x: Passed) -> arch::__m128i {
        arch::_mm_unpacklo_epi64(low(x.0), low(x.1))
    }
}

use passed::{fold_in, fold_one, whole};
pub(super) use passed::{pass, Passed};

/// `fold_16` for 1 to 15 bytes, which no vector load can take.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,ssse3,sse4.1")]
fn fold_tiny(x: Passed, data: &[u8]) -> Passed {
    let [gather, keys] = &TABLES.tiny[data.len() % 16];
    pass(fold_in(x, bytes_at_top(data, gather), load(keys)))
}

/// Zeros.
#[inline]
#[target_feature(enable = "sse2")]
pub(super) fn nothing() -> Passed {
    pass(arch::_mm_setzero_si128())
}

/// An accumulator that holds the input whose CRC is `crc`. The inverse of a CRC goes onto the first
/// four bytes after its input, and this folds those back by a vector: x^(2^32 - 1) is 1 modulo
/// p(x), so back is forward by the rest.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
pub(super) fn begin(crc: u32) -> Passed {
    const BACK: u64 = over(-16) as u64;
    pass(arch::_mm_clmulepi64_si128(
        arch::_mm_cvtsi32_si128(!crc as i32),
        arch::_mm_set_epi64x(0, BACK as i64),
        0x00,
    ))
}

/// `begin` with the 16 bytes after that input.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
pub(super) fn start(crc: u32, first: &[u8; 16]) -> Passed {
    pass(arch::_mm_xor_si128(
        load(first),
        arch::_mm_cvtsi32_si128(!crc as i32),
    ))
}

/// `start` for 4 to 15 bytes.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,ssse3,sse4.1")]
pub(super) fn start_tiny(crc: u32, data: &[u8]) -> Passed {
    /// The 16 bytes from `n` are the `pshufb` mask that moves the low 4 bytes of a vector to where
    /// `n` bytes at the top of one start.
    static PLACE: [u8; 32] = [
        0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
        0x80, 0, 1, 2, 3, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ];
    let n = data.len() % 16;
    let crc = arch::_mm_shuffle_epi8(arch::_mm_cvtsi32_si128(!crc as i32), load(&PLACE[n..]));
    pass(arch::_mm_xor_si128(
        bytes_at_top(data, &TABLES.tiny[n][0]),
        crc,
    ))
}

/// The 1 to 15 bytes of `data` at the top of a vector, after zeros. Where there are too few bytes
/// for a load, it takes something else, which `gather` leaves out.
#[inline]
#[target_feature(enable = "sse2,ssse3,sse4.1")]
fn bytes_at_top(data: &[u8], gather: &[u8; 16]) -> arch::__m128i {
    let (n, any) = (data.len(), &TABLES.keep[..8]);
    let (start, middle, end) = (data[0], data[n / 2], data[n - 1]);
    // From 4 bytes up, the last 4 go to 4, and 4 more to 0: those before them, or below 8 the
    // first. From 8 up, the first 8 go to 8.
    let high = if n >= 4 { &data[n - 4..] } else { &any[..4] };
    let low = if n >= 4 { &data[..4] } else { &any[..4] };
    let low = if n >= 8 { &data[n - 8..][..4] } else { low };
    let first = if n >= 8 { &data[..8] } else { any };
    let x = arch::_mm_cvtsi32_si128(i32::from_le_bytes(low.try_into().unwrap()));
    let x = arch::_mm_insert_epi32(x, i32::from_le_bytes(high.try_into().unwrap()), 1);
    let first = i64::from_le_bytes(first.try_into().unwrap());
    let x = arch::_mm_unpacklo_epi64(x, arch::_mm_set_epi64x(0, first));
    // Below 4, the first, the middle and the last one. With more, the first and the last are there
    // already, and the middle one goes where nothing is needed.
    let x = arch::_mm_insert_epi8(x, i32::from(start), 8);
    let x = arch::_mm_insert_epi8(x, i32::from(middle), 15);
    let x = arch::_mm_insert_epi8(x, i32::from(end), 7);
    arch::_mm_shuffle_epi8(x, load(gather))
}

/// `xmm::fold` for a constant `k`. The compiler loads a constant whose high half is used, but
/// builds one whose low half is in a general register.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn fold_fixed(a: arch::__m128i, k: u128) -> arch::__m128i {
    arch::_mm_xor_si128(
        arch::_mm_clmulepi64_si128(a, keys(k.rotate_left(64)), 0x10),
        arch::_mm_clmulepi64_si128(a, keys(k), 0x11),
    )
}

/// The CRC of what the 96 bits of `y` hold: a Barrett reduction.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1")]
fn barrett(y: arch::__m128i) -> u32 {
    !remainder(y, y)
}

/// `barrett` without the inversion, for the low 64 bits in `low` and the rest in `high`.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1")]
fn remainder(low: arch::__m128i, high: arch::__m128i) -> u32 {
    // High halves, as in `fold_fixed`.
    let mu = arch::_mm_set_epi64x(BARRETT_MU, BARRETT_G);
    let g = arch::_mm_set_epi64x(BARRETT_G, BARRETT_MU);
    let t = arch::_mm_clmulepi64_si128(low, mu, 0x10);
    let t = arch::_mm_clmulepi64_si128(t, g, 0x10);
    arch::_mm_extract_epi32(arch::_mm_xor_si128(high, t), 2) as u32
}

/// What the CRC state `crc` adds to the accumulator of the `n` bytes after it, `n` a multiple of 16
/// below `NEAR_MAX`: `crc` x^(8 n - 32) modulo p(x).
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn late(crc: u32, n: usize) -> arch::__m128i {
    let k = arch::_mm_cvtsi32_si128(LATE[n / 16 % LATE.len()] as i32);
    let c = arch::_mm_cvtsi32_si128(crc as i32);
    arch::_mm_clmulepi64_si128(c, k, 0x00)
}

/// Reduces the accumulator `x` to the CRC of the input it holds.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1")]
fn finish(x: arch::__m128i) -> u32 {
    barrett(to_96(x))
}

/// `finish` for a `Hasher`, whose code has no target features to inline it with.
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1")]
pub(super) fn reduce(x: Passed) -> u32 {
    finish(whole(x))
}

/// The 96 bits that `barrett` takes, from the accumulator `x` that ends the input.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn to_96(x: arch::__m128i) -> arch::__m128i {
    let k = keys(FOLD_128);
    arch::_mm_xor_si128(
        arch::_mm_clmulepi64_si128(x, k, 0x10),
        arch::_mm_srli_si128(x, 8),
    )
}

// The `new` functions give the CRC of new input, and the `next` functions that of input after the
// CRC `crc` of what came before. The others take 0 for `crc` for new input.
//
// A function that isn't inlined checks the length first. There, in its first 16 bytes, the jump
// can't cross a 32-byte line, which Skylake and its successors decode slowly. Any other length goes
// to the tables with a jump: a call would need a stack frame on Windows.

/// `sum`, the CRC of some bytes, with what the CRC `crc` of the input before them adds: `crc` moved
/// over as many zeros by the `tables` for that, with one lookup for each of its bytes.
#[inline(always)]
fn over_zeros(crc: u32, tables: &[[u32; 256]; 4], sum: u32) -> u32 {
    let [a, b, c, d] = crc.to_le_bytes();
    let sum = sum ^ tables[3][a as usize];
    let sum = sum ^ tables[2][b as usize];
    let sum = sum ^ tables[1][c as usize];
    sum ^ tables[0][d as usize]
}

/// `next_16` where the caller knows that the CRC is new, as `hash` does. Without the test for that,
/// it takes up to 20% less time.
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(super) fn new_16(_: u32, data: &[u8], _: State) -> u32 {
    new_short(data)
}

/// The CRC of up to 16 bytes.
///
/// The tests for a single length come first: when lengths vary, the CPU seldom guesses those wrong.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
fn new_short(data: &[u8]) -> u32 {
    let n = data.len();
    if let Ok(data) = <&[u8; 4]>::try_from(data) {
        crate::unlikely();
        return new_4(data);
    }
    if n < 4 {
        crate::unlikely();
        return new_3(data);
    }
    if let Ok(data) = <&[u8; 8]>::try_from(data) {
        crate::unlikely();
        return new_8(data);
    }
    if n < 16 {
        return new_two(data);
    }
    crate::unlikely();
    match data.try_into() {
        Ok(data) => new_vector(data),
        Err(_) => new_by_bytes(data),
    }
}

/// The CRC after `crc` of up to 16 bytes. From 5 bytes up, the CRC of `data` alone waits for
/// nothing, and the tables move `crc` over it: that takes the least time from `crc` to the result.
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(super) fn next_16(crc: u32, data: &[u8], _: State) -> u32 {
    let n = data.len();
    if crc == 0 {
        return new_short(data);
    }
    if let Ok(data) = <&[u8; 4]>::try_from(data) {
        crate::unlikely();
        return four(crc, data);
    }
    if n < 4 {
        crate::unlikely();
        return next_3(crc, data);
    }
    if let Ok(data) = <&[u8; 8]>::try_from(data) {
        crate::unlikely();
        return eight(crc, data);
    }
    if n < 16 {
        return over_zeros(crc, ALIGN[n].over, new_two(data));
    }
    crate::unlikely();
    match data.try_into() {
        Ok(data) => over_zeros(crc, tables(16), new_vector(data)),
        Err(_) => by_bytes(crc, data),
    }
}

// `new_3`, `next_3`, `four` and `eight` are always inline: the compiler would leave them out of the
// unlikely blocks that call them.

/// `new_short` for up to 3 bytes, by the tables. The work is the same for each length: a zero,
/// which adds nothing, stands in for a byte that isn't there.
#[inline(always)]
fn new_3(data: &[u8]) -> u32 {
    const OF_ZEROS: [u32; 4] = [0, ZEROS[1], ZEROS[2], ZEROS[3]];
    let (t, n) = (&CRC32_TABLE, data.len());
    let Some(last) = data.last() else {
        return 0;
    };
    // Choosing between two addresses takes no branch.
    let middle = if n > 1 { &data[n - 2] } else { &0 };
    let first = if n > 2 { &data[0] } else { &0 };
    let sum = OF_ZEROS[n % 4] ^ t[0][usize::from(*last)];
    sum ^ t[1][usize::from(*middle)] ^ t[2][usize::from(*first)]
}

/// `next_16` for up to 3 bytes, by the tables in one step for 2 or 3. Fewer seldom get here, as
/// `Hasher::update` takes a single byte. A `match` with an arm for each would jump through a table.
#[inline(always)]
fn next_3(crc: u32, data: &[u8]) -> u32 {
    match *data {
        [a, b] => two(crc, [a, b]),
        [a, b, c] => three(crc, [a, b, c]),
        _ => crate::baseline::update_slow(crc, data),
    }
}

/// What the two inversions of a CRC add for `n` bytes, moved to the front: it goes onto the first
/// four bytes, so that neither is a step that the next call waits for.
const fn inversions(n: usize) -> u32 {
    !take_back(!0, 8 * n)
}

/// `next_16` for 2 bytes.
#[inline]
fn two(crc: u32, data: [u8; 2]) -> u32 {
    const BOTH: u32 = inversions(2);
    let t = &CRC32_TABLE;
    let x = crc ^ (u32::from(u16::from_le_bytes(data)) ^ BOTH);
    x >> 16 ^ t[1][(x & 0xFF) as usize] ^ t[0][(x >> 8 & 0xFF) as usize]
}

/// `next_16` for 3 bytes.
#[inline]
fn three(crc: u32, [a, b, c]: [u8; 3]) -> u32 {
    const BOTH: u32 = inversions(3);
    let t = &CRC32_TABLE;
    let x = crc ^ (u32::from_le_bytes([a, b, c, 0]) ^ BOTH);
    let sum = t[2][(x & 0xFF) as usize] ^ t[1][(x >> 8 & 0xFF) as usize];
    x >> 24 ^ sum ^ t[0][(x >> 16 & 0xFF) as usize]
}

/// `next_16` for 4 bytes, by the tables in one step.
#[inline(always)]
fn four(crc: u32, data: &[u8; 4]) -> u32 {
    const BOTH: u32 = inversions(4);
    let t = &CRC32_TABLE;
    let [a, b, c, d] = (crc ^ (u32::from_le_bytes(*data) ^ BOTH)).to_le_bytes();
    t[3][a as usize] ^ t[2][b as usize] ^ t[1][c as usize] ^ t[0][d as usize]
}

/// `next_16` for 8 bytes, by the tables in one step.
#[inline(always)]
fn eight(crc: u32, data: &[u8; 8]) -> u32 {
    const BOTH: u32 = inversions(8);
    let t = &CRC32_TABLE;
    let first = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let [a, b, c, d] = (crc ^ (first ^ BOTH)).to_le_bytes();
    let last = t[0][data[7] as usize]
        ^ t[1][data[6] as usize]
        ^ t[2][data[5] as usize]
        ^ t[3][data[4] as usize];
    last ^ (t[4][d as usize] ^ t[5][c as usize] ^ (t[6][b as usize] ^ t[7][a as usize]))
}

/// Four bytes whose CRC, without the inversions, is all ones: with them on the end of the input,
/// the CRC needs no inversion.
const ONES: u32 = 0x9226_F562;

/// `new` for 4 bytes: with four zeros before them, they take the Barrett reduction alone.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1")]
fn new_4(data: &[u8; 4]) -> u32 {
    let x = i64::from(u32::from_le_bytes(*data) ^ !0 ^ ONES) << 32;
    remainder(arch::_mm_set_epi64x(0, x), arch::_mm_setzero_si128())
}

/// `new` for 8 bytes, as `new_4`.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1")]
fn new_8(data: &[u8; 8]) -> u32 {
    let x = arch::_mm_set_epi64x(0, i64::from_le_bytes(*data));
    let ends = arch::_mm_set_epi64x(0, i64::from(ONES) << 32 | 0xFFFF_FFFF);
    remainder(arch::_mm_xor_si128(x, ends), arch::_mm_setzero_si128())
}

/// `new` for one whole vector, as `new_4`.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1")]
fn new_vector(data: &[u8; 16]) -> u32 {
    let x = arch::_mm_xor_si128(load(data), arch::_mm_set_epi32(ONES as i32, 0, 0, !0));
    let y = to_96(x);
    remainder(y, y)
}

/// `new` for 5 to 15 bytes: up to two halves of a vector.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
fn new_two(data: &[u8]) -> u32 {
    let n = data.len();
    let row = &ALIGN[n];
    let low = i32::from_le_bytes(data[n - n.min(8)..][..4].try_into().unwrap());
    let high = i32::from_le_bytes(data[n - 4..].try_into().unwrap());
    // With fewer than 8 bytes, any others do.
    let first = data.get(..8).unwrap_or(&ALIGN[0].gather[..8]);
    let first = i64::from_le_bytes(first.try_into().unwrap());
    let last = arch::_mm_insert_epi32(arch::_mm_cvtsi32_si128(low), high, 1);
    let x = arch::_mm_unpacklo_epi64(last, arch::_mm_set_epi64x(0, first));
    let x = arch::_mm_shuffle_epi8(x, load(&row.gather));
    // As `to_96` does, with the halves the other way round.
    let y = arch::_mm_clmulepi64_si128(x, keys(FOLD_128), 0x11);
    remainder(arch::_mm_xor_si128(x, y), y) ^ row.zeros
}

/// `y`, the 96 bits that `barrett` takes, with what the CRC of the input before adds to them.
/// `first` holds the keys for the first vector, onto whose low half the CRC would go.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn add_crc(y: arch::__m128i, crc: u32, first: arch::__m128i) -> arch::__m128i {
    if crc == 0 {
        return y;
    }
    let crc = arch::_mm_cvtsi32_si128(crc as i32);
    arch::_mm_xor_si128(y, arch::_mm_clmulepi64_si128(crc, first, 0x00))
}

/// `add_crc` for an input of `far + near` bytes, by a product of a key for each. `far` is a
/// multiple of 16 below `NEAR_MAX`. So the call waits for `crc` through three multiplies only.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn add_far_crc(y: arch::__m128i, crc: u32, far: usize, near: usize) -> arch::__m128i {
    let k = arch::_mm_cvtsi32_si128(LATE[(far / 16 + 1) % LATE.len()] as i32);
    let near = load(&TABLES.keys[keys_at(near - 8)..]);
    add_crc(y, crc, arch::_mm_clmulepi64_si128(k, near, 0x00))
}

/// The keys that fold each of the last four vectors of an input into the 96 bits that `barrett`
/// takes, which end 8 bytes past the input. The last vector's high half is already in place, as in
/// `to_96`, so it multiplies by 1.
const ENDS: [u128; 4] = [
    over(48 + 8),
    over(32 + 8),
    over(16 + 8),
    1 << 64 | over(8) as u64 as u128,
];

/// The CRC of 17 to 64 bytes: the first two vectors, then the last two, which keep only the bytes
/// after those. With no more than two in all, the second is the last one, with keys that are zero,
/// and the third is the first one, which is masked away.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(super) fn up_to_64(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let end = n.min(32);
    let (first, second) = (load(&data[..16]), load(&data[end - 16..end]));
    let row = &TABLES.rows[n - 17];
    let third = arch::_mm_and_si128(load(&data[n - end..]), keys(row[2]));
    let last = arch::_mm_and_si128(load(&data[n - 16..]), keys(row[3]));
    let sum = arch::_mm_xor_si128(to_96(last), fold_fixed(third, ENDS[2]));
    let sum = fold_onto(second, sum, keys(row[1]));
    let y = add_crc(fold_onto(first, sum, keys(row[0])), crc, keys(row[0]));
    remainder(y, y) ^ TABLES.zeros[n - 17]
}

/// The CRC of 65 to 128 bytes, as `up_to_64`: the first four vectors, then the last four.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(super) fn up_to_128(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let (first, last) = (&data[..64], &data[n - 64..]);
    let keep = &TABLES.keep[KEEP + n - 128..][..64];
    let k = &TABLES.keys[keys_at(n - 8)..][..64];
    let mut v = [arch::_mm_setzero_si128(); 4];
    each!(i in 0..4 {
        v[i] = arch::_mm_and_si128(load(&last[16 * i..]), load(&keep[16 * i..]));
    });
    let mut sum = to_96(v[3]);
    each!(i in 0..3 { sum = arch::_mm_xor_si128(sum, fold_fixed(v[i], ENDS[i])) });
    each!(i in [3 2 1] { sum = fold_onto(load(&first[16 * i..]), sum, load(&k[16 * i..])) });
    let y = add_crc(fold_onto(load(first), sum, load(k)), crc, load(k));
    remainder(y, y) ^ TABLES.zeros[n - 17]
}

/// `up_to_64` with two vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
pub(super) fn up_to_64_avx2(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let end = n.min(32);
    let (first, second) = (&data[..16], &data[end - 16..end]);
    let (third, last) = (&data[n - end..], &data[n - 16..]);
    let row = &TABLES.rows[n - 17];
    let early = arch::_mm256_set_m128i(load(second), load(first));
    let late = arch::_mm256_set_m128i(load(last), load(third));
    let sum = ymm::fold(
        ymm::and(late, two_keys(row[2], row[3])),
        two_keys(ENDS[2], ENDS[3]),
    );
    let sum = ymm::fold_onto(early, sum, two_keys(row[0], row[1]));
    let y = add_crc(ymm::narrow(sum), crc, keys(row[0]));
    remainder(y, y) ^ TABLES.zeros[n - 17]
}

/// `up_to_128` with two vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
pub(super) fn up_to_128_avx2(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let (first, last) = (&data[..64], &data[n - 64..]);
    let keep = &TABLES.keep[KEEP + n - 128..][..64];
    let late = ymm::and(ymm::load(last), ymm::load(keep));
    let last = ymm::and(ymm::load(&last[32..]), ymm::load(&keep[32..]));
    let sum = ymm::fold(last, two_keys(ENDS[2], ENDS[3]));
    let sum = ymm::fold_onto(late, sum, two_keys(ENDS[0], ENDS[1]));
    let k = &TABLES.keys[keys_at(n - 8)..][..64];
    let sum = ymm::fold_onto(ymm::load(&first[32..]), sum, ymm::load(&k[32..]));
    let sum = ymm::fold_onto(ymm::load(first), sum, ymm::load(k));
    let y = add_crc(ymm::narrow(sum), crc, load(k));
    remainder(y, y) ^ TABLES.zeros[n - 17]
}

/// `up_to_64` with all four vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl")]
pub(super) fn up_to_64_avx512(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let end = n.min(32);
    let (first, second) = (&data[..16], &data[end - 16..end]);
    let (third, last) = (&data[n - end..], &data[n - 16..]);
    let row = &TABLES.rows[n - 17];
    let early = arch::_mm256_set_m128i(load(second), load(first));
    let late = arch::_mm256_set_m128i(load(last), load(third));
    let late = ymm::and(late, two_keys(row[2], row[3]));
    let k = zmm::join(two_keys(row[0], row[1]), two_keys(ENDS[2], ENDS[3]));
    let sum = zmm::narrow(zmm::fold(zmm::join(early, late), k));
    let y = add_crc(sum, crc, keys(row[0]));
    remainder(y, y) ^ TABLES.zeros[n - 17]
}

/// `up_to_128` with four vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl")]
pub(super) fn up_to_128_avx512(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let (first, last) = (&data[..64], &data[n - 64..]);
    let keep = &TABLES.keep[KEEP + n - 128..][..64];
    let ends = zmm::join(two_keys(ENDS[0], ENDS[1]), two_keys(ENDS[2], ENDS[3]));
    let sum = zmm::fold(zmm::and(zmm::load(last), zmm::load(keep)), ends);
    let k = &TABLES.keys[keys_at(n - 8)..][..64];
    let sum = zmm::fold_onto(zmm::load(first), sum, zmm::load(k));
    let y = add_crc(zmm::narrow(sum), crc, load(k));
    remainder(y, y) ^ TABLES.zeros[n - 17]
}

/// The keys for two vectors of 128 bits as one.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx")]
fn two_keys(first: u128, second: u128) -> ymm::V {
    arch::_mm256_set_m128i(keys(second), keys(first))
}

/// Generates a kernel for the CRC of 129 to 256 bytes: the last 1 to 32, which `$last` folds, then
/// the vectors before them, and the first one last. The CPU has one branch to guess wrong.
macro_rules! crc_near {
    ($(#[$attr:meta])* $name:ident, $width:ident, $last:ident) => {
        $(#[$attr])*
        pub(super) fn $name(crc: u32, data: &[u8]) -> u32 {
            const N: usize = $width::BYTES;
            let len = data.len();
            if !(129..=256).contains(&len) {
                return by_bytes(crc, data);
            }
            let mut sum = $last(&data[len - 32..], &TABLES.keep[KEEP - 31 + (len - 1) % 32..]);
            // The vectors before those bytes, from slices of a fixed length: at `opt-level = 1`,
            // the compiler checks the range of each load from any other.
            let (first, rest) = data[..len - 1].split_at(128);
            let at = keys_at(len - 8);
            let k = &TABLES.keys[at..at + 16 * 14];
            each!(i in [1 2 3 4 5 6 7] {
                if N * i < 128 {
                    let x = $width::load(&first[N * i..]);
                    sum = $width::fold_onto(x, sum, $width::load(&k[N * i..]));
                }
            });
            'done: {
                each!(i in [0 1 2] {
                    if rest.len() < 32 * i + 32 {
                        break 'done;
                    }
                    let (pair, k) = (&rest[32 * i..32 * i + 32], &k[128 + 32 * i..160 + 32 * i]);
                    each!(i in 0..2 {
                        if N * i < 32 {
                            let x = $width::load(&pair[N * i..]);
                            sum = $width::fold_onto(x, sum, $width::load(&k[N * i..]));
                        }
                    });
                });
            }
            let crc = $width::widen(arch::_mm_cvtsi32_si128(!crc as i32));
            let first = $width::xor($width::load(first), crc);
            barrett($width::narrow($width::fold_onto(first, sum, $width::load(k))))
        }
    };
}

crc_near!(
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx")]
    #[inline(never)]
    crc_near,
    xmm,
    last_32
);
#[cfg(stable_vpclmulqdq)]
crc_near!(
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
    #[cfg_attr(windows, inline(never))]
    #[cfg_attr(not(windows), inline)]
    crc_near_avx2,
    ymm,
    last_32_avx2
);

/// The last 32 bytes of an input, `end`, folded into `barrett`'s 96 bits: those that `keep` says.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn last_32(end: &[u8], keep: &[u8]) -> arch::__m128i {
    let last = to_96(xmm::and(load(&end[16..]), load(&keep[16..])));
    fold_onto(xmm::and(load(end), load(keep)), last, keys(ENDS[2]))
}

#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx,avx2,vpclmulqdq")]
fn last_32_avx2(end: &[u8], keep: &[u8]) -> ymm::V {
    ymm::fold(
        ymm::and(ymm::load(end), ymm::load(keep)),
        two_keys(ENDS[2], ENDS[3]),
    )
}

/// The CRC after `crc` of whole blocks of 64 bytes, less than `NEAR_MAX` bytes in all. With no last
/// vector to cut to length, this takes the fewest instructions.
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx")]
#[inline(never)]
pub(super) fn crc_whole(crc: u32, data: &[u8]) -> u32 {
    debug_assert_eq!(data.len() % 64, 0);
    let Some((first, rest)) = data.split_first_chunk::<64>() else {
        return by_bytes(crc, data);
    };
    let k = keys(TURN_64);
    let mut v = [k; 4];
    each!(i in 0..4 { v[i] = load(&first[16 * i..]) });
    if crc == 0 {
        v[0] = arch::_mm_xor_si128(v[0], arch::_mm_set_epi32(0, 0, 0, !0));
    }
    // Counting the blocks, and adding `high` after the second test of `crc`, keeps the jumps here
    // off 32-byte boundaries (see above).
    let blocks = rest.len() / 64;
    for (_, block) in (0..blocks).zip(rest.chunks_exact(64)) {
        each!(i in 0..4 { v[i] = fold_onto(v[i], load(&block[16 * i..]), k) });
    }
    let mut sum = arch::_mm_clmulepi64_si128(v[3], keys(FOLD_128), 0x10);
    let high = arch::_mm_srli_si128(v[3], 8);
    if crc != 0 {
        v[0] = arch::_mm_xor_si128(v[0], late(!crc, data.len() - 48));
    }
    sum = arch::_mm_xor_si128(sum, high);
    each!(i in [2 1 0] { sum = arch::_mm_xor_si128(sum, fold_fixed(v[i], ENDS[i])) });
    barrett(sum)
}

/// Folds the vectors in `$rest` onto the streams of `$v` in turn. Returns the streams in the order
/// that they end, with `$end` for the first one, `$a`.
macro_rules! take_turns {
    ($width:ident, $v:expr, $rest:expr, $k:expr, $end:expr, $a:ident $($b:ident $i:literal)*) => {{
        const N: usize = $width::BYTES;
        let (v, mut rest, k) = ($v, $rest, $k);
        let [mut $a, $(mut $b),*] = v;
        loop {
            if rest.len() < N {
                break [$end, $($b),*];
            }
            $a = $width::fold_onto($a, $width::load(rest), k);
            take_turns!(@next $width rest k [$end] $($b $i)*);
            rest = &rest[v.len() * N..];
        }
    }};
    (@next $width:ident $rest:ident $k:ident [$($ended:expr),*]) => {};
    (
        @next $width:ident $rest:ident $k:ident [$($ended:expr),*]
        $b:ident $i:literal $($c:ident $j:literal)*
    ) => {
        if $rest.len() < ($i + 1) * N {
            break [$b, $($c,)* $($ended),*];
        }
        $b = $width::fold_onto($b, $width::load(&$rest[$i * N..($i + 1) * N]), $k);
        take_turns!(@next $width $rest $k [$($ended,)* $b] $($c $j)*);
    };
}

/// The CRC after `crc` of 257 to `MID_MAX` bytes. Four streams take three turns at the first 256,
/// then one vector each in turn, as in `sum_streams!`. Eight streams would keep a multiplier busier
/// that takes seven cycles, but at this length, starting and ending them takes longer than that
/// saves.
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx")]
#[inline(never)]
pub(super) fn crc_mid(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(257..=MID_MAX).contains(&len) {
        return by_bytes(crc, data);
    }
    // The last bytes, up to a vector.
    let n = (len - 1) % 16 + 1;
    let last = arch::_mm_and_si128(load(&data[len - 16..]), load(&TABLES.keep[KEEP - 16 + n..]));
    let mut sum = to_96(last);
    // One byte less, so that a last vector that is whole doesn't count as one of the rest.
    let (first, rest) = data[..len - 1].split_at(256);
    let k = keys(TURN_64);
    let mut v = [k; 4];
    each!(i in 0..4 { v[i] = load(&first[16 * i..]) });
    // The state of a new CRC is a constant and goes in first. Any other goes in after the turns
    // that every length takes, with a key that is a constant.
    if crc == 0 {
        v[0] = arch::_mm_xor_si128(v[0], arch::_mm_set_epi32(0, 0, 0, !0));
    }
    each!(i in 0..4 { v[i] = fold_onto(v[i], load(&first[64 + 16 * i..]), k) });
    each!(i in 0..4 { v[i] = fold_onto(v[i], load(&first[128 + 16 * i..]), k) });
    each!(i in 0..4 { v[i] = fold_onto(v[i], load(&first[192 + 16 * i..]), k) });
    if crc != 0 {
        v[0] = arch::_mm_xor_si128(v[0], late(!crc, 192 + 16));
    }
    let ends = &TABLES.keys[keys_at(8 + n + 48)..][..64];
    let v = take_turns!(xmm, v, rest, k, a, a b 1 c 2 d 3);
    each!(i in 0..4 { sum = fold_onto(v[i], sum, load(&ends[16 * i..])) });
    barrett(sum)
}

/// Folds the vectors in `$rest` onto four in turn, `$first` and those after it in `$four`, then
/// each of these to the end with its keys from `$ends`, which are in the order that the streams
/// end. Returns the sum of those folds and `$sum`. `$late` goes onto the first stream after its
/// last turn.
///
/// A macro, because the compiler would leave a function this long out of line.
macro_rules! sum_streams {
    (
        @ [$($i:literal)*] $width:ident,
        $first:expr, $four:expr, $rest:expr, $late:expr, $ends:expr, $sum:expr
    ) => {{
        const N: usize = $width::BYTES;
        const TURN: u128 = over(4 * N as isize);
        let (four, ends): (&[u8; 4 * N], &[u8]) = ($four, $ends);
        let mut rest: &[u8] = $rest;
        // Where each stream's keys are in `$ends`. The length tells, so nothing here waits for the
        // branch that ends the turns.
        let at_a = rest.len().wrapping_neg() & (3 * N);
        let at_b = (at_a + N) & (3 * N);
        let ka = $width::load(&ends[at_a..]);
        let kb = $width::load(&ends[at_b..]);
        let kc = $width::load(&ends[at_a ^ (2 * N)..]);
        let kd = $width::load(&ends[at_b ^ (2 * N)..]);
        let mut v = [
            $first,
            $width::load(&four[N..]),
            $width::load(&four[2 * N..]),
            $width::load(&four[3 * N..]),
        ];
        // Written out: the compiler would unroll a loop over single vectors, and those left over
        // would take another branch to guess wrong.
        let k = $width::splat(TURN);
        loop {
            $(
                if rest.len() < ($i + 1) * N {
                    break;
                }
                let next = $width::load(&rest[$i * N..($i + 1) * N]);
                v[$i % 4] = $width::fold_onto(v[$i % 4], next, k);
            )*
            rest = &rest[[$($i),*].len() * N..];
        }
        // The first stream goes last: the next call waits for `$first` or `$late`.
        let [a, b, c, d] = v;
        let a = $width::xor(a, $late);
        let sum = $width::fold_onto(c, $width::fold_onto(d, $sum, kd), kc);
        $width::narrow($width::fold_onto(a, $width::fold_onto(b, sum, kb), ka))
    }};
    ($($input:tt)*) => { sum_streams!(@ [0 1 2 3] $($input)*) };
}

/// `sum_streams!` with two turns in each round of the loop. At 8 KiB, Zen 3 guesses the end of 64
/// rounds wrong, but not that of 32.
#[cfg(stable_vpclmulqdq)]
macro_rules! sum_streams_twice {
    ($($input:tt)*) => { sum_streams!(@ [0 1 2 3 4 5 6 7] $($input)*) };
}

/// `sum_streams!` with eight streams, for vectors of 128 bits: where a multiply takes seven cycles,
/// as from Skylake to Comet Lake, four would leave the multiplier waiting. At the exits, the
/// streams change places, not the keys: there are too few registers for both.
macro_rules! sum_eight_streams {
    ($width:ident, $first:expr, $eight:expr, $rest:expr, $late:expr, $ends:expr, $sum:expr) => {{
        const N: usize = $width::BYTES;
        const TURN: u128 = over(8 * N as isize);
        let (eight, ends): (&[u8; 8 * N], &[u8]) = ($eight, $ends);
        // `[$first; 8]` would be a loop at opt-level `s`.
        let mut v = [
            $first,
            $width::load(&eight[N..]),
            $width::load(&eight[2 * N..]),
            $width::load(&eight[3 * N..]),
            $width::load(&eight[4 * N..]),
            $width::load(&eight[5 * N..]),
            $width::load(&eight[6 * N..]),
            $width::load(&eight[7 * N..]),
        ];
        let k = $width::splat(TURN);
        let late = $late;
        let mut rest: &[u8] = $rest;
        // Long input goes through a loop with one jump: where the linker puts the function decides
        // whether those of the second loop cross 32-byte boundaries (see above). Shorter input
        // skips this one, whose end is one more branch to guess wrong.
        while rest.len() >= 8 * 8 * N {
            each!(i in 0..8 {
                v[i] = $width::fold_onto(v[i], $width::load(&rest[i * N..(i + 1) * N]), k);
            });
            rest = &rest[8 * N..];
        }
        let v = take_turns!(
            $width, v, rest, k, $width::xor(a, late), a b 1 c 2 d 3 e 4 f 5 g 6 h 7
        );
        let mut sum = $sum;
        each!(i in 0..8 { sum = $width::fold_onto(v[i], sum, $width::load(&ends[i * N..])) });
        $width::narrow(sum)
    }};
}

/// Generates two kernels for `$count` vectors or more: `$crc` gives the CRC after `crc` of `data`,
/// and `$fold` the accumulator `x` with `data` added. `$width` has the operations on the vectors,
/// and `$sum_streams` is for as many streams.
///
/// The CPU has one branch to guess wrong, the one that ends the turns. What doesn't wait for the
/// streams comes before it, so that little is left to do after a wrong guess.
macro_rules! streams {
    (
        $crc:ident $fold:ident, $width:ident, $count:literal $sum_streams:ident, $features:literal
    ) => {
        #[target_feature(enable = $features)]
        #[inline(never)]
        pub(super) fn $crc(crc: u32, data: &[u8]) -> u32 {
            const N: usize = $width::BYTES;
            let len = data.len();
            let Some((firsts, rest, n)) = split::<{ $count * N }>(data, N) else {
                return by_bytes(crc, data);
            };
            let zero = $width::widen(arch::_mm_setzero_si128());
            let mut sum = zero;
            if n > 0 {
                let last = $width::load(&data[len - N..]);
                let last = $width::and(last, $width::load(&TABLES.keep[KEEP - N + n..]));
                sum = $width::fold(last, $width::load(&TABLES.keys[keys_at(N - 8)..]));
            }
            // The state of a new CRC is a constant and goes in first. So does any other if there
            // are no turns, or so many that they take most of the time.
            let mut first = $width::load(firsts);
            let mut end = zero;
            if crc == 0 || len >= NEAR_MAX || rest.is_empty() {
                first = $width::xor(first, $width::widen(arch::_mm_cvtsi32_si128(!crc as i32)));
            } else {
                // The first stream ends with its last turn, which `rest` may not fill.
                let turns = (rest.len() + $count * N - 1) / ($count * N);
                end = $width::widen(late(!crc, turns * $count * N + 16));
            }
            let ends = &TABLES.keys[keys_at(8 + n + $count * N - 16)..][..$count * N];
            barrett($sum_streams!($width, first, firsts, rest, end, ends, sum))
        }

        #[target_feature(enable = $features)]
        #[inline(never)]
        pub(super) fn $fold(x: Passed, data: &[u8]) -> Passed {
            const N: usize = $width::BYTES;
            let Some((firsts, rest, n)) = split::<{ $count * N }>(data, N) else {
                return by_vectors(x, data);
            };
            let zero = $width::widen(arch::_mm_setzero_si128());
            // The accumulator is one vector of 128 bits, just before the input.
            let x = $width::widen(fold_in(x, arch::_mm_setzero_si128(), forward(1)));
            let first = $width::xor($width::load(firsts), x);
            // The vector that ends the input. Its top 128 bits are already in place.
            let mut last = $width::load(&firsts[($count - 1) * N..]);
            let mut sum = zero;
            if n > 0 {
                last = $width::load(&data[data.len() - N..]);
                last = $width::and(last, $width::load(&TABLES.keep[KEEP - N + n..]));
                if N > 16 {
                    sum = $width::fold(last, $width::load(&TABLES.keys[keys_at(N - 16)..]));
                }
            }
            let ends = &TABLES.keys[keys_at(n + $count * N - 16)..][..$count * N];
            let sum = $sum_streams!($width, first, firsts, rest, zero, ends, sum);
            pass(arch::_mm_xor_si128(sum, $width::top(last)))
        }
    };
}

/// Generates two kernels as those of `streams!`, for 512-bit vectors and input longer than a turn
/// of `$count` of them. After the whole turns, the streams are folded onto the last turn, which has
/// only the bytes that no other took. So the loop has one exit, and each stream always ends at the
/// same place.
///
/// Four streams go straight to the end if the last vector holds the whole last turn. With
/// `tail_first`, they don't, and load the last turn and every key before the loop: that saves Ice
/// Lake up to 9 ns, but costs Granite Rapids up to 3 ns.
#[cfg(stable_vpclmulqdq)]
macro_rules! turns {
    ($crc:ident $fold:ident, $count:literal [$($i:literal)*]) => {
        #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f")]
        #[inline(never)]
        pub(super) fn $crc(crc: u32, data: &[u8], tail_first: bool) -> u32 {
            const TURN: usize = $count * 64;
            let n = data.len();
            let Some((first, turns, last)) = split_turns::<TURN>(data) else {
                return by_bytes(crc, data);
            };
            // Through two streams, the state of a CRC other than a new one would arrive too late.
            let late = $count == 2 && crc != 0;
            let state = if late { !0 } else { !crc };
            let state = zmm::widen(arch::_mm_cvtsi32_si128(state as i32));
            let (sum, top) = turns!(
                @ [$($i)*], $count, first, turns, last, tail_first, n, state, 8
            );
            let k = zmm::load(&TABLES.keys[keys_at(56)..]);
            let mut y = zmm::narrow(zmm::fold_onto(top, sum, k));
            if late {
                y = add_far_crc(y, crc, turns.len() / TURN * TURN, TURN + (n - 1) % TURN + 1);
            }
            barrett(y)
        }

        #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f")]
        #[inline(never)]
        pub(super) fn $fold(x: Passed, data: &[u8], tail_first: bool) -> Passed {
            const TURN: usize = $count * 64;
            let n = data.len();
            let Some((first, turns, last)) = split_turns::<TURN>(data) else {
                return by_vectors(x, data);
            };
            // The next call waits for the accumulator, so it goes in with the last fold, where the
            // lane that ends the input is free. Before more than 4 KiB, it goes onto the first
            // vector: the turns take longer than that.
            let (mut x, mut early) = (whole(x), arch::_mm_setzero_si128());
            let mut k = load(&TABLES.keys[keys_at((n - 1) % 256 + 1)..]);
            if n > 256 {
                if let Some(far) = TABLES.far.get((n - 1) / 256) {
                    (x, k) = (xmm::fold(x, k), keys(*far));
                } else {
                    (x, early) = (early, xmm::fold(x, forward(1)));
                }
            }
            let early = zmm::widen(early);
            let (sum, top) = turns!(
                @ [$($i)*], $count, first, turns, last, tail_first, n, early, 0
            );
            let k = zmm::with_top(zmm::load(&TABLES.keys[keys_at(48)..]), k);
            let sum = zmm::fold_onto(zmm::with_top(top, x), sum, k);
            pass(xmm::xor(zmm::narrow(sum), zmm::top(top)))
        }
    };
    // The streams, with `$x` added to the first vector. Returns the last vector, and the sum of
    // those before it, folded to `$past` bytes past the end of the input.
    (
        @ [$($i:literal)*], $count:literal,
        $first:ident, $turns:ident, $last:ident, $tail_first:ident,
        $n:ident, $x:expr, $past:literal
    ) => {{
        let mut v = [$(zmm::load(&$first[$i * 64..])),*];
        v[0] = zmm::xor(v[0], $x);
        let n = ($n - 1) % TURN + 1;
        let short = $count == 4 && !$tail_first && n <= 64;
        // Found here, as after `if short`, the compiler would make two constants of each key.
        let ends = &TABLES.keys[keys_at(TURN - 16 + $past + if short { n } else { 0 })..][..TURN];
        // When lengths vary, Zen 4 takes .5 ns more with this key after the loop.
        let end = if $count == 2 { Some(turns!(@end n)) } else { None };
        let early = if $count == 4 && $tail_first {
            Some(turns!(@tail [$($i)*], $last, n, None, ends))
        } else {
            None
        };
        let k = zmm::splat(over(TURN as isize));
        for turn in $turns.chunks_exact(TURN) {
            each!(i in [$($i)*] { v[i] = zmm::fold_onto(v[i], zmm::load(&turn[i * 64..]), k) });
        }
        let (tail, end, ends) = match early {
            Some(early) => early,
            None => turns!(@tail [$($i)*], $last, n, end, ends),
        };
        let mut sum = zmm::widen(arch::_mm_setzero_si128());
        let mut top = tail[$count - 1];
        if short {
            each!(i in [$($i)*] { sum = zmm::fold_onto(v[i], sum, ends[i]) });
        } else {
            each!(i in [$($i)*] {
                if i < $count - 1 {
                    let v = zmm::fold_onto(v[i], tail[i], end);
                    sum = zmm::fold_onto(v, sum, ends[i]);
                } else {
                    top = zmm::fold_onto(v[i], top, end);
                }
            });
        }
        (sum, top)
    }};
    // The last turn, without the bytes before the end of the one before it, and the keys that fold
    // onto it, then to the end.
    (@tail [$($i:literal)*], $last:ident, $n:ident, $end:expr, $ends:ident) => {{
        let keep = &TABLES.keep[KEEP - TURN + $n..][..TURN];
        (
            [$(zmm::and(zmm::load(&$last[$i * 64..]), zmm::load(&keep[$i * 64..]))),*],
            match $end {
                Some(end) => end,
                None => turns!(@end $n),
            },
            [$(zmm::load(&$ends[$i * 64..])),*],
        )
    }};
    (@end $n:ident) => {
        zmm::spread(load(&TABLES.keys[keys_at($n)..]))
    };
}

/// The first turn of `data`, what comes after it without the last byte, and the last `TURN` bytes.
/// So the whole turns in the middle part are all but one that ends `data`.
#[cfg(stable_vpclmulqdq)]
#[inline(always)]
fn split_turns<const TURN: usize>(data: &[u8]) -> Option<(&[u8; TURN], &[u8], &[u8; TURN])> {
    let (first, rest) = data.split_first_chunk::<TURN>()?;
    Some((first, rest.split_last()?.1, data.last_chunk::<TURN>()?))
}

#[cfg(stable_vpclmulqdq)]
turns!(crc_turns_avx512 fold_turns_avx512, 4 [0 1 2 3]);
#[cfg(stable_vpclmulqdq)]
turns!(crc_pairs_avx512 fold_pairs_avx512, 2 [0 1]);

/// `data` as its first `FIRST` bytes, the whole vectors of `bytes` after them, and the number of
/// bytes after those, up to a vector, but none of the first ones.
#[inline(always)]
fn split<const FIRST: usize>(data: &[u8], bytes: usize) -> Option<(&[u8; FIRST], &[u8], usize)> {
    let len = data.len();
    let n = if len > FIRST {
        (len - 1) % bytes + 1
    } else {
        0
    };
    let (firsts, rest) = data.get(..len - n)?.split_first_chunk::<FIRST>()?;
    Some((firsts, rest, n))
}

/// Never called: `$fold` of `streams!` for less input than its first vectors take.
#[cold]
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
fn by_vectors(x: Passed, data: &[u8]) -> Passed {
    data.chunks(16).fold(x, |x, data| fold_16(x, data))
}

streams!(crc_streams fold_streams, xmm, 4 sum_streams, "pclmulqdq,sse2,sse4.1,ssse3");
streams!(
    crc_streams_avx fold_streams_avx, xmm, 8 sum_eight_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx"
);
#[cfg(stable_vpclmulqdq)]
streams!(
    crc_streams_avx2 fold_streams_avx2, ymm, 4 sum_streams_twice,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq"
);
// With `AVX-512VL`, the compiler merges a fold's two XORs into one instruction. That leaves the
// multiplier's port free more often: on Ice Lake, Emerald Rapids and Granite Rapids, a CRC of 257
// to 700 bytes takes 10 to 16% less time.
#[cfg(stable_vpclmulqdq)]
streams!(
    crc_streams_vl128 fold_streams_vl128, xmm, 8 sum_eight_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,avx512f,avx512vl"
);
#[cfg(stable_vpclmulqdq)]
streams!(
    crc_streams_vl256 fold_streams_vl256, ymm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl"
);

/// The byte of `Tables::keys` where the keys start that fold a vector over `n` bytes.
#[inline]
const fn keys_at(n: usize) -> usize {
    debug_assert!(n < 16 * (FAR + 1));
    // 16 * (ROW * (n % 16) + FAR + 1 - n / 16)
    (16 * ROW + 1) * (n % 16) + 16 * (FAR + 1) - n
}

/// Returns the accumulator `x` with the up to 16 bytes of `data` added: the input it holds, without
/// reducing it to a CRC.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(super) fn fold_16(x: Passed, data: &[u8]) -> Passed {
    if data.len() == 16 {
        // One whole vector, which input often comes in: no key to look up.
        return pass(fold_one(x, load(data)));
    }
    if (1..16).contains(&data.len()) {
        return fold_tiny(x, data);
    }
    x
}

/// Generates `fold_16` for longer input, with `$width` for vectors that need two folds or more:
/// `$short` takes 17 to `TAIL` bytes, and `$many` more, up to `SHORT` vectors and 15 bytes.
macro_rules! fold_near {
    ($width:ident, $short:ident $many:ident $tail:ident, $features:literal) => {
        #[inline]
        #[target_feature(enable = $features)]
        pub(super) fn $short(x: Passed, data: &[u8]) -> Passed {
            let n = data.len();
            debug_assert!((17..=TAIL).contains(&n));
            let at = keys_at(n);
            let zero = arch::_mm_setzero_si128();
            // The accumulator goes first: the next call waits for it.
            let x = fold_in(x, zero, load(&TABLES.keys[at..]));
            pass(xmm::xor($tail(zero, data, n, at + 16), x))
        }

        /// Whole blocks of `TAIL` bytes, then the last 1 to `TAIL`.
        // On Windows, longer input would have the shorter save registers.
        #[cfg_attr(windows, inline(never))]
        #[cfg_attr(not(windows), inline)]
        #[target_feature(enable = $features)]
        #[allow(unused_assignments)] // of the last block
        pub(super) fn $many(x: Passed, data: &[u8]) -> Passed {
            const N: usize = $width::BYTES;
            let n = data.len();
            debug_assert!(n > TAIL && n < 16 * (SHORT + 1));
            // The tail takes a byte or more. `Tables::keys` has the keys for the accumulator, then
            // for each vector of the blocks, then for those of the tail.
            let (at, mut blocks) = (keys_at(n), &data[..n - 1]);
            let k = &TABLES.keys[at + 16..at + 16 + 4 * TAIL];
            // The accumulator goes first: the next call waits for it.
            let x = fold_in(x, arch::_mm_setzero_si128(), load(&TABLES.keys[at..]));
            let mut sum = $width::widen(arch::_mm_setzero_si128());
            // Written out: a loop would end in one more branch for the CPU to guess.
            'done: {
                each!(block in 0..4 {
                    let k = &k[TAIL * block..];
                    let Some((block, rest)) = blocks.split_first_chunk::<TAIL>() else {
                        break 'done;
                    };
                    each!(i in 0..4 {
                        if N * i < TAIL {
                            let x = $width::load(&block[N * i..]);
                            sum = $width::xor(sum, $width::fold(x, $width::load(&k[N * i..])));
                        }
                    });
                    blocks = rest;
                });
            }
            // The tail is in the last `TAIL` bytes. An array of them needs no bounds checks.
            let end = data.last_chunk::<TAIL>().unwrap();
            let bytes = (n - 1) / TAIL * TAIL;
            let sum = $tail($width::narrow(sum), end, n - bytes, at + 16 + bytes);
            pass(xmm::xor(sum, x))
        }

        /// Folds the last `n` bytes of `data`, 1 to `TAIL`, and adds `sum`, what the bytes before
        /// them fold to. `data` has 16 bytes or more. `Tables::keys` has the keys from `after`.
        ///
        /// Three vectors start 0, 16 and 32 bytes into the `n` bytes, and each that would pass the
        /// end of `data` moves back to end there, where its keys are zero. A last one ends `data`,
        /// with only the bytes that no other vector folds.
        #[inline]
        #[target_feature(enable = $features)]
        fn $tail(sum: arch::__m128i, data: &[u8], n: usize, after: usize) -> arch::__m128i {
            debug_assert!((1..=TAIL).contains(&n) && n <= data.len() && data.len() >= 16);
            let (from, last) = (data.len() - n, data.len() - 16);
            let vector = |i: usize| load(&data[(from + 16 * i).min(last)..]);
            let keep = load(&TABLES.keep[KEEP - 15 + (n - 1) % 16..]);
            let sum = xmm::xor(sum, xmm::and(load(&data[last..]), keep));
            let k = &TABLES.keys[after..after + 64];
            xmm::xor(sum, $width::fold_three(vector(0), vector(1), vector(2), k))
        }
    };
}

fold_near!(xmm, fold_short fold_many fold_tail, "pclmulqdq,sse2,sse4.1,ssse3");
#[cfg(stable_vpclmulqdq)]
fold_near!(
    ymm, fold_short_avx2 fold_many_avx2 fold_tail_avx2,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq"
);
#[cfg(stable_vpclmulqdq)]
fold_near!(
    zmm, fold_short_avx512 fold_many_avx512 fold_tail_avx512,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl"
);

//! The kernels in safe code. Some take a CRC to the next one, and some fold input into the
//! accumulator of a `Hasher` that takes its input in pieces.
//!
//! Such a `Hasher` doesn't reduce its input to a CRC after each piece: that costs three multiplies
//! in series, and the next piece waits for them. Its accumulator holds the input so far as 128
//! unreduced bits instead. The `fold` functions fold the accumulator and each new vector straight
//! to the end of the new input, each with the keys for its own distance, so no fold waits for
//! another: the next piece waits for one multiply and the XORs after it.
//!
//! Every function here is safe. From Rust 1.87, an intrinsic is safe to call in a function that
//! enables its target features, and `build.rs` compiles this module only from there. Calling one
//! of these functions from outside is still unsafe, as the CPU might lack its features:
//! `State::dispatch` does that.
#![forbid(unsafe_code)]
// `build.rs` gates the `VPCLMULQDQ` intrinsics to rustc >= 1.89.
#![allow(clippy::incompatible_msrv)]

use super::arch;
use super::{BARRETT_G, BARRETT_MU};
use crate::baseline::inversions;
use crate::combine::{fold_keys, next_fold_keys};
use crate::table::CRC32_TABLE;

const FOLD_128: u128 = pair(fold_keys(128));
/// The keys that fold a vector 64 bytes on.
const TURN_64: u128 = pair(fold_keys(512));

/// The most whole vectors that go straight to the end of an input, each with its own keys. More
/// take the kernel that folds four vectors at a time.
const SHORT: usize = 16;

/// The most bytes that `fold_tail` takes: four vectors.
pub(super) const TAIL: usize = 64;

/// The most bytes, plus one, after which a CRC state can go in last: `LATE` has a key for each 16.
/// Longer input takes so many turns that waiting for them costs little.
const NEAR_MAX: usize = 4096;

/// The longest input that `crc_mid` takes.
pub(super) const MID_MAX: usize = 1023;

/// The most whole vectors that `Tables::keys` has the keys for: the first of four vectors of 512
/// bits with up to 64 bytes after them, for `barrett`, which takes 8 bytes more.
const FAR: usize = 19;

/// The entries of `Tables::keys` for one remainder of a byte count by 16.
const ROW: usize = FAR + 4;

/// A table that starts a cache line, so that no vector load from a row straddles two lines: one
/// that does takes longer, and which rows do would depend on where the linker puts the table.
#[repr(align(64))]
struct Lines<T>(T);

impl<T> core::ops::Deref for Lines<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

/// What a kernel loads by length, in one static: a kernel that reads two of these finds both with
/// one address. It starts a block of 256 bytes, so that no load from `keep` straddles two memory
/// pages: before Skylake, such a load takes 100 cycles.
#[repr(C, align(256))]
struct Tables {
    /// `keep[96 - m + n..][..m]` is the mask that keeps the top `n` bytes of `m` bytes, up to 64.
    /// The masks start halfway through a cache line, where no load of one for up to 32 bytes
    /// straddles two lines. The bytes before and after only pad.
    keep: [u8; 192],
    /// `rows[n - 17]` is for `up_to_64` with `n` bytes: the keys that fold each of the first two
    /// vectors into the 96 bits that `barrett` takes, or zero for one that is also the last. The
    /// other two entries are the masks that keep of the last two vectors only the bytes after
    /// them, or up to 32 bytes, after the first one.
    rows: [[u128; 4]; 48],
    /// `zeros[n - 17]` is the CRC of `n` zeros.
    zeros: [u32; 112],
    /// The keys that fold a vector forward by each count of bytes, from 1 to 15 more than `FAR`
    /// vectors, where `keys_at` finds them. A row holds the counts with one remainder by 16, from
    /// the most bytes down, then zeros: the keys for `n` bytes are followed by those for 16 bytes
    /// fewer, then 32 and so on, which are zero from no bytes down.
    ///
    /// The first entry and the last ones only pad: with them, the compiler can tell that every
    /// index is inside. In bytes, as finding a row then takes three instructions fewer.
    keys: [u8; 16 * (16 * ROW + FAR)],
    /// `tiny[n]` is for `n` bytes at the end of an accumulator, up to 15: the `pshufb` mask that
    /// moves the bytes that `bytes_at_top` loads to the top of a vector, in their order, and zeroes
    /// the rest, then the keys that fold a vector over them.
    tiny: [[[u8; 16]; 2]; 16],
}

static TABLES: Tables = Tables {
    keep: {
        let mut mask = [0; 192];
        let mut i = 96;
        while i < 160 {
            mask[i] = 0xFF;
            i += 1;
        }
        mask
    },
    rows: {
        let mut rows = [[0; 4]; 48];
        let mut n = 17;
        while n <= TAIL {
            let row = &mut rows[n - 17];
            row[0] = pair(fold_keys(8 * (n - 8) as u64));
            if n > 32 {
                row[1] = pair(fold_keys(8 * (n - 24) as u64));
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
    zeros: {
        let mut t = [0; 112];
        let mut i = 0;
        while i < 112 {
            t[i] = !shift(!0, 8 * (i + 17));
            i += 1;
        }
        t
    },
    keys: {
        let mut keys = [0; 16 * (16 * ROW + FAR)];
        let mut k = fold_keys(8);
        let mut n = 1;
        while n < 16 * (FAR + 1) {
            let entry = pair(k).to_le_bytes();
            let mut i = 0;
            while i < 16 {
                keys[keys_at(n) + i] = entry[i];
                i += 1;
            }
            k = next_fold_keys(k);
            n += 1;
        }
        keys
    },
    tiny: {
        let mut tiny = [[[0x80; 16], [0; 16]]; 16];
        let mut n = 1;
        while n < 16 {
            let mut i = 0;
            while i < n {
                tiny[n][0][16 - n + i] = if i + 4 >= n && (n >= 4 || i + 1 == n) {
                    // The last 4 bytes, or the last one.
                    8 + i - n
                } else if n < 4 {
                    // The first one, and the middle one.
                    8 + 7 * i
                } else if n < 8 {
                    i
                } else if i < n - 8 {
                    8 + i
                } else {
                    8 + i - n
                } as u8;
                i += 1;
            }
            tiny[n][1] = pair(fold_keys(8 * n as u64)).to_le_bytes();
            n += 1;
        }
        tiny
    },
};

/// `ALIGN[n]` is for `new_two`, `next_one` and `next_two` with `n` bytes.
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
        align[n].zeros = !shift(!0, 8 * n);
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

/// `c` x^n modulo p(x), reflected.
const fn shift(mut c: u32, n: usize) -> u32 {
    let mut i = 0;
    while i < n {
        c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        i += 1;
    }
    c
}

/// The first 16 bytes of `bytes` as a vector: one load.
#[inline]
#[target_feature(enable = "sse2")]
fn load(bytes: &[u8]) -> arch::__m128i {
    let bytes: [u8; 16] = bytes[..16].try_into().unwrap();
    let v = u128::from_le_bytes(bytes);
    arch::_mm_set_epi64x((v >> 64) as i64, v as i64)
}

/// Two keys as they go in a vector. With pairs of `u64`, the compiler loads two of these in one
/// instruction only at `opt-level = 3`.
const fn pair(k: [u64; 2]) -> u128 {
    (k[1] as u128) << 64 | k[0] as u128
}

/// A pair of keys as a vector.
#[inline]
#[target_feature(enable = "sse2")]
fn keys(k: u128) -> arch::__m128i {
    arch::_mm_set_epi64x((k >> 64) as i64, k as i64)
}

/// The keys that fold a vector `i` vectors forward, 1 to `FAR`.
#[inline]
#[target_feature(enable = "sse2")]
fn forward(i: usize) -> arch::__m128i {
    load(&TABLES.keys[keys_at(16 * i)..])
}

/// Multiplies both halves of `a` by `keys` and adds the products: `a` folded forward.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn fold128(a: arch::__m128i, keys: arch::__m128i) -> arch::__m128i {
    arch::_mm_xor_si128(
        arch::_mm_clmulepi64_si128(a, keys, 0x00),
        arch::_mm_clmulepi64_si128(a, keys, 0x11),
    )
}

/// `a` folded forward by `keys`, onto `b`.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn fold_onto(a: arch::__m128i, b: arch::__m128i, keys: arch::__m128i) -> arch::__m128i {
    let t1 = arch::_mm_clmulepi64_si128(a, keys, 0x00);
    let t2 = arch::_mm_clmulepi64_si128(a, keys, 0x11);
    arch::_mm_xor_si128(arch::_mm_xor_si128(b, t1), t2)
}

/// An accumulator as an argument or a result, where the compiler passes vectors in registers.
#[cfg(vectors_in_registers)]
mod passed {
    use super::{arch, fold128};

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
        arch::_mm_xor_si128(sum, fold128(x, keys))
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
    use super::arch;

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
    #[target_feature(enable = "sse2")]
    pub fn whole(x: Passed) -> arch::__m128i {
        arch::_mm_unpacklo_epi64(low(x.0), low(x.1))
    }
}

use passed::{fold_in, whole};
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

/// Starts an accumulator from the CRC `crc` of the input so far, in one multiply: the inverse of the
/// CRC goes onto the first four bytes after that input, and this folds them back by a vector.
/// x^(2^32 - 1) is 1 modulo p(x), so back is forward by the rest.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
pub(super) fn begin(crc: u32) -> Passed {
    const BACK: u64 = fold_keys(8 * (0xFFFF_FFFF - 16))[0];
    pass(arch::_mm_clmulepi64_si128(
        arch::_mm_cvtsi32_si128(!crc as i32),
        arch::_mm_set_epi64x(0, BACK as i64),
        0x00,
    ))
}

/// Starts an accumulator from the CRC `crc` of the input so far and the 16 bytes after it, onto whose
/// first four the inverse of the CRC goes.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
pub(super) fn start(crc: u32, first: &[u8; 16]) -> Passed {
    pass(arch::_mm_xor_si128(
        load(first),
        arch::_mm_cvtsi32_si128(!crc as i32),
    ))
}

/// `start` for 4 to 15 bytes of `data`, which go to the top of a vector, after zeros.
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

/// The 1 to 15 bytes of `data` at the top of a vector, after zeros. The work is the same for each
/// length, with no branch for the CPU to guess wrong: what isn't there loads something else, which
/// `gather` leaves out.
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

/// `fold128` for keys known at compile time. Each key is the high half of its vector, which the
/// CPU multiplies by straight from memory: the compiler builds a low half in a general register
/// first.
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

/// x^(128 q - 97) modulo p(x), reflected, for each `q` below 256: the keys of `late`.
static LATE: [u32; NEAR_MAX / 16] = {
    let mut t = [0; NEAR_MAX / 16];
    // x^31, then times x^128 for each next `q`.
    let mut k: u32 = 1;
    let mut q = 1;
    while q < NEAR_MAX / 16 {
        t[q] = k;
        k = shift(k, 128);
        q += 1;
    }
    t
};

/// What the CRC state `crc` adds to the accumulator of the `n` bytes after it, `n` a multiple of 16
/// below `NEAR_MAX`: `crc` x^(8 n - 32) modulo p(x). So a call that waits for the CRC of the one
/// before doesn't wait for every fold of its own input.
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
// CRC `crc` of what came before. Those that say neither take 0 for `crc` for new input. Most take a
// range of lengths with the same work for all of them, so the CPU has few branches to guess wrong
// when lengths vary.
//
// Neither inversion of a CRC is a step of its own. What the two add is the CRC of as many zeros,
// which a table has for each length. Where the length is known here, a constant that goes onto the
// input has the same effect.
//
// `crc` goes in last, so that a call that waits for the CRC of the one before doesn't wait for
// every fold of its own input.
//
// A function for more than one length checks it first. That leaves the check in the first 16 bytes
// of the function, where its jump can't cross a 32-byte line, as one on Skylake and its successors
// must not. Any other length goes to the tables with a jump, which needs no stack frame on Windows,
// as a call would.

/// Never called: rather than a panic, which would make every call save registers.
#[cold]
#[inline(never)]
fn by_bytes(crc: u32, data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(crc, data)
}

/// `by_bytes` for a new CRC, with the parameter of the functions that jump here: they move nothing
/// before their check of the length.
#[cold]
#[inline(never)]
fn new_by_bytes(data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(0, data)
}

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

/// The CRC after `crc` of up to 16 bytes. A new CRC, whose state is 0, takes the least work, as
/// nothing waits for its `crc`. Any other takes the least time from `crc` to the result.
///
/// The tests for a single length come first. When lengths vary, few inputs have that length, so the
/// CPU seldom guesses those tests wrong.
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(super) fn next_16(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    if crc == 0 {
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
        return match data.try_into() {
            Ok(data) => new_vector(data),
            Err(_) => new_by_bytes(data),
        };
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
    if (9..16).contains(&n) {
        return next_two(crc, data);
    }
    if n < 8 {
        return next_one(crc, data);
    }
    crate::unlikely();
    match data.try_into() {
        Ok(data) => next_vector(crc, data),
        Err(_) => by_bytes(crc, data),
    }
}

/// `next_16` for 5 to 7 bytes: at the end of the low half of a vector, they take the Barrett
/// reduction alone.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
fn next_one(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let row = &ALIGN[n];
    let first = u32::from_le_bytes(data[..4].try_into().unwrap()) ^ crc;
    let last = i32::from_le_bytes(data[n - 4..].try_into().unwrap());
    let first = arch::_mm_cvtsi32_si128(first as i32);
    let x = arch::_mm_unpacklo_epi32(first, arch::_mm_cvtsi32_si128(last));
    let x = arch::_mm_shuffle_epi8(x, load(&row.gather));
    remainder(x, arch::_mm_setzero_si128()) ^ row.zeros
}

/// `next_16` for one whole vector, as `new_vector`: the CRC goes onto its first four bytes.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1")]
fn next_vector(crc: u32, data: &[u8; 16]) -> u32 {
    let crc = arch::_mm_xor_si128(load(data), arch::_mm_cvtsi32_si128(crc as i32));
    let y = to_96(arch::_mm_xor_si128(
        crc,
        arch::_mm_set_epi32(ONES as i32, 0, 0, !0),
    ));
    remainder(y, y)
}

/// `next_16` for 9 to 15 bytes. The CRC of `data` alone waits for nothing, and moving `crc` over it
/// takes no multiply.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
fn next_two(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let row = &ALIGN[n];
    let first = i64::from_le_bytes(data[..8].try_into().unwrap());
    let last = i64::from_le_bytes(data[n - 8..].try_into().unwrap());
    let x = arch::_mm_shuffle_epi8(arch::_mm_set_epi64x(first, last), load(&row.gather));
    let y = arch::_mm_clmulepi64_si128(x, keys(FOLD_128), 0x11);
    let sum = remainder(arch::_mm_xor_si128(x, y), y) ^ row.zeros;
    over_zeros(crc, row.over, sum)
}

/// `next_16` for a new CRC of up to 3 bytes, by the tables. The work is the same for each length: a
/// zero, which adds nothing, stands in for a byte that isn't there.
#[inline(always)]
fn new_3(data: &[u8]) -> u32 {
    const OF_ZEROS: [u32; 4] = [0, !shift(!0, 8), !shift(!0, 16), !shift(!0, 24)];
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

// The next four are always inline: the compiler would leave them out of the unlikely blocks that
// call them.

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

/// `next_16` for 2 bytes. What the two inversions of the CRC add goes onto the input, here and
/// below, so that neither is a step that the next call waits for.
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
/// `first` holds the keys for the first vector, whose low half the CRC would go onto. A new CRC has
/// a state of 0, which adds nothing.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn add_crc(y: arch::__m128i, crc: u32, first: arch::__m128i) -> arch::__m128i {
    if crc == 0 {
        return y;
    }
    let crc = arch::_mm_cvtsi32_si128(crc as i32);
    arch::_mm_xor_si128(y, arch::_mm_clmulepi64_si128(crc, first, 0x00))
}

/// The keys that fold each of the last four vectors of an input straight into the 96 bits that
/// `barrett` takes, which end 8 bytes past the input: a vector ending `e` bytes before the end of
/// the input moves `e + 8` bytes. The last vector's high half is already in place, as in `to_96`,
/// so it multiplies by 1.
const ENDS: [u128; 4] = [
    pair(fold_keys(8 * (48 + 8))),
    pair(fold_keys(8 * (32 + 8))),
    pair(fold_keys(8 * (16 + 8))),
    pair([fold_keys(8 * 8)[0], 1]),
];

/// The CRC of 17 to 64 bytes: the first two vectors, then the last two, which keep only the bytes
/// after them. Each folds straight into the 96 bits that `barrett` takes, so no fold waits for
/// another.
///
/// With no more than two vectors in all, the second is the last one, with keys that are zero, and
/// the third is the first one, which is masked away.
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
    let keep = &TABLES.keep[n - 32..][..64];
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
    let third = &data[n - end..];
    let row = &TABLES.rows[n - 17];
    let early = load2(first, second);
    let late = arch::_mm256_and_si256(load2(third, &data[n - 16..]), keys256(row[2], row[3]));
    let sum = fold256(late, keys256(ENDS[2], ENDS[3]));
    let sum = fold_onto256(early, sum, keys256(row[0], row[1]));
    let y = add_crc(halves(sum), crc, keys(row[0]));
    remainder(y, y) ^ TABLES.zeros[n - 17]
}

/// `up_to_128` with two vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
pub(super) fn up_to_128_avx2(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let (first, last) = (&data[..64], &data[n - 64..]);
    let keep = &TABLES.keep[n - 32..][..64];
    let late = arch::_mm256_and_si256(load256(last), load256(keep));
    let last = arch::_mm256_and_si256(load256(&last[32..]), load256(&keep[32..]));
    let sum = fold256(last, keys256(ENDS[2], ENDS[3]));
    let sum = fold_onto256(late, sum, keys256(ENDS[0], ENDS[1]));
    let k = &TABLES.keys[keys_at(n - 8)..][..64];
    let sum = fold_onto256(load256(&first[32..]), sum, load256(&k[32..]));
    let sum = fold_onto256(load256(first), sum, load256(k));
    let y = add_crc(halves(sum), crc, load(k));
    remainder(y, y) ^ TABLES.zeros[n - 17]
}

/// Two vectors as one.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx,avx2")]
fn load2(low: &[u8], high: &[u8]) -> arch::__m256i {
    arch::_mm256_set_m128i(load(high), load(low))
}

/// The exclusive or of the two halves of `y`.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "sse2,avx,avx2")]
fn halves(y: arch::__m256i) -> arch::__m128i {
    arch::_mm_xor_si128(
        arch::_mm256_castsi256_si128(y),
        arch::_mm256_extracti128_si256(y, 1),
    )
}

/// `start` for 32 bytes.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx,avx2")]
fn start256(crc: u32, data: &[u8]) -> arch::__m256i {
    arch::_mm256_xor_si256(
        load256(data),
        arch::_mm256_set_epi64x(0, 0, 0, i64::from(!crc)),
    )
}

/// `fold_onto256`, with the low halves' products added last: `start256` puts the CRC there, so a
/// call that waits for the CRC of the one before waits for one addition fewer.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx,avx2,vpclmulqdq")]
fn crc_onto256(a: arch::__m256i, b: arch::__m256i, keys: arch::__m256i) -> arch::__m256i {
    let b = arch::_mm256_xor_si256(b, arch::_mm256_clmulepi64_epi128(a, keys, 0x11));
    arch::_mm256_xor_si256(b, arch::_mm256_clmulepi64_epi128(a, keys, 0x00))
}

/// The CRC after `crc` of `data`, 129 to 256 bytes, with one branch that the CPU can guess wrong
/// when lengths vary. Each vector folds straight into `barrett`'s 96 bits, as in `up_to_64`, so
/// no fold waits for another, and the first one, which has the CRC state, goes last. The last 1 to
/// 32 bytes take two vectors, without the bytes before them.
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx")]
#[inline(never)]
pub(super) fn crc_near(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(129..=256).contains(&len) {
        return by_bytes(crc, data);
    }
    let (end, keep) = (&data[len - 32..], &TABLES.keep[65 + (len - 1) % 32..]);
    let mut sum = to_96(arch::_mm_and_si128(load(&end[16..]), load(&keep[16..])));
    let x = arch::_mm_and_si128(load(end), load(keep));
    sum = fold_onto(x, sum, keys(ENDS[2]));
    // The vectors before those bytes, from slices of a fixed length: at `opt-level = 1`, the
    // compiler checks the range of each load from any other.
    let (first, rest) = data[..len - 1].split_at(128);
    let at = keys_at(len - 8);
    let k = &TABLES.keys[at..at + 16 * 14];
    each!(i in [1 2 3 4 5 6 7] {
        sum = fold_onto(load(&first[16 * i..]), sum, load(&k[16 * i..]));
    });
    'done: {
        each!(i in [0 2 4] {
            if rest.len() < 16 * i + 32 {
                break 'done;
            }
            let pair = &rest[16 * i..16 * i + 32];
            let k = &k[16 * (8 + i)..16 * (10 + i)];
            sum = fold_onto(load(pair), sum, load(k));
            sum = fold_onto(load(&pair[16..]), sum, load(&k[16..]));
        });
    }
    let x = arch::_mm_xor_si128(load(first), arch::_mm_cvtsi32_si128(!crc as i32));
    barrett(fold_onto(x, sum, load(k)))
}

/// `crc_near` for a CPU that multiplies 256 bits at a time, with as few vectors as hold the input.
#[cfg(stable_vpclmulqdq)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
#[cfg_attr(windows, inline(never))]
#[cfg_attr(not(windows), inline)]
pub(super) fn crc_near_avx2(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(129..=256).contains(&len) {
        return by_bytes(crc, data);
    }
    let last = arch::_mm256_and_si256(
        load256(&data[len - 32..]),
        load256(&TABLES.keep[65 + (len - 1) % 32..]),
    );
    let mut sum = fold256(last, keys256(ENDS[2], ENDS[3]));
    // Slices of a fixed length, as in `crc_near`.
    let (first, rest) = data[..len - 1].split_at(128);
    let at = keys_at(len - 8);
    let k = &TABLES.keys[at..at + 16 * 14];
    each!(i in [2 4 6] {
        sum = fold_onto256(load256(&first[16 * i..]), sum, load256(&k[16 * i..]));
    });
    'done: {
        each!(i in [0 2 4] {
            if rest.len() < 16 * i + 32 {
                break 'done;
            }
            let pair = &rest[16 * i..16 * i + 32];
            sum = fold_onto256(load256(pair), sum, load256(&k[16 * (8 + i)..]));
        });
    }
    sum = crc_onto256(start256(crc, first), sum, load256(k));
    barrett(halves(sum))
}

/// The CRC after `crc` of `data`, whole blocks of 64 bytes, less than `NEAR_MAX` bytes in all. With
/// no last vector to cut to length, this takes the fewest instructions. The state of a new CRC is a
/// constant and goes in first. Any other goes in last, as in `crc_streams!`.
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
    // Skylake to Comet Lake decode a jump slowly if it crosses or ends at a 32-byte boundary.
    // Counting the blocks, and adding `high` after the second test of `crc`, keeps the jumps here
    // off one.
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

/// The CRC after `crc` of `data`, 257 to `MID_MAX` bytes, with one branch that the CPU can guess
/// wrong when lengths vary. Four streams take three turns at the first 256 bytes, whatever the
/// length. Then they take one vector each in turn, as in `sum_streams!`.
///
/// Eight streams keep a multiplier busier that takes seven cycles, but at this length, what they
/// add at the start and at the end takes longer than that saves.
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx")]
#[inline(never)]
pub(super) fn crc_mid(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(257..=MID_MAX).contains(&len) {
        return by_bytes(crc, data);
    }
    // The last bytes, up to a vector.
    let n = (len - 1) % 16 + 1;
    let last = arch::_mm_and_si128(load(&data[len - 16..]), load(&TABLES.keep[80 + n..]));
    let mut sum = to_96(last);
    // One byte less, so that a last vector that is whole doesn't count as one of the rest.
    let (first, mut rest) = data[..len - 1].split_at(256);
    let k = keys(TURN_64);
    let mut v = [k; 4];
    each!(i in 0..4 { v[i] = load(&first[16 * i..]) });
    // The state of a new CRC is a constant and goes in first. Any other goes in after the turns
    // that every length takes, for the reason in `crc_streams!`, and with a key that is a constant.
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
    let [mut a, mut b, mut c, mut d] = v;
    let v = loop {
        if rest.len() < 16 {
            break [a, b, c, d];
        }
        a = fold_onto(a, load(rest), k);
        if rest.len() < 32 {
            break [b, c, d, a];
        }
        b = fold_onto(b, load(&rest[16..32]), k);
        if rest.len() < 48 {
            break [c, d, a, b];
        }
        c = fold_onto(c, load(&rest[32..48]), k);
        if rest.len() < 64 {
            break [d, a, b, c];
        }
        d = fold_onto(d, load(&rest[48..64]), k);
        rest = &rest[64..];
    };
    each!(i in 0..4 { sum = fold_onto(v[i], sum, load(&ends[16 * i..])) });
    barrett(sum)
}

/// Folds the vectors in `$rest` onto four in turn, then each of the four to the end with its keys
/// from `$ends`, which has them in the order that the streams end. Returns the sum of those folds
/// and `$sum`, 128 bits. The four are `$first` and those after it in `$four`. `$late` goes onto the
/// first stream after its last turn. `$width` has the operations on a vector.
///
/// A macro, because the compiler would leave a function this long out of line.
macro_rules! sum_streams {
    ($width:ident, $first:expr, $four:expr, $rest:expr, $late:expr, $ends:expr, $sum:expr) => {{
        const N: usize = $width::BYTES;
        const TURN: u128 = pair(fold_keys(8 * 4 * N as u64));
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
        let mut a = $first;
        let mut b = $width::load(&four[N..]);
        let mut c = $width::load(&four[2 * N..]);
        let mut d = $width::load(&four[3 * N..]);
        // Written out, with an exit after each vector. The compiler would unroll a loop over
        // single ones, and the vectors left over would take another branch to guess wrong.
        let k = $width::splat(TURN);
        loop {
            if rest.len() < N {
                break;
            }
            a = $width::fold_onto(a, $width::load(rest), k);
            if rest.len() < 2 * N {
                break;
            }
            b = $width::fold_onto(b, $width::load(&rest[N..2 * N]), k);
            if rest.len() < 3 * N {
                break;
            }
            c = $width::fold_onto(c, $width::load(&rest[2 * N..3 * N]), k);
            if rest.len() < 4 * N {
                break;
            }
            d = $width::fold_onto(d, $width::load(&rest[3 * N..4 * N]), k);
            rest = &rest[4 * N..];
        }
        // The first stream goes last: the next call waits for `$first` or `$late`.
        let a = $width::xor(a, $late);
        let sum = $width::fold_onto(c, $width::fold_onto(d, $sum, kd), kc);
        $width::narrow($width::fold_onto(a, $width::fold_onto(b, sum, kb), ka))
    }};
}

/// `sum_streams!` with eight streams, for vectors of 128 bits. Where a multiply takes seven cycles,
/// as from Skylake to Comet Lake, four such streams would leave the multiplier waiting.
///
/// At the exits, the streams change places, not the keys: there are too few registers for both.
macro_rules! sum_eight_streams {
    ($width:ident, $first:expr, $eight:expr, $rest:expr, $late:expr, $ends:expr, $sum:expr) => {{
        const N: usize = $width::BYTES;
        const TURN: u128 = pair(fold_keys(8 * 8 * N as u64));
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
        // Long input goes through a loop with one jump. Skylake to Comet Lake decode a jump slowly
        // if it crosses or ends at a 32-byte boundary, and in the second loop, the place of the
        // function decides whether seven of the eight do or none. Shorter input skips this loop:
        // when lengths vary, its end is one more jump that the CPU guesses wrong.
        while rest.len() >= 8 * 8 * N {
            each!(i in 0..8 {
                v[i] = $width::fold_onto(v[i], $width::load(&rest[i * N..(i + 1) * N]), k);
            });
            rest = &rest[8 * N..];
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = v;
        let v: [$width::V; 8] = loop {
            if rest.len() < N {
                break [$width::xor(a, late), b, c, d, e, f, g, h];
            }
            a = $width::fold_onto(a, $width::load(rest), k);
            if rest.len() < 2 * N {
                break [b, c, d, e, f, g, h, $width::xor(a, late)];
            }
            b = $width::fold_onto(b, $width::load(&rest[N..2 * N]), k);
            if rest.len() < 3 * N {
                break [c, d, e, f, g, h, $width::xor(a, late), b];
            }
            c = $width::fold_onto(c, $width::load(&rest[2 * N..3 * N]), k);
            if rest.len() < 4 * N {
                break [d, e, f, g, h, $width::xor(a, late), b, c];
            }
            d = $width::fold_onto(d, $width::load(&rest[3 * N..4 * N]), k);
            if rest.len() < 5 * N {
                break [e, f, g, h, $width::xor(a, late), b, c, d];
            }
            e = $width::fold_onto(e, $width::load(&rest[4 * N..5 * N]), k);
            if rest.len() < 6 * N {
                break [f, g, h, $width::xor(a, late), b, c, d, e];
            }
            f = $width::fold_onto(f, $width::load(&rest[5 * N..6 * N]), k);
            if rest.len() < 7 * N {
                break [g, h, $width::xor(a, late), b, c, d, e, f];
            }
            g = $width::fold_onto(g, $width::load(&rest[6 * N..7 * N]), k);
            if rest.len() < 8 * N {
                break [h, $width::xor(a, late), b, c, d, e, f, g];
            }
            h = $width::fold_onto(h, $width::load(&rest[7 * N..8 * N]), k);
            rest = &rest[8 * N..];
        };
        let mut sum = $sum;
        each!(i in 0..8 { sum = $width::fold_onto(v[i], sum, $width::load(&ends[i * N..])) });
        $width::narrow(sum)
    }};
}

/// Generates a kernel for `$count` vectors of a width or more: the CRC after `crc` of `data`.
/// `$width` has the operations on such vectors, and `$sum_streams` is for as many streams.
///
/// The streams take turns at the whole vectors. Then each folds straight to the end, as do the last
/// bytes, so that each vector folds once and no fold at the end waits for another.
///
/// When lengths vary, the CPU has one branch to guess wrong, the one that ends the turns. What
/// doesn't wait for the streams comes before it, so that little is left to do after a wrong guess.
macro_rules! crc_streams {
    ($name:ident, $width:ident, $count:literal $sum_streams:ident, $features:literal $(,)?) => {
        #[target_feature(enable = $features)]
        #[inline(never)]
        pub(super) fn $name(crc: u32, data: &[u8]) -> u32 {
            const N: usize = $width::BYTES;
            let len = data.len();
            // The last bytes, up to a vector, but none of the first vectors.
            let n = if len > $count * N {
                (len - 1) % N + 1
            } else {
                0
            };
            let whole = data.get(..len - n);
            let Some((firsts, rest)) = whole.and_then(|x| x.split_first_chunk::<{ $count * N }>())
            else {
                return by_bytes(crc, data);
            };
            let zero = $width::widen(arch::_mm_setzero_si128());
            let mut sum = zero;
            if n > 0 {
                let last = $width::load(&data[len - N..]);
                let last = $width::and(last, $width::load(&TABLES.keep[96 - N + n..]));
                sum = $width::fold(last, $width::load(&TABLES.keys[keys_at(N - 8)..]));
            }
            // The state of a new CRC is a constant and goes in first. So does any other if there
            // are no turns, or so many that they take most of the time. Otherwise it goes in last
            // (see `late`), so that a call that waits for the CRC of the one before doesn't wait
            // for every turn.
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
    };
}

/// Generates a kernel for as much input as `crc_streams!` takes: the accumulator `x` with `data`
/// added.
macro_rules! fold_streams {
    (
        $name:ident, $width:ident, $count:literal $sum_streams:ident, $features:literal $(,)?
    ) => {
        #[target_feature(enable = $features)]
        #[inline(never)]
        pub(super) fn $name(x: Passed, data: &[u8]) -> Passed {
            const N: usize = $width::BYTES;
            let len = data.len();
            let n = if len > $count * N {
                (len - 1) % N + 1
            } else {
                0
            };
            let whole = data.get(..len - n);
            let Some((firsts, rest)) = whole.and_then(|x| x.split_first_chunk::<{ $count * N }>())
            else {
                return by_vectors(x, data);
            };
            let zero = $width::widen(arch::_mm_setzero_si128());
            // The accumulator is one vector of 128 bits, just before the input.
            let x = $width::widen(fold_in(x, arch::_mm_setzero_si128(), forward(1)));
            let first = $width::xor($width::load(firsts), x);
            // The vector that ends the input. Its top 128 bits, already in place, go in as they
            // are, and have keys that are zero.
            let mut last = $width::load(&firsts[($count - 1) * N..]);
            let mut sum = zero;
            if n > 0 {
                last = $width::load(&data[len - N..]);
                last = $width::and(last, $width::load(&TABLES.keep[96 - N + n..]));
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

/// Never called: `fold_streams!` for less input than its first vectors take.
#[cold]
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
fn by_vectors(x: Passed, data: &[u8]) -> Passed {
    data.chunks(16).fold(x, |x, data| fold_16(x, data))
}

/// Vectors of 128 bits, for `sum_streams!`.
mod xmm {
    use super::arch;
    pub(super) use super::{fold128 as fold, fold_onto, keys as splat, load};
    pub use arch::{__m128i as V, _mm_and_si128 as and, _mm_xor_si128 as xor};

    pub const BYTES: usize = 16;

    /// `x` as a vector: the other widths add zeros.
    #[inline]
    #[target_feature(enable = "sse2")]
    pub fn widen(x: V) -> V {
        x
    }

    /// The exclusive or of the 128-bit lanes, and the last lane: this has only one.
    pub use {widen as narrow, widen as top};
}

/// Vectors of 256 bits, for `sum_streams!`.
#[cfg(stable_vpclmulqdq)]
mod ymm {
    use super::{arch, keys256};
    pub(super) use super::{
        fold256 as fold, fold_onto256 as fold_onto, halves as narrow, load256 as load,
    };
    pub use arch::_mm256_zextsi128_si256 as widen;
    pub use arch::{__m256i as V, _mm256_and_si256 as and, _mm256_xor_si256 as xor};

    pub const BYTES: usize = 32;

    /// The keys `k` for each lane.
    #[inline]
    #[target_feature(enable = "avx")]
    pub fn splat(k: u128) -> V {
        keys256(k, k)
    }

    #[inline]
    #[target_feature(enable = "avx2")]
    pub fn top(v: V) -> arch::__m128i {
        arch::_mm256_extracti128_si256(v, 1)
    }
}

/// Vectors of 512 bits, for `sum_streams!`.
#[cfg(stable_vpclmulqdq)]
mod zmm {
    use super::{arch, halves, keys};
    pub(super) use super::{fold512 as fold, fold_onto512 as fold_onto, load512 as load};
    pub use arch::_mm512_zextsi128_si512 as widen;
    pub use arch::{__m512i as V, _mm512_and_si512 as and, _mm512_xor_si512 as xor};

    pub const BYTES: usize = 64;

    #[inline]
    #[target_feature(enable = "avx512f")]
    pub fn splat(k: u128) -> V {
        arch::_mm512_broadcast_i32x4(keys(k))
    }

    #[inline]
    #[target_feature(enable = "avx512f,avx2")]
    pub fn narrow(v: V) -> arch::__m128i {
        let (low, high) = (
            arch::_mm512_castsi512_si256(v),
            arch::_mm512_extracti64x4_epi64(v, 1),
        );
        halves(arch::_mm256_xor_si256(low, high))
    }

    #[inline]
    #[target_feature(enable = "avx512f")]
    pub fn top(v: V) -> arch::__m128i {
        arch::_mm512_extracti32x4_epi32(v, 3)
    }
}

crc_streams!(
    crc_streams, xmm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3",
);
fold_streams!(
    fold_streams, xmm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3",
);
crc_streams!(
    crc_streams_avx, xmm, 8 sum_eight_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx",
);
fold_streams!(
    fold_streams_avx, xmm, 8 sum_eight_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx",
);
#[cfg(stable_vpclmulqdq)]
crc_streams!(
    crc_streams_avx2, ymm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq",
);
#[cfg(stable_vpclmulqdq)]
fold_streams!(
    fold_streams_avx2, ymm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq",
);
#[cfg(stable_vpclmulqdq)]
crc_streams!(
    crc_streams_avx512, zmm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f",
);
#[cfg(stable_vpclmulqdq)]
fold_streams!(
    fold_streams_avx512, zmm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f",
);

// With `AVX-512VL`, the compiler merges a fold's two XORs into one instruction. That leaves the
// multiplier's port free more often: on Ice Lake, Emerald Rapids and Granite Rapids, a CRC of 257
// to 700 bytes takes 10 to 16% less time.
#[cfg(stable_vpclmulqdq)]
crc_streams!(
    crc_streams_vl128, xmm, 8 sum_eight_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,avx512f,avx512vl",
);
#[cfg(stable_vpclmulqdq)]
fold_streams!(
    fold_streams_vl128, xmm, 8 sum_eight_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,avx512f,avx512vl",
);
#[cfg(stable_vpclmulqdq)]
crc_streams!(
    crc_streams_vl256, ymm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl",
);
#[cfg(stable_vpclmulqdq)]
fold_streams!(
    fold_streams_vl256, ymm, 4 sum_streams,
    "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl",
);

/// The byte of `Tables::keys` where the keys start that fold a vector to the end of `n` more
/// bytes, up to `FAR` vectors and 15 bytes. The entries after it are for a vector 16 bytes
/// further on, then 32 and so on, and zero for one at the end or past it.
#[inline]
const fn keys_at(n: usize) -> usize {
    debug_assert!(n < 16 * (FAR + 1));
    // 16 * (ROW * (n % 16) + FAR + 1 - n / 16)
    (16 * ROW + 1) * (n % 16) + 16 * (FAR + 1) - n
}

/// The vectors that hold the last `n` bytes of `data`, 1 to `TAIL`, where `data` has 16 bytes or
/// more. The first three start 0, 16 and 32 bytes into them, and each that would pass the end of
/// `data` moves back to end there, where its keys are zero. The last one ends `data`, with only
/// the bytes that no other vector folds.
#[inline]
#[target_feature(enable = "sse2")]
fn tail_vectors(data: &[u8], n: usize) -> [arch::__m128i; 4] {
    debug_assert!((1..=TAIL).contains(&n) && n <= data.len() && data.len() >= 16);
    let (from, last) = (data.len() - n, data.len() - 16);
    let vector = |i: usize| load(&data[(from + 16 * i).min(last)..]);
    let keep = load(&TABLES.keep[(n - 1) % 16 + 81..]);
    [
        vector(0),
        vector(1),
        vector(2),
        arch::_mm_and_si128(load(&data[last..]), keep),
    ]
}

/// Folds the last `n` bytes of `data`, as `tail_vectors` takes them, into the accumulator `x`.
/// `Tables::keys` has the keys for it at `at`, and those for the first three vectors from `after`.
/// `sum` is what the bytes before them fold to.
///
/// The work is the same for each count of bytes, so the CPU has no branch to guess wrong when
/// lengths vary. Each vector folds straight to the end of `data` with the keys for its distance in
/// bytes, so no fold waits for another: the next call waits for one multiply and the XORs.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
fn fold_tail(
    x: Passed,
    sum: arch::__m128i,
    data: &[u8],
    n: usize,
    at: usize,
    after: usize,
) -> Passed {
    let v = tail_vectors(data, n);
    let k = |i: usize| load(&TABLES.keys[after + 16 * i..]);
    let sum = arch::_mm_xor_si128(
        arch::_mm_xor_si128(sum, v[3]),
        arch::_mm_xor_si128(
            fold128(v[0], k(0)),
            arch::_mm_xor_si128(fold128(v[1], k(1)), fold128(v[2], k(2))),
        ),
    );
    pass(fold_in(x, sum, load(&TABLES.keys[at..])))
}

/// `fold_tail` that multiplies two of the vectors at a time, on a CPU that multiplies wide
/// vectors and mostly waits for the multiplier. The accumulator stays on its own: packed with a
/// vector, its product would wait to be taken out of the pair, and the next call waits for it.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,avx,avx2,vpclmulqdq")]
fn fold_tail_avx2(
    x: Passed,
    sum: arch::__m128i,
    data: &[u8],
    n: usize,
    at: usize,
    after: usize,
) -> Passed {
    let v = tail_vectors(data, n);
    let far = fold256(
        arch::_mm256_set_m128i(v[1], v[0]),
        load256(&TABLES.keys[after..]),
    );
    let rest = arch::_mm_xor_si128(
        arch::_mm_xor_si128(sum, v[3]),
        arch::_mm_xor_si128(
            arch::_mm_xor_si128(
                arch::_mm256_castsi256_si128(far),
                arch::_mm256_extracti128_si256(far, 1),
            ),
            fold128(v[2], load(&TABLES.keys[after + 32..])),
        ),
    );
    pass(fold_in(x, rest, load(&TABLES.keys[at..])))
}

/// Returns the accumulator `x` with the up to 16 bytes of `data` added: the input it holds, without
/// reducing it to a CRC.
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(super) fn fold_16(x: Passed, data: &[u8]) -> Passed {
    if (1..16).contains(&data.len()) {
        fold_tiny(x, data)
    } else if data.len() == 16 {
        // One whole vector, which input often comes in: no key to look up.
        pass(fold_in(x, load(data), forward(1)))
    } else {
        x
    }
}

/// Generates `fold_short`, which is `fold_16` for 17 to `TAIL` bytes.
macro_rules! fold_short {
    ($(#[$attr:meta])* $name:ident, $tail:ident) => {
        $(#[$attr])*
        #[inline]
        pub(super) fn $name(x: Passed, data: &[u8]) -> Passed {
            let n = data.len();
            debug_assert!((17..=TAIL).contains(&n));
            let at = keys_at(n);
            $tail(x, arch::_mm_setzero_si128(), data, n, at, at + 16)
        }
    };
}

fold_short!(
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
    fold_short,
    fold_tail
);
#[cfg(stable_vpclmulqdq)]
fold_short!(
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
    fold_short_avx2,
    fold_tail_avx2
);

/// Generates `fold_many`, which is `fold_16` for more than `TAIL` bytes, up to `SHORT` vectors and
/// 15 bytes: whole blocks of `TAIL` bytes with `$blocks`, then the last 1 to `TAIL` with `$tail`.
macro_rules! fold_many {
    ($(#[$attr:meta])* $name:ident, $blocks:ident, $tail:ident) => {
        $(#[$attr])*
        // On Windows, longer input would have the shorter save registers.
        #[cfg_attr(windows, inline(never))]
        #[cfg_attr(not(windows), inline)]
        pub(super) fn $name(x: Passed, data: &[u8]) -> Passed {
            let n = data.len();
            debug_assert!(n > TAIL && n < 16 * (SHORT + 1));
            // The tail takes a byte or more, so the blocks are the whole ones before the last
            // byte. `Tables::keys` has those for the accumulator, then for each vector of the
            // blocks, then for those of the tail.
            let (at, bytes) = (keys_at(n), (n - 1) / TAIL * TAIL);
            let after = at + 16 + bytes;
            let sum = $blocks(&data[..n - 1], &TABLES.keys[at + 16..after]);
            // The tail's vectors are all in the last `TAIL` bytes. An array of them needs no
            // bounds checks.
            let end = data.last_chunk::<TAIL>().unwrap();
            $tail(x, sum, end, n - bytes, at, after)
        }
    };
}

fold_many!(
    #[target_feature(enable = "pclmulqdq,sse2")]
    fold_many,
    fold_blocks,
    fold_tail
);
#[cfg(stable_vpclmulqdq)]
fold_many!(
    #[target_feature(enable = "pclmulqdq,sse2,avx,avx2,vpclmulqdq")]
    fold_many_avx2,
    fold_blocks_avx2,
    fold_tail_avx2
);

/// Returns the sum of the whole blocks of `TAIL` bytes in `data`, up to four, with each vector
/// folded forward by its keys in `k`, which has as many bytes for each block.
///
/// Straight-line code for each block: a loop would end in one more branch for the CPU to guess.
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
#[allow(unused_assignments)] // of the last block
fn fold_blocks(mut data: &[u8], mut k: &[u8]) -> arch::__m128i {
    let mut sum = arch::_mm_setzero_si128();
    'done: {
        each!(_block in 0..4 {
            let (Some((block, rest)), Some((four, more))) =
                (data.split_first_chunk::<TAIL>(), k.split_first_chunk::<TAIL>())
            else {
                break 'done;
            };
            each!(i in 0..4 {
                let pair = fold128(load(&block[16 * i..]), load(&four[16 * i..]));
                sum = arch::_mm_xor_si128(sum, pair);
            });
            (data, k) = (rest, more);
        });
    }
    sum
}

/// `fold_blocks` that folds the vectors two at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2,avx,avx2,vpclmulqdq")]
#[allow(unused_assignments)] // of the last block
fn fold_blocks_avx2(mut data: &[u8], mut k: &[u8]) -> arch::__m128i {
    let mut pairs = arch::_mm256_setzero_si256();
    'done: {
        each!(_block in 0..4 {
            let (Some((block, rest)), Some((four, more))) =
                (data.split_first_chunk::<TAIL>(), k.split_first_chunk::<TAIL>())
            else {
                break 'done;
            };
            each!(i in 0..2 {
                let pair = fold256(load256(&block[32 * i..]), load256(&four[32 * i..]));
                pairs = arch::_mm256_xor_si256(pairs, pair);
            });
            (data, k) = (rest, more);
        });
    }
    arch::_mm_xor_si128(
        arch::_mm256_castsi256_si128(pairs),
        arch::_mm256_extracti128_si256(pairs, 1),
    )
}

/// The keys for two vectors in a row as one.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx")]
fn keys256(first: u128, second: u128) -> arch::__m256i {
    arch::_mm256_set_epi64x(
        (second >> 64) as i64,
        second as i64,
        (first >> 64) as i64,
        first as i64,
    )
}

/// `fold128` for two vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx2,vpclmulqdq")]
fn fold256(a: arch::__m256i, keys: arch::__m256i) -> arch::__m256i {
    arch::_mm256_xor_si256(
        arch::_mm256_clmulepi64_epi128(a, keys, 0x00),
        arch::_mm256_clmulepi64_epi128(a, keys, 0x11),
    )
}

/// `fold128` for four vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx512f,vpclmulqdq")]
fn fold512(a: arch::__m512i, keys: arch::__m512i) -> arch::__m512i {
    arch::_mm512_xor_si512(
        arch::_mm512_clmulepi64_epi128(a, keys, 0x00),
        arch::_mm512_clmulepi64_epi128(a, keys, 0x11),
    )
}

/// The `i`-th 8 bytes of `bytes` as an integer.
#[cfg(stable_vpclmulqdq)]
#[inline]
fn quad(bytes: &[u8], i: usize) -> i64 {
    i64::from_le_bytes(bytes[8 * i..8 * i + 8].try_into().unwrap())
}

/// The first 32 bytes of `bytes` as a vector: one load.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx")]
fn load256(bytes: &[u8]) -> arch::__m256i {
    arch::_mm256_set_m128i(load(&bytes[16..32]), load(&bytes[..16]))
}

/// The first 64 bytes of `bytes` as a vector.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx512f")]
fn load512(bytes: &[u8]) -> arch::__m512i {
    let b: &[u8; 64] = bytes[..64].try_into().unwrap();
    arch::_mm512_set_epi64(
        quad(b, 7),
        quad(b, 6),
        quad(b, 5),
        quad(b, 4),
        quad(b, 3),
        quad(b, 2),
        quad(b, 1),
        quad(b, 0),
    )
}

/// `fold_onto` for two vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx2,vpclmulqdq")]
fn fold_onto256(a: arch::__m256i, b: arch::__m256i, keys: arch::__m256i) -> arch::__m256i {
    let t1 = arch::_mm256_clmulepi64_epi128(a, keys, 0x00);
    let t2 = arch::_mm256_clmulepi64_epi128(a, keys, 0x11);
    arch::_mm256_xor_si256(arch::_mm256_xor_si256(b, t1), t2)
}

/// `fold_onto` for four vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx512f,vpclmulqdq")]
fn fold_onto512(a: arch::__m512i, b: arch::__m512i, keys: arch::__m512i) -> arch::__m512i {
    let t1 = arch::_mm512_clmulepi64_epi128(a, keys, 0x00);
    let t2 = arch::_mm512_clmulepi64_epi128(a, keys, 0x11);
    arch::_mm512_xor_si512(arch::_mm512_xor_si512(b, t1), t2)
}

//! Folds input into the accumulator of a `Hasher` that takes its input in pieces.
//!
//! Such a `Hasher` doesn't reduce its input to a CRC after each piece: that costs three multiplies
//! in series, and the next piece waits for them. Its accumulator holds the input so far as 128
//! unreduced bits instead. `fold_into` folds the accumulator and each new vector straight to the
//! end of the new input, each with the keys for its own distance, so no fold waits for another:
//! the next piece waits for one multiply and the XORs after it.
//!
//! Every function here is safe. From Rust 1.87, an intrinsic is safe to call in a function that
//! enables its target features, and `build.rs` compiles this module only from there. Calling one
//! of these functions from outside is still unsafe, as the CPU might lack its features:
//! `State::update` does that.
#![forbid(unsafe_code)]
// `build.rs` gates the `VPCLMULQDQ` intrinsics to rustc >= 1.89.
#![allow(clippy::incompatible_msrv)]

use super::arch;
use super::{BARRETT_G, BARRETT_MU, K1, K2, K3, K4};
#[cfg(stable_vpclmulqdq)]
use super::{K_1024_HIGH, K_1024_LOW, K_2048_HIGH, K_2048_LOW, MIN_AVX512_BYTES};
use crate::combine::{fold_keys, next_fold_keys};

/// The most whole vectors that go straight to the end of an input, each with its own keys. More
/// take the kernel that folds four vectors at a time.
const SHORT: usize = 16;

/// The most bytes that `fold_tail` takes: four vectors.
const TAIL: usize = 64;

/// The longest first input of a new `Hasher` that goes through the `once` functions where the CPU
/// multiplies 256 bits at a time: eight vectors. Without that, one byte less.
pub(super) const ONCE_MAX: usize = 128;

/// The most bytes, plus one, that the `crc_streams` functions take: `LATE` has a key for each 16.
pub(super) const NEAR_MAX: usize = 4096;

/// The entries of `KEYS` for one remainder of a byte count by 16.
const ROW: usize = SHORT + 4;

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

/// The keys that fold a vector forward by each count of bytes, from 1 to 15 more than `SHORT`
/// vectors, where `keys_at` finds them. A row holds the counts with one remainder by 16, from the
/// most bytes down, then zeros: the keys for `n` bytes are followed by those for 16 bytes fewer,
/// then 32 and so on, which are zero from no bytes down. The last `SHORT` entries only pad: with
/// them, the compiler can tell that every index is inside.
static KEYS: Lines<[u128; 16 * ROW + SHORT]> = Lines({
    let mut keys = [0; 16 * ROW + SHORT];
    let mut k = fold_keys(8);
    let mut n = 1;
    while n < 16 * (SHORT + 1) {
        keys[ROW * (n % 16) + SHORT - n / 16] = pair(k);
        k = next_fold_keys(k);
        n += 1;
    }
    keys
});

/// `GATHER[n]` is the `pshufb` mask that moves the `n` bytes that `fold_tiny` loads to the top of
/// a vector, in their order, and zeroes the rest.
static GATHER: Lines<[[u8; 16]; 16]> = Lines({
    let mut masks = [[0x80; 16]; 16];
    let mut n = 0;
    while n < 16 {
        let mut i = 0;
        while i < n {
            // `fold_tiny` loads 8 bytes to 0, then 4 to 8, 2 to 12 and 1 to 14: each count that
            // `n` has in binary.
            masks[n][16 - n + i] = if i < n & 8 {
                i
            } else if i < n & 12 {
                8 + i - (n & 8)
            } else if i < n & 14 {
                12 + i - (n & 12)
            } else {
                14
            } as u8;
            i += 1;
        }
        n += 1;
    }
    masks
});

/// `FOLD[i]` holds the keys that fold a vector forward by `i + 1` bytes, 1 to 64: `KEYS` without
/// the arithmetic that finds an entry there.
static FOLD: Lines<[u128; 64]> = Lines({
    let mut keys = [0; 64];
    let mut k = fold_keys(8);
    let mut i = 0;
    while i < 64 {
        keys[i] = pair(k);
        k = next_fold_keys(k);
        i += 1;
    }
    keys
});

/// `KEEP[96 - m + n..][..m]` is the mask that keeps the top `n` bytes of `m` bytes, up to 64.
/// The masks start halfway through a cache line, where no load from them for 16 bytes or 33 to
/// 64 straddles two lines; the zeros before only pad.
static KEEP: Lines<[u8; 160]> = Lines({
    let mut mask = [0; 160];
    let mut i = 96;
    while i < 160 {
        mask[i] = 0xFF;
        i += 1;
    }
    mask
});

/// `PLACE[n]` is for `place` with `n` bytes, 4 to 15: the `pshufb` mask that moves them from
/// their two halves to the end of a vector's low half, or from 9 bytes to the end of the vector,
/// and zeroes the rest, then the state of a new CRC where the first four land.
static PLACE: Lines<[[[u8; 16]; 2]; 16]> = Lines({
    let mut place = [[[0x80; 16], [0; 16]]; 16];
    let mut n = 4;
    while n < 16 {
        let (half, end) = if n <= 8 { (4, 8) } else { (8, 16) };
        let mut i = 0;
        while i < n {
            // The first half holds the bytes before the last half, which starts `half` in.
            place[n][0][end - n + i] = if i < n - half { i } else { 2 * half + i - n } as u8;
            if i < 4 {
                place[n][1][end - n + i] = 0xFF;
            }
            i += 1;
        }
        n += 1;
    }
    place
});

/// The first 16 bytes of `bytes` as a vector: one load.
#[inline]
#[target_feature(enable = "sse2")]
fn load(bytes: &[u8]) -> arch::__m128i {
    let bytes: [u8; 16] = bytes[..16].try_into().unwrap();
    let v = u128::from_le_bytes(bytes);
    arch::_mm_set_epi64x((v >> 64) as i64, v as i64)
}

/// Loads the next 16 bytes of `data` and advances `data` past them.
#[inline]
#[target_feature(enable = "sse2")]
fn get(data: &mut &[u8]) -> arch::__m128i {
    let v = load(data);
    *data = &data[16..];
    v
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

/// The keys that fold a vector `i` vectors forward, 1 to `SHORT`.
#[inline]
#[target_feature(enable = "sse2")]
fn forward(i: usize) -> arch::__m128i {
    keys(KEYS[SHORT - i])
}

/// Multiplies both halves of `a` by `keys` and adds the products: `a` folded forward.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2")]
fn fold128(a: arch::__m128i, keys: arch::__m128i) -> arch::__m128i {
    arch::_mm_xor_si128(
        arch::_mm_clmulepi64_si128(a, keys, 0x00),
        arch::_mm_clmulepi64_si128(a, keys, 0x11),
    )
}

/// `a` folded forward by `keys`, onto `b`.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2")]
fn fold_onto(a: arch::__m128i, b: arch::__m128i, keys: arch::__m128i) -> arch::__m128i {
    let t1 = arch::_mm_clmulepi64_si128(a, keys, 0x00);
    let t2 = arch::_mm_clmulepi64_si128(a, keys, 0x11);
    arch::_mm_xor_si128(arch::_mm_xor_si128(b, t1), t2)
}

/// `a` folded forward by `keys` onto `b`, as `fold_onto` does, with the low halves' product
/// added last: `start` puts a CRC there, so a CRC that waits on the one before waits for one
/// addition fewer.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2")]
fn crc_onto(a: arch::__m128i, b: arch::__m128i, keys: arch::__m128i) -> arch::__m128i {
    let b = arch::_mm_xor_si128(b, arch::_mm_clmulepi64_si128(a, keys, 0x11));
    arch::_mm_xor_si128(b, arch::_mm_clmulepi64_si128(a, keys, 0x00))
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
    #[target_feature(enable = "pclmulqdq", enable = "sse2")]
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
    #[target_feature(enable = "pclmulqdq", enable = "sse2")]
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

/// Starts a fold from the CRC `crc` of the input so far: returns `first`, the 16 bytes that
/// follow, as an accumulator that holds that input too. As `calculate` starts: the inverse of the
/// CRC goes onto the first four bytes.
#[inline]
#[target_feature(enable = "sse2")]
pub(super) fn start(crc: u32, first: &[u8; 16]) -> arch::__m128i {
    arch::_mm_xor_si128(load(first), arch::_mm_cvtsi32_si128(!crc as i32))
}

/// The `N` bytes of `data` from `at`, or zeros where `data` ends before them. Choosing where to
/// load from takes no branch.
#[inline]
fn chunk<const N: usize>(data: &[u8], at: usize) -> [u8; N] {
    static ZEROS: [u8; 8] = [0; 8];
    let bytes = data.get(at..at + N).unwrap_or(&ZEROS[..N]);
    bytes.try_into().unwrap()
}

/// `fold_into` for fewer than 16 bytes of `data`, which no vector load can take. The work is the
/// same for each length, as it is in `fold_tail`.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2", enable = "ssse3")]
fn fold_tiny(x: Passed, data: &[u8]) -> Passed {
    let n = data.len();
    debug_assert!(n < 16);
    if n == 0 {
        return x;
    }
    // A load for each count that `n` has in binary.
    let low = u64::from_le_bytes(chunk(data, 0));
    let high = u64::from(u32::from_le_bytes(chunk(data, n & 8)))
        | u64::from(u16::from_le_bytes(chunk(data, n & 12))) << 32
        | u64::from(u8::from_le_bytes(chunk(data, n & 14))) << 48;
    let bytes = arch::_mm_shuffle_epi8(
        arch::_mm_set_epi64x(high as i64, low as i64),
        load(&GATHER[n]),
    );
    pass(fold_in(x, bytes, keys(KEYS[keys_at(n)])))
}

/// `fold128` for keys known at compile time. Each key is the high half of its vector, which the
/// CPU multiplies by straight from memory: the compiler builds a low half in a general register
/// first.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2")]
fn fold_fixed(a: arch::__m128i, k: u128) -> arch::__m128i {
    arch::_mm_xor_si128(
        arch::_mm_clmulepi64_si128(a, keys(k.rotate_left(64)), 0x10),
        arch::_mm_clmulepi64_si128(a, keys(k), 0x11),
    )
}

/// The CRC of what the 96 bits of `y` hold: a Barrett reduction, as `reduce_128_to_crc` ends.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2", enable = "sse4.1")]
fn barrett(y: arch::__m128i) -> u32 {
    // High halves, as in `fold_fixed`.
    let mu = arch::_mm_set_epi64x(BARRETT_MU, BARRETT_G);
    let g = arch::_mm_set_epi64x(BARRETT_G, BARRETT_MU);
    let t = arch::_mm_clmulepi64_si128(y, mu, 0x10);
    let t = arch::_mm_clmulepi64_si128(t, g, 0x10);
    !(arch::_mm_extract_epi32(arch::_mm_xor_si128(y, t), 2) as u32)
}

/// x^(128 q - 97) modulo p(x), reflected, for each `q` below 256: the keys of `late`.
static LATE: [u32; NEAR_MAX / 16] = {
    let mut t = [0; NEAR_MAX / 16];
    // x^31, then times x^128 for each next `q`.
    let mut k: u32 = 1;
    let mut q = 1;
    while q < NEAR_MAX / 16 {
        t[q] = k;
        let mut i = 0;
        while i < 128 {
            k = (k >> 1) ^ (0xEDB8_8320 & (k & 1).wrapping_neg());
            i += 1;
        }
        q += 1;
    }
    t
};

/// What the CRC state `crc` adds to the accumulator of the `n` bytes after it, `n` a multiple of 16
/// below `NEAR_MAX`: `crc` x^(8 n) modulo p(x). So a call that waits for the CRC of the one before
/// doesn't wait for every fold of its own input.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2")]
fn late(crc: u32, n: usize) -> arch::__m128i {
    let k = arch::_mm_cvtsi32_si128(LATE[n / 16 % LATE.len()] as i32);
    let c = arch::_mm_cvtsi32_si128(crc as i32);
    arch::_mm_clmulepi64_si128(c, k, 0x00)
}

/// Reduces the accumulator `x` to the CRC of the input it holds, as `reduce_128_to_crc` does
/// with no input left.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2", enable = "sse4.1")]
fn finish(x: arch::__m128i) -> u32 {
    barrett(to_96(x))
}

/// `finish` for a `Hasher`, whose code has no target features to inline it with.
#[inline(never)]
#[target_feature(enable = "pclmulqdq", enable = "sse2", enable = "sse4.1")]
pub(super) fn reduce(x: Passed) -> u32 {
    finish(whole(x))
}

/// The 96 bits that `barrett` takes, from the accumulator `x` that ends the input.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2")]
fn to_96(x: arch::__m128i) -> arch::__m128i {
    let k = arch::_mm_set_epi64x(K4, K3);
    arch::_mm_xor_si128(
        arch::_mm_clmulepi64_si128(x, k, 0x10),
        arch::_mm_srli_si128(x, 8),
    )
}

/// A new CRC's bytes, 4 to 15, as the end of a vector of zeros, which leave the state of a new
/// CRC as it is, with that state on the first four. `halves` holds their first half and their
/// last half: two loads that fit every count from one half to two. `n` is their count.
#[inline]
#[target_feature(enable = "sse2", enable = "ssse3")]
fn place(halves: arch::__m128i, n: usize) -> arch::__m128i {
    let [gather, new] = &PLACE[n % 16];
    arch::_mm_xor_si128(arch::_mm_shuffle_epi8(halves, load(gather)), load(new))
}

/// The first and the last `N` bytes of `data`, if it has `N`: what the `once` functions take,
/// so that they have no branch to check a length that their caller has checked.
#[inline]
pub(super) fn ends<const N: usize>(data: &[u8]) -> Option<(&[u8; N], &[u8; N])> {
    #[allow(clippy::incompatible_msrv)] // gated to rustc >= 1.87 by build.rs
    Some((data.first_chunk()?, data.last_chunk()?))
}

// The `once` functions give the CRC of some bytes after the CRC `crc` of the input before them,
// for input that no accumulator takes; `once_8` and `once_16` give it for a new CRC. Each takes a
// range of lengths, twice the range before, with the same work for all of them, so the CPU has
// few branches to guess wrong when lengths vary, and `State::update` jumps straight to the one
// for a length. `once_8` and `once_16` take the bytes and load their first and last part
// themselves: their short work would wait for addresses that a caller works out. They check the
// length first, which leaves the check in the first 16 bytes of the function, where its jump
// can't cross a 32-byte line, as one on Skylake and its successors must not, and a length
// outside their range goes to the tables with a jump, which needs no stack frame on Windows, as
// a call would. The others take the parts (from `ends`), which overlap, and `end`, the index of
// the last byte, whose low bits index the tables with no subtraction. A length outside their
// range gives a wrong CRC.

/// The CRC of new input of a length that `once_8` or `once_16` doesn't take, by the tables. Its
/// parameter is theirs, so they jump here with no moves before their length check.
#[cold]
#[inline(never)]
fn by_tables(data: &[u8]) -> u32 {
    super::update_short(0, data)
}

/// `once` for 4 to 8 bytes, which fill half a vector: that takes the Barrett reduction alone.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
pub(super) fn once_8(data: &[u8]) -> u32 {
    let n = data.len();
    if !(4..=8).contains(&n) {
        return by_tables(data);
    }
    let halves = arch::_mm_unpacklo_epi32(
        arch::_mm_cvtsi32_si128(i32::from_le_bytes(data[..4].try_into().unwrap())),
        arch::_mm_cvtsi32_si128(i32::from_le_bytes(data[n - 4..].try_into().unwrap())),
    );
    barrett(place(halves, n))
}

/// Rows for `once_16`: where each byte of the input goes, and the CRC of as many zeros.
static ALIGN: Lines<[[[u8; 16]; 2]; 17]> = Lines({
    let (mut t, mut n) = ([[[0x80; 16], [0; 16]]; 17], 4);
    while n <= 16 {
        let mut i = 0;
        while i < n {
            // Bytes 0 to 3 are from `n - 8` or 0, bytes 4 to 7 from `n - 4`, and the rest from 0.
            let from = if n >= 8 && i < 8 {
                8 + i
            } else if i + 4 >= n {
                8 + i - n
            } else {
                i + 8 - if n > 8 { n } else { 8 }
            };
            // The input ends the first half, and what comes before that ends the second.
            t[n][0][(24 - n + i) % 16] = from as u8;
            i += 1;
        }
        let (mut c, mut i) = (!0u32, 0);
        while i < 8 * n {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
            i += 1;
        }
        let c = (!c).to_le_bytes();
        t[n][1][0] = c[0];
        t[n][1][1] = c[1];
        t[n][1][2] = c[2];
        t[n][1][3] = c[3];
        n += 1;
    }
    t
});

/// Four bytes whose CRC, without the inversions, is all ones.
const ONES: u32 = {
    let (mut c, mut i) = (!0u32, 0);
    while i < 32 {
        c = if c >> 31 == 1 {
            (c ^ 0xEDB8_8320) << 1 | 1
        } else {
            c << 1
        };
        i += 1;
    }
    c
};

/// `once` for 8 bytes.
#[target_feature(enable = "pclmulqdq", enable = "sse2", enable = "sse4.1")]
pub(super) fn once_word(data: &[u8; 8]) -> u32 {
    // Both inversions go onto the input. The upper half has no effect.
    let both = (ONES as i64) << 32 | 0xFFFF_FFFF;
    let x = arch::_mm_set_epi64x(0, i64::from_le_bytes(*data));
    let x = arch::_mm_xor_si128(x, arch::_mm_set_epi64x(both, both));
    let mu = arch::_mm_set_epi64x(BARRETT_MU, BARRETT_G);
    let g = arch::_mm_set_epi64x(BARRETT_G, BARRETT_MU);
    let t = arch::_mm_clmulepi64_si128(arch::_mm_clmulepi64_si128(x, mu, 0x10), g, 0x10);
    arch::_mm_extract_epi32(t, 2) as u32
}

/// `once` for 4 to 16 bytes.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
pub(super) fn once_16(data: &[u8]) -> u32 {
    let n = data.len();
    if !(4..=16).contains(&n) {
        return by_tables(data);
    }
    let [gather, zeros] = &ALIGN[n];
    let low = i32::from_le_bytes(data[n - n.min(8)..][..4].try_into().unwrap());
    let high = i32::from_le_bytes(data[n - 4..].try_into().unwrap());
    let first = data.get(..8).unwrap_or(&ALIGN[0][0][..8]);
    let last = arch::_mm_insert_epi32(arch::_mm_cvtsi32_si128(low), high, 1);
    let first = arch::_mm_set_epi64x(0, i64::from_le_bytes(first.try_into().unwrap()));
    let x = arch::_mm_shuffle_epi8(arch::_mm_unpacklo_epi64(last, first), load(gather));
    // As `finish`, with the halves of `x` the other way round.
    let p = arch::_mm_clmulepi64_si128(x, arch::_mm_set_epi64x(K4, K3), 0x11);
    let mu = arch::_mm_set_epi64x(BARRETT_MU, BARRETT_G);
    let g = arch::_mm_set_epi64x(BARRETT_G, BARRETT_MU);
    let t = arch::_mm_clmulepi64_si128(arch::_mm_xor_si128(x, p), mu, 0x10);
    let t = arch::_mm_clmulepi64_si128(t, g, 0x10);
    arch::_mm_extract_epi32(arch::_mm_xor_si128(t, p), 2) as u32
        ^ u32::from_le_bytes(zeros[..4].try_into().unwrap())
}

/// `once` for one whole vector.
#[target_feature(enable = "pclmulqdq", enable = "sse2", enable = "sse4.1")]
pub(super) fn once_vector(crc: u32, data: &[u8; 16]) -> u32 {
    finish(start(crc, data))
}

/// `once` for 17 to 32 bytes: the first vector folds to the last one's place with the keys for
/// its distance, and the last one keeps only the bytes after the first.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
pub(super) fn once_32(crc: u32, first: &[u8; 16], end: usize, last: &[u8; 16]) -> u32 {
    // Where the last byte is after the first vector.
    let i = end % 16;
    let x = start(crc, first);
    let last = arch::_mm_and_si128(load(last), load(&KEEP[i + 81..]));
    finish(crc_onto(x, last, keys(FOLD[i])))
}

/// `once` for 33 to 64 bytes: as `once_32`, with the last two vectors keeping only the bytes
/// after the first two.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
pub(super) fn once_64(crc: u32, first: &[u8; 32], end: usize, last: &[u8; 32]) -> u32 {
    // Where the last byte is after the first two vectors.
    let i = end % 32;
    let x = start(crc, first[..16].try_into().unwrap());
    let third = arch::_mm_and_si128(load(last), load(&KEEP[65 + i..]));
    let last = arch::_mm_and_si128(load(&last[16..]), load(&KEEP[81 + i..]));
    let rest = arch::_mm_xor_si128(
        arch::_mm_xor_si128(last, fold_fixed(third, FOLD[15])),
        fold128(load(&first[16..]), keys(FOLD[i])),
    );
    finish(crc_onto(x, rest, keys(FOLD[i + 16])))
}

/// `once` for three whole vectors: with no masked vector to make room for, they take two
/// multiplies fewer than `once_64` does, and no 256-bit vector.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
pub(super) fn once_48(crc: u32, data: &[u8; 48]) -> u32 {
    let x = start(crc, data[..16].try_into().unwrap());
    let pair = arch::_mm_xor_si128(
        fold_fixed(x, FOLD[31]),
        fold_fixed(load(&data[16..32]), FOLD[15]),
    );
    finish(arch::_mm_xor_si128(load(&data[32..]), pair))
}

/// `once` for 65 to 80 bytes, for a CPU that multiplies 128 bits at a time.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
pub(super) fn once_80(crc: u32, first: &[u8; 64], end: usize, last: &[u8; 64]) -> u32 {
    once_over_64::<1>(crc, first, end, last)
}

/// `once` for 65 to 96 bytes, for a CPU that multiplies 128 bits at a time.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
pub(super) fn once_96(crc: u32, first: &[u8; 64], end: usize, last: &[u8; 64]) -> u32 {
    once_over_64::<2>(crc, first, end, last)
}

/// `once` for 65 to 128 bytes, for a CPU that multiplies 128 bits at a time.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
pub(super) fn once_128(crc: u32, first: &[u8; 64], end: usize, last: &[u8; 64]) -> u32 {
    once_over_64::<4>(crc, first, end, last)
}

/// The `once` functions for 65 to `64 + 16 * K` bytes, where `K` is 1, 2 or 4: the first `K`
/// vectors fold onto the last four, which keep only the bytes after them, and each of those
/// folds straight into `barrett`'s 96 bits, as in `finish_256`. Fewer vectors from the start take
/// fewer multiplies. Each `K` has one caller, which this inlines into, so that crates that call
/// the `once` functions compile none of it.
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
fn once_over_64<const K: usize>(crc: u32, first: &[u8; 64], end: usize, last: &[u8; 64]) -> u32 {
    // Where the last byte is after the first `K` vectors.
    let i = end % (16 * K);
    let k = keys(FOLD[i]);
    let late = |j: usize| {
        arch::_mm_and_si128(
            load(&last[16 * j..]),
            load(&KEEP[i + 97 - 16 * K + 16 * j..]),
        )
    };
    let mut y = [
        crc_onto(start(crc, first[..16].try_into().unwrap()), late(0), k),
        late(1),
        late(2),
        late(3),
    ];
    let mut j = 1;
    while j < K {
        y[j] = arch::_mm_xor_si128(y[j], fold128(load(&first[16 * j..]), k));
        j += 1;
    }
    barrett(arch::_mm_xor_si128(
        arch::_mm_xor_si128(fold_fixed(y[0], ENDS[0]), fold_fixed(y[1], ENDS[1])),
        arch::_mm_xor_si128(fold_fixed(y[2], ENDS[2]), to_96(y[3])),
    ))
}

/// `crc_onto` for two vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx", enable = "avx2", enable = "vpclmulqdq")]
fn crc_onto256(a: arch::__m256i, b: arch::__m256i, keys: arch::__m256i) -> arch::__m256i {
    let b = arch::_mm256_xor_si256(b, arch::_mm256_clmulepi64_epi128(a, keys, 0x11));
    arch::_mm256_xor_si256(b, arch::_mm256_clmulepi64_epi128(a, keys, 0x00))
}

/// `start` for 32 bytes.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx", enable = "avx2")]
fn start256(crc: u32, data: &[u8]) -> arch::__m256i {
    arch::_mm256_xor_si256(
        load256(data),
        arch::_mm256_set_epi64x(0, 0, 0, i64::from(!crc)),
    )
}

/// The keys for `i + 1` bytes in both halves of a 256-bit vector.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx", enable = "avx2")]
fn forward256(i: usize) -> arch::__m256i {
    arch::_mm256_broadcastsi128_si256(keys(FOLD[i]))
}

/// The keys that fold each half of the vectors `finish_256` takes straight into the 96 bits that
/// `barrett` takes, which end 8 bytes past the input: a vector ending `e` bytes before the end of
/// the input moves `e + 8` bytes. The last vector's high half is already in place, as in
/// `finish`, so it multiplies by 1.
const ENDS: [u128; 4] = [
    pair(fold_keys(8 * (48 + 8))),
    pair(fold_keys(8 * (32 + 8))),
    pair(fold_keys(8 * (16 + 8))),
    pair([fold_keys(8 * 8)[0], 1]),
];

/// The CRC of the input that the accumulators `y` hold, two vectors each, where `y[1]` ends the
/// input: each vector folds straight into `barrett`'s 96 bits, as `finish` does with one.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
fn finish_256<const N: usize>(y: [arch::__m256i; N]) -> u32 {
    let mut sum = arch::_mm256_setzero_si256();
    let mut i = 0;
    while i < N {
        let k = &ENDS[4 - 2 * (N - i)..];
        sum = arch::_mm256_xor_si256(sum, fold256(y[i], keys256(k[0], k[1])));
        i += 1;
    }
    barrett(arch::_mm_xor_si128(
        arch::_mm256_castsi256_si128(sum),
        arch::_mm256_extracti128_si256(sum, 1),
    ))
}

/// `once` for 33 to 64 bytes, for a CPU that multiplies 256 bits at a time: the first two
/// vectors fold onto the last two, which keep only the bytes after them, with one key for both,
/// as both move the same distance.
#[cfg(stable_vpclmulqdq)]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
pub(super) fn once_64_avx2(crc: u32, first: &[u8; 32], end: usize, last: &[u8; 32]) -> u32 {
    // Where the last byte is after the first two vectors.
    let i = end % 32;
    let last = arch::_mm256_and_si256(load256(last), load256(&KEEP[65 + i..]));
    finish_256([crc_onto256(start256(crc, first), last, forward256(i))])
}

/// `once` for 65 to 128 bytes, for a CPU that multiplies 256 bits at a time: as `once_64_avx2`,
/// with four vectors from the start and four from the end.
#[cfg(stable_vpclmulqdq)]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
pub(super) fn once_128_avx2(crc: u32, first: &[u8; 64], end: usize, last: &[u8; 64]) -> u32 {
    // Where the last byte is after the first four vectors.
    let i = end % 64;
    let late = arch::_mm256_and_si256(load256(last), load256(&KEEP[33 + i..]));
    let last = arch::_mm256_and_si256(load256(&last[32..]), load256(&KEEP[65 + i..]));
    let k = forward256(i);
    finish_256([
        crc_onto256(start256(crc, first), late, k),
        arch::_mm256_xor_si256(fold256(load256(&first[32..]), k), last),
    ])
}

/// The CRC after `crc` of `data`, 129 to 256 bytes, with one branch that the CPU can guess wrong
/// when lengths vary. Each vector folds straight into `barrett`'s 96 bits, as in `finish_256`, so
/// no fold waits for another, and the first one, which has the CRC state, goes last. The last 1 to
/// 32 bytes take two vectors, without the bytes before them.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx"
)]
#[inline(never)]
pub(super) fn crc_near(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(129..=256).contains(&len) {
        return by_bytes(crc, data);
    }
    let (end, keep) = (&data[len - 32..], &KEEP[65 + (len - 1) % 32..]);
    let mut sum = to_96(arch::_mm_and_si128(load(&end[16..]), load(&keep[16..])));
    let x = arch::_mm_and_si128(load(end), load(keep));
    sum = fold_onto(x, sum, keys(ENDS[2]));
    // The vectors before those bytes, from slices of a fixed length: at `opt-level = 1`, the
    // compiler checks the range of each load from any other.
    let (first, rest) = data[..len - 1].split_at(128);
    let at = keys_at(len - 8);
    let k = &KEYS[at..at + 14];
    each!(i in [1 2 3 4 5 6 7] { sum = fold_onto(load(&first[16 * i..]), sum, keys(k[i])) });
    'done: {
        each!(i in [0 2 4] {
            if rest.len() < 16 * i + 32 {
                break 'done;
            }
            let pair = &rest[16 * i..16 * i + 32];
            sum = fold_onto(load(pair), sum, keys(k[8 + i]));
            sum = fold_onto(load(&pair[16..]), sum, keys(k[9 + i]));
        });
    }
    let x = arch::_mm_xor_si128(load(first), arch::_mm_cvtsi32_si128(!crc as i32));
    barrett(fold_onto(x, sum, keys(k[0])))
}

/// `crc_near` for a CPU that multiplies 256 bits at a time, with as few vectors as hold the input.
#[cfg(stable_vpclmulqdq)]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
#[inline(never)]
pub(super) fn crc_near_avx2(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(129..=256).contains(&len) {
        return by_bytes(crc, data);
    }
    let last = arch::_mm256_and_si256(
        load256(&data[len - 32..]),
        load256(&KEEP[65 + (len - 1) % 32..]),
    );
    let mut sum = fold256(last, keys256(ENDS[2], ENDS[3]));
    // Slices of a fixed length, as in `crc_near`.
    let (first, rest) = data[..len - 1].split_at(128);
    let at = keys_at(len - 8);
    let k = &KEYS[at..at + 14];
    each!(i in [2 4 6] {
        sum = fold_onto256(load256(&first[16 * i..]), sum, keys256(k[i], k[i + 1]));
    });
    'done: {
        each!(i in [0 2 4] {
            if rest.len() < 16 * i + 32 {
                break 'done;
            }
            let pair = &rest[16 * i..16 * i + 32];
            sum = fold_onto256(load256(pair), sum, keys256(k[8 + i], k[9 + i]));
        });
    }
    sum = crc_onto256(start256(crc, first), sum, keys256(k[0], k[1]));
    barrett(arch::_mm_xor_si128(
        arch::_mm256_castsi256_si128(sum),
        arch::_mm256_extracti128_si256(sum, 1),
    ))
}

/// The CRC after `crc` of `data`, whole rounds of 64 bytes to below `NEAR_MAX` bytes. Without a
/// last vector to cut to length, it takes the fewest instructions. The state of a new CRC is a
/// constant and goes in first. Any other goes in last, as in `crc_streams`.
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx"
)]
#[inline(never)]
pub(super) fn crc_whole(crc: u32, data: &[u8]) -> u32 {
    debug_assert_eq!(data.len() % 64, 0);
    let Some((first, rest)) = data.split_first_chunk::<64>() else {
        return by_bytes(crc, data);
    };
    let k = arch::_mm_set_epi64x(K2, K1);
    let mut v = [k; 4];
    each!(i in 0..4 { v[i] = load(&first[16 * i..]) });
    if crc == 0 {
        v[0] = arch::_mm_xor_si128(v[0], arch::_mm_set_epi32(0, 0, 0, !0));
    }
    // Skylake to Comet Lake run a branch slowly if it crosses or ends at a 32-byte boundary.
    // Counting the rounds, and adding `high` after the second test of `crc`, keeps the branches
    // here off one.
    let rounds = rest.len() / 64;
    for (_, round) in (0..rounds).zip(rest.chunks_exact(64)) {
        each!(i in 0..4 { v[i] = fold_onto(v[i], load(&round[16 * i..]), k) });
    }
    let k = arch::_mm_set_epi64x(K4, K3);
    let mut sum = arch::_mm_clmulepi64_si128(v[3], k, 0x10);
    let high = arch::_mm_srli_si128(v[3], 8);
    if crc != 0 {
        v[0] = arch::_mm_xor_si128(v[0], late(!crc, data.len() - 48));
    }
    sum = arch::_mm_xor_si128(sum, high);
    each!(i in [2 1 0] { sum = arch::_mm_xor_si128(sum, fold_fixed(v[i], ENDS[i])) });
    barrett(sum)
}

/// Generates `crc_streams`, the CRC after `crc` of `data`, from more than four vectors of `$bytes`
/// bytes to below `NEAR_MAX` bytes.
///
/// Four streams take whole rounds of four vectors. Then `$end` folds each stream, and each vector
/// after them, straight to the end, and adds the last 1 to `$bytes` bytes. The CRC state goes in
/// last (see `late`), so that a call that waits for the CRC of the one before doesn't wait for
/// every fold.
macro_rules! crc_streams {
    ($(#[$attr:meta])* $name:ident, $bytes:literal, $load:ident, $onto:ident, $k:expr, $end:ident) => {
        $(#[$attr])*
        #[inline(never)]
        pub(super) fn $name(crc: u32, data: &[u8]) -> u32 {
            let len = data.len();
            if len <= 4 * $bytes {
                return by_bytes(crc, data);
            }
            // The last bytes, one vector or less.
            let n = (len - 1) % $bytes + 1;
            let Some((round, rest)) = data[..len - n].split_first_chunk::<{ 4 * $bytes }>()
            else {
                return by_bytes(crc, data);
            };
            let k = $k;
            let mut v = [k; 4];
            each!(i in 0..4 { v[i] = $load(&round[$bytes * i..]) });
            // Counted, as in `crc_whole`.
            let rounds = rest.len() / (4 * $bytes);
            for (_, round) in (0..rounds).zip(rest.chunks_exact(4 * $bytes)) {
                each!(i in 0..4 { v[i] = $onto(v[i], $load(&round[$bytes * i..]), k) });
            }
            $end(crc, v, &rest[4 * $bytes * rounds..], data, n)
        }
    };
}

crc_streams!(
    #[target_feature(
        enable = "pclmulqdq",
        enable = "sse2",
        enable = "sse4.1",
        enable = "ssse3",
        enable = "avx"
    )]
    crc_streams,
    16,
    load,
    fold_onto,
    arch::_mm_set_epi64x(K2, K1),
    end_streams
);
#[cfg(stable_vpclmulqdq)]
crc_streams!(
    #[target_feature(
        enable = "pclmulqdq",
        enable = "sse2",
        enable = "sse4.1",
        enable = "ssse3",
        enable = "avx",
        enable = "avx2",
        enable = "vpclmulqdq"
    )]
    crc_streams_avx2,
    32,
    load256,
    fold_onto256,
    arch::_mm256_set_epi64x(K_1024_HIGH, K_1024_LOW, K_1024_HIGH, K_1024_LOW),
    end_streams_avx2
);

/// The CRC after `crc` of `data`, which ends with the streams `v`, then with `rest`, up to three
/// vectors, then with `n` bytes, 1 to 16. Each vector folds straight into `barrett`'s 96 bits, as
/// in `finish_256`.
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx"
)]
fn end_streams(crc: u32, v: [arch::__m128i; 4], rest: &[u8], data: &[u8], n: usize) -> u32 {
    let more = rest.len() & 48;
    let at = keys_at(8 + n + more + 48);
    let last = arch::_mm_and_si128(load(&data[data.len() - 16..]), load(&KEEP[80 + n..]));
    let mut sum = to_96(last);
    each!(i in [1 2 3] { sum = fold_onto(v[i], sum, keys(KEYS[at + i])) });
    let mut rest = rest[..more].chunks_exact(16);
    'done: {
        each!(i in [4 5 6] {
            let Some(x) = rest.next() else {
                break 'done;
            };
            sum = fold_onto(load(x), sum, keys(KEYS[at + i]));
        });
    }
    let x = arch::_mm_xor_si128(v[0], late(!crc, data.len() - n - more - 48));
    barrett(fold_onto(x, sum, keys(KEYS[at])))
}

/// `end_streams` for vectors of 256 bits, and `n` from 1 to 32.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
fn end_streams_avx2(crc: u32, v: [arch::__m256i; 4], rest: &[u8], data: &[u8], n: usize) -> u32 {
    let more = rest.len() & 96;
    let at = keys_at(8 + n + more + 112);
    let both = |i: usize| keys256(KEYS[at + i], KEYS[at + i + 1]);
    let last = arch::_mm256_and_si256(load256(&data[data.len() - 32..]), load256(&KEEP[64 + n..]));
    let mut sum = fold256(last, keys256(ENDS[2], ENDS[3]));
    each!(i in [1 2 3] { sum = fold_onto256(v[i], sum, both(2 * i)) });
    let mut rest = rest[..more].chunks_exact(32);
    'done: {
        each!(i in [4 5 6] {
            let Some(x) = rest.next() else {
                break 'done;
            };
            sum = fold_onto256(load256(x), sum, both(2 * i));
        });
    }
    // Onto the low half, which takes no move between the halves.
    let c = late(!crc, data.len() - n - more - 112);
    let x = arch::_mm256_xor_si256(v[0], arch::_mm256_zextsi128_si256(c));
    let sum = fold_onto256(x, sum, both(0));
    barrett(arch::_mm_xor_si128(
        arch::_mm256_castsi256_si128(sum),
        arch::_mm256_extracti128_si256(sum, 1),
    ))
}

/// The CRC after `crc` of `data`, from 257 bytes to below `MID_MAX`. The last eight vectors before
/// the last 1 to 32 bytes make four streams, and each vector before them folds straight onto its
/// stream, with the keys for its own distance: one branch that the CPU can guess wrong when lengths
/// vary.
#[cfg(stable_vpclmulqdq)]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
#[inline(never)]
pub(super) fn crc_mid_avx2(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(257..MID_MAX).contains(&len) {
        return by_bytes(crc, data);
    }
    let n = (len - 1) % 32 + 1;
    let Some((before, last)) = data[..len - n].split_last_chunk::<256>() else {
        return by_bytes(crc, data);
    };
    let ahead = |i: usize| keys256(AHEAD[i], AHEAD[i]);
    let k = ahead(0);
    let mut v = [k; 4];
    each!(i in 0..4 {
        v[i] = fold_onto256(load256(&last[32 * i..]), load256(&last[128 + 32 * i..]), k);
    });
    // An exit after each vector. Written out: a loop would have one exit, which the CPU then
    // guesses wrong.
    macro_rules! fold_each {
        ($done:lifetime $($i:literal $k:literal)*) => {
            $done: {
                $(
                    let Some((before, x)) = before.split_last_chunk::<32>() else {
                        break $done;
                    };
                    v[$i] = fold_onto256(load256(x), v[$i], ahead($k));
                )*
                let _ = before;
            }
        };
    }
    fold_each!('done 3 1 2 1 1 1 0 1 3 2 2 2 1 2 0 2 3 3 2 3 1 3 0 3 3 4 2 4 1 4 0 4 3 5 2 5 1 5 0 5 3 6 2 6 1 6);
    end_streams_avx2(crc, v, &[], data, n)
}

/// The keys that fold a vector 128 bytes forward, then 256 and so on.
#[cfg(stable_vpclmulqdq)]
static AHEAD: Lines<[u128; 8]> = Lines({
    let mut keys = [0; 8];
    let mut i = 0;
    while i < 8 {
        keys[i] = pair(fold_keys(1024 * (i as u64 + 1)));
        i += 1;
    }
    keys
});

/// The most bytes, plus one, that `crc_mid_avx2` takes.
#[cfg(stable_vpclmulqdq)]
pub(super) const MID_MAX: usize = 1025;

/// Never called: rather than a panic, which would make every call save registers.
#[cold]
#[inline(never)]
fn by_bytes(crc: u32, data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(crc, data)
}

/// Where `KEYS` holds the keys that fold a vector to the end of `n` more bytes, up to `SHORT`
/// vectors and 15 bytes. The entries after it are for a vector 16 bytes further on, then 32 and
/// so on, and zero for one at the end or past it.
#[inline]
fn keys_at(n: usize) -> usize {
    debug_assert!(n < 16 * (SHORT + 1));
    ROW * (n % 16) + SHORT - n / 16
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
    let keep = load(&KEEP[(n - 1) % 16 + 81..]);
    [
        vector(0),
        vector(1),
        vector(2),
        arch::_mm_and_si128(load(&data[last..]), keep),
    ]
}

/// Folds the last `n` bytes of `data`, as `tail_vectors` takes them, into the accumulator `x`,
/// with the keys `k` for it and for each of the first three vectors. `sum` is what the bytes
/// before them fold to.
///
/// The work is the same for each count of bytes, so the CPU has no branch to guess wrong when
/// lengths vary. Each vector folds straight to the end of `data` with the keys for its distance in
/// bytes, so no fold waits for another: the next call waits for one multiply and the XORs.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2")]
fn fold_tail(x: Passed, sum: arch::__m128i, data: &[u8], n: usize, k: [u128; 4]) -> Passed {
    let v = tail_vectors(data, n);
    let sum = arch::_mm_xor_si128(
        arch::_mm_xor_si128(sum, v[3]),
        arch::_mm_xor_si128(
            fold128(v[0], keys(k[1])),
            arch::_mm_xor_si128(fold128(v[1], keys(k[2])), fold128(v[2], keys(k[3]))),
        ),
    );
    pass(fold_in(x, sum, keys(k[0])))
}

/// `fold_tail` that multiplies two of the vectors at a time, on a CPU that multiplies wide
/// vectors and mostly waits for the multiplier. The accumulator stays on its own: packed with a
/// vector, its product would wait to be taken out of the pair, and the next call waits for it.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
fn fold_tail_avx2(x: Passed, sum: arch::__m128i, data: &[u8], n: usize, k: [u128; 4]) -> Passed {
    let v = tail_vectors(data, n);
    let far = fold256(arch::_mm256_set_m128i(v[2], v[1]), keys256(k[2], k[3]));
    let rest = arch::_mm_xor_si128(
        arch::_mm_xor_si128(sum, v[3]),
        arch::_mm_xor_si128(
            arch::_mm_xor_si128(
                arch::_mm256_castsi256_si128(far),
                arch::_mm256_extracti128_si256(far, 1),
            ),
            fold128(v[0], keys(k[1])),
        ),
    );
    pass(fold_in(x, rest, keys(k[0])))
}

/// Generates `fold_into` for one kernel. `$tail` is its `fold_tail` and `$many` its `fold_many`.
/// `$long` folds whole vectors, more than `SHORT`, and leaves at most `SHORT`.
macro_rules! fold_into {
    (
        $(#[$attr:meta])*
        $name:ident, $short:ident, $tail:ident, $many:ident, $far:ident, $long:ident
    ) => {
        /// Returns the accumulator `x` with `data` added: the input it holds, without reducing it
        /// to a CRC.
        $(#[$attr])*
        #[inline(never)]
        pub(super) fn $name(x: Passed, data: &[u8]) -> Passed {
            let n = data.len();
            if n <= 16 {
                if n == 16 {
                    // One whole vector, which input often comes in: no key to look up.
                    pass(fold_in(x, load(data), forward(1)))
                } else {
                    fold_tiny(x, data)
                }
            } else if n <= TAIL {
                $short(x, data)
            } else if n < 16 * (SHORT + 1) {
                $many(x, data)
            } else {
                $far(x, data)
            }
        }

        /// The same for 17 to `TAIL` bytes. A function of its own, as the others are, so that
        /// shorter input doesn't pay for the registers it saves on Windows.
        $(#[$attr])*
        #[inline(never)]
        fn $short(x: Passed, data: &[u8]) -> Passed {
            let n = data.len();
            debug_assert!((17..=TAIL).contains(&n));
            let at = keys_at(n);
            let k = [KEYS[at], KEYS[at + 1], KEYS[at + 2], KEYS[at + 3]];
            $tail(x, arch::_mm_setzero_si128(), data, n, k)
        }

        /// The same for more than `SHORT` vectors. A function of its own, as `$many` is, so
        /// that shorter input doesn't pay for the registers it saves.
        $(#[$attr])*
        #[inline(never)]
        fn $far(x: Passed, mut data: &[u8]) -> Passed {
            let x = $long(x, &mut data);
            $name(x, data)
        }
    };
}

fold_into!(
    #[target_feature(
        enable = "pclmulqdq",
        enable = "sse2",
        enable = "sse4.1",
        enable = "ssse3"
    )]
    fold_into,
    fold_short,
    fold_tail,
    fold_many,
    fold_far,
    fold_long
);
#[cfg(stable_vpclmulqdq)]
fold_into!(
    #[target_feature(
        enable = "pclmulqdq",
        enable = "sse2",
        enable = "sse4.1",
        enable = "ssse3",
        enable = "avx",
        enable = "avx2",
        enable = "vpclmulqdq"
    )]
    fold_into_avx2,
    fold_short_avx2,
    fold_tail_avx2,
    fold_many_avx2,
    fold_far_avx2,
    fold_long_avx2
);

/// `fold_into_avx2` for `MIN_AVX512_BYTES` or more, with four 512-bit vectors.
#[cfg(stable_vpclmulqdq)]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq",
    enable = "avx512f"
)]
pub(super) fn fold_into_avx512(x: Passed, mut data: &[u8]) -> Passed {
    debug_assert!(data.len() >= MIN_AVX512_BYTES);
    let x = fold_long_avx512(x, &mut data);
    fold_into_avx2(x, data)
}

/// Generates `fold_many`, which is `fold_into` for more than `TAIL` bytes, up to `SHORT` vectors
/// and 15 bytes: whole blocks of `TAIL` bytes with `$blocks`, then the last 1 to `TAIL` with
/// `$tail`. A function of its own, so that shorter input doesn't pay for the registers it saves.
macro_rules! fold_many {
    ($(#[$attr:meta])* $name:ident, $blocks:ident, $tail:ident) => {
        $(#[$attr])*
        #[inline(never)]
        fn $name(x: Passed, data: &[u8]) -> Passed {
            let n = data.len();
            debug_assert!(n > TAIL && n < 16 * (SHORT + 1));
            // The tail takes a byte or more, so the blocks are the whole ones before the last
            // byte. `KEYS` has the keys for the accumulator, then for each vector of the
            // blocks, then for those of the tail.
            let (at, vectors) = (keys_at(n), 4 * ((n - 1) / TAIL));
            let sum = $blocks(&data[..n - 1], &KEYS[at + 1..at + 1 + vectors]);
            let after = at + 1 + vectors;
            let k = [KEYS[at], KEYS[after], KEYS[after + 1], KEYS[after + 2]];
            // The tail's vectors are all in the last `TAIL` bytes. An array of them needs no
            // bounds checks.
            let end = data.last_chunk::<TAIL>().unwrap();
            $tail(x, sum, end, n - 16 * vectors, k)
        }
    };
}

fold_many!(
    #[target_feature(enable = "pclmulqdq", enable = "sse2")]
    fold_many,
    fold_blocks,
    fold_tail
);
#[cfg(stable_vpclmulqdq)]
fold_many!(
    #[target_feature(
        enable = "pclmulqdq",
        enable = "sse2",
        enable = "avx",
        enable = "avx2",
        enable = "vpclmulqdq"
    )]
    fold_many_avx2,
    fold_blocks_avx2,
    fold_tail_avx2
);

/// Returns the sum of the whole blocks of `TAIL` bytes in `data`, up to four, with each vector
/// folded forward by its keys in `k`, which holds four for each block.
///
/// Straight-line code for each block: a loop would end in one more branch for the CPU to guess.
#[inline]
#[target_feature(enable = "pclmulqdq", enable = "sse2")]
#[allow(unused_assignments)] // of the last block
fn fold_blocks(mut data: &[u8], mut k: &[u128]) -> arch::__m128i {
    let mut sum = arch::_mm_setzero_si128();
    'done: {
        each!(_block in 0..4 {
            let (Some((block, rest)), Some((four, more))) =
                (data.split_first_chunk::<TAIL>(), k.split_first_chunk::<4>())
            else {
                break 'done;
            };
            each!(i in 0..4 {
                sum = arch::_mm_xor_si128(sum, fold128(load(&block[16 * i..]), keys(four[i])));
            });
            (data, k) = (rest, more);
        });
    }
    sum
}

/// `fold_blocks` that folds the vectors two at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
#[allow(unused_assignments)] // of the last block
fn fold_blocks_avx2(mut data: &[u8], mut k: &[u128]) -> arch::__m128i {
    let mut pairs = arch::_mm256_setzero_si256();
    'done: {
        each!(_block in 0..4 {
            let (Some((block, rest)), Some((four, more))) =
                (data.split_first_chunk::<TAIL>(), k.split_first_chunk::<4>())
            else {
                break 'done;
            };
            each!(i in 0..2 {
                let pair = fold256(load256(&block[32 * i..]), keys256(four[2 * i], four[2 * i + 1]));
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
#[target_feature(enable = "avx2", enable = "vpclmulqdq")]
fn fold256(a: arch::__m256i, keys: arch::__m256i) -> arch::__m256i {
    arch::_mm256_xor_si256(
        arch::_mm256_clmulepi64_epi128(a, keys, 0x00),
        arch::_mm256_clmulepi64_epi128(a, keys, 0x11),
    )
}

/// Folds whole vectors of `data`, more than `SHORT`, into the accumulator `x` four at a time,
/// and leaves up to three in `data`.
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3"
)]
fn fold_long(x: Passed, data: &mut &[u8]) -> Passed {
    let mut x3 = fold_in(x, get(data), forward(1));
    let mut x2 = get(data);
    let mut x1 = get(data);
    let mut x0 = get(data);
    let k1k2 = arch::_mm_set_epi64x(K2, K1);
    while data.len() >= 64 {
        x3 = fold_onto(x3, get(data), k1k2);
        x2 = fold_onto(x2, get(data), k1k2);
        x1 = fold_onto(x1, get(data), k1k2);
        x0 = fold_onto(x0, get(data), k1k2);
    }
    // Each vector straight to the last one. The accumulator's goes last, as the next call
    // waits for it.
    let rest = arch::_mm_xor_si128(
        arch::_mm_xor_si128(fold128(x2, forward(2)), fold128(x1, forward(1))),
        x0,
    );
    pass(arch::_mm_xor_si128(rest, fold128(x3, forward(3))))
}

/// `fold_long` with four 256-bit vectors. Leaves up to seven vectors in `data`.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq"
)]
fn fold_long_avx2(x: Passed, data: &mut &[u8]) -> Passed {
    let carry = arch::_mm256_zextsi128_si256(fold_in(x, arch::_mm_setzero_si128(), forward(1)));
    let mut v0 = arch::_mm256_xor_si256(get256(data), carry);
    let mut v1 = get256(data);
    let mut v2 = get256(data);
    let mut v3 = get256(data);
    let k = arch::_mm256_set_epi64x(K_1024_HIGH, K_1024_LOW, K_1024_HIGH, K_1024_LOW);
    while data.len() >= 128 {
        v0 = fold_onto256(v0, get256(data), k);
        v1 = fold_onto256(v1, get256(data), k);
        v2 = fold_onto256(v2, get256(data), k);
        v3 = fold_onto256(v3, get256(data), k);
    }
    // Each of the eight lanes straight to the last one, so no fold waits for another. `KEYS`
    // has the keys in a row: 7 vectors forward down to 1, then zeros for the last lane, which
    // goes in as it is. The accumulator's vector goes last, as the next call waits for it.
    let k = &KEYS[SHORT - 7..SHORT + 1];
    let rest = arch::_mm256_xor_si256(
        arch::_mm256_xor_si256(
            fold256(v1, keys256(k[2], k[3])),
            fold256(v2, keys256(k[4], k[5])),
        ),
        fold256(v3, keys256(k[6], k[7])),
    );
    let sum = arch::_mm256_xor_si256(rest, fold256(v0, keys256(k[0], k[1])));
    pass(arch::_mm_xor_si128(
        arch::_mm_xor_si128(
            arch::_mm256_castsi256_si128(sum),
            arch::_mm256_extracti128_si256(sum, 1),
        ),
        arch::_mm256_extracti128_si256(v3, 1),
    ))
}

/// `fold_long` with four 512-bit vectors. Leaves up to 15 vectors in `data`.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(
    enable = "pclmulqdq",
    enable = "sse2",
    enable = "sse4.1",
    enable = "ssse3",
    enable = "avx",
    enable = "avx2",
    enable = "vpclmulqdq",
    enable = "avx512f"
)]
fn fold_long_avx512(x: Passed, data: &mut &[u8]) -> Passed {
    let carry = arch::_mm512_zextsi128_si512(fold_in(x, arch::_mm_setzero_si128(), forward(1)));
    let mut v0 = arch::_mm512_xor_si512(get512(data), carry);
    let mut v1 = get512(data);
    let mut v2 = get512(data);
    let mut v3 = get512(data);
    let k = arch::_mm512_set_epi64(
        K_2048_HIGH,
        K_2048_LOW,
        K_2048_HIGH,
        K_2048_LOW,
        K_2048_HIGH,
        K_2048_LOW,
        K_2048_HIGH,
        K_2048_LOW,
    );
    while data.len() >= 256 {
        v0 = fold_onto512(v0, get512(data), k);
        v1 = fold_onto512(v1, get512(data), k);
        v2 = fold_onto512(v2, get512(data), k);
        v3 = fold_onto512(v3, get512(data), k);
    }
    // As `fold_long_avx2` ends, with 16 lanes: the keys for 15 vectors forward down to 1.
    let k = &KEYS[SHORT - 15..SHORT + 1];
    let rest = arch::_mm512_xor_si512(
        arch::_mm512_xor_si512(
            fold512(v1, keys512(&k[4..8])),
            fold512(v2, keys512(&k[8..12])),
        ),
        fold512(v3, keys512(&k[12..16])),
    );
    let sum = arch::_mm512_xor_si512(rest, fold512(v0, keys512(&k[..4])));
    let halves = arch::_mm256_xor_si256(
        arch::_mm512_castsi512_si256(sum),
        arch::_mm512_extracti64x4_epi64(sum, 1),
    );
    pass(arch::_mm_xor_si128(
        arch::_mm_xor_si128(
            arch::_mm256_castsi256_si128(halves),
            arch::_mm256_extracti128_si256(halves, 1),
        ),
        arch::_mm512_extracti32x4_epi32(v3, 3),
    ))
}

/// The keys for four vectors in a row as one.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx512f")]
fn keys512(k: &[u128]) -> arch::__m512i {
    arch::_mm512_set_epi64(
        (k[3] >> 64) as i64,
        k[3] as i64,
        (k[2] >> 64) as i64,
        k[2] as i64,
        (k[1] >> 64) as i64,
        k[1] as i64,
        (k[0] >> 64) as i64,
        k[0] as i64,
    )
}

/// `fold128` for four vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx512f", enable = "vpclmulqdq")]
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

/// Loads the next 32 bytes of `data` and advances `data` past them.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx")]
fn get256(data: &mut &[u8]) -> arch::__m256i {
    let v = load256(data);
    *data = &data[32..];
    v
}

/// Loads the next 64 bytes of `data` and advances `data` past them.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx512f")]
fn get512(data: &mut &[u8]) -> arch::__m512i {
    let b: &[u8; 64] = data[..64].try_into().unwrap();
    let v = arch::_mm512_set_epi64(
        quad(b, 7),
        quad(b, 6),
        quad(b, 5),
        quad(b, 4),
        quad(b, 3),
        quad(b, 2),
        quad(b, 1),
        quad(b, 0),
    );
    *data = &data[64..];
    v
}

/// `fold_onto` for two vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx2", enable = "vpclmulqdq")]
fn fold_onto256(a: arch::__m256i, b: arch::__m256i, keys: arch::__m256i) -> arch::__m256i {
    let t1 = arch::_mm256_clmulepi64_epi128(a, keys, 0x00);
    let t2 = arch::_mm256_clmulepi64_epi128(a, keys, 0x11);
    arch::_mm256_xor_si256(arch::_mm256_xor_si256(b, t1), t2)
}

/// `fold_onto` for four vectors at a time.
#[cfg(stable_vpclmulqdq)]
#[inline]
#[target_feature(enable = "avx512f", enable = "vpclmulqdq")]
fn fold_onto512(a: arch::__m512i, b: arch::__m512i, keys: arch::__m512i) -> arch::__m512i {
    let t1 = arch::_mm512_clmulepi64_epi128(a, keys, 0x00);
    let t2 = arch::_mm512_clmulepi64_epi128(a, keys, 0x11);
    arch::_mm512_xor_si512(arch::_mm512_xor_si512(b, t1), t2)
}

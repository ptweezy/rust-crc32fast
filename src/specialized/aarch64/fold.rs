//! Folds input into the accumulator of a `Hasher` that takes its input in pieces.
//!
//! Such a `Hasher` doesn't reduce its input to a CRC after each piece: the next piece would wait
//! for the folds that halve the streams and for two `crc32x`. Its accumulator holds the input so
//! far as 128 unreduced bits instead. `fold_into` folds the accumulator and each new vector
//! straight to the end of the new input, each with the keys for its own distance, so no fold
//! waits for another: the next piece waits for one multiply and two XORs. Up to `TAIL` bytes, the
//! work is the same for each length, so the CPU has no branch to guess wrong when lengths vary.
//!
//! Every function here is safe. From Rust 1.87, an intrinsic is safe to call in a function that
//! enables its target features, and `build.rs` compiles this module only from there. Calling one
//! of these functions from outside is still unsafe, as the CPU might lack its features:
//! `State::update` does that.
//!
//! Little-endian only: a vector is the bytes it was loaded from, in order.
#![forbid(unsafe_code)]
// `build.rs` gates this module to rustc >= 1.87, past the `crc32` intrinsics of 1.80.
#![allow(clippy::incompatible_msrv)]

use super::arch;
use super::{FOLD_1024, FOLD_128, FOLD_2048, FOLD_256, FOLD_512};
use crate::combine::{fold_keys, next_fold_keys};

/// The most whole vectors that go straight to the end of an input, each with its own keys. More
/// take the streams of `fold_long`.
const MAX_SHORT: usize = 16;

/// The most bytes that `fold_tail` takes: four vectors.
const TAIL: usize = 64;

/// Whether to suit Apple's CPUs. They start more instructions a cycle than others, `PMULL` too, but
/// take only one jump.
pub(super) const APPLE: bool = cfg!(target_vendor = "apple");

/// Whether to use `EOR3`: where the target has it, but only for Apple's CPUs. Others, such as a
/// Neoverse N2, run it where they run `PMULL`, so it takes that one's turn.
const EOR3: bool = APPLE && cfg!(target_feature = "sha3");

/// The entries of `KEYS` for one remainder of a byte count by 16: a power of two, which takes one
/// instruction to multiply by.
const ROW: usize = 32;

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

/// The keys that fold a vector forward by each count of bytes, from 1 to 15 more than `MAX_SHORT`
/// vectors, where `keys_at` finds them. A row holds the counts with one remainder by 16, from the
/// most bytes down, then zeros: the keys for `n` bytes are followed by those for 16 bytes fewer,
/// then 32 and so on, which are zero from no bytes down. An entry is both keys as one value, the
/// low key in the low half.
///
/// A row for the remainder `n` ends with what takes the last bytes of an input: at `LAST_KEYS` the
/// keys that fold a vector `n` bytes forward, also for none; at `LAST_MASK` the mask that keeps the
/// top `n` bytes of a vector; and at `FULL_MASK` that mask, but for none the one that keeps all 16.
static KEYS: Lines<[u128; 16 * ROW]> = Lines({
    let mut keys = [0; 16 * ROW];
    let mut k = fold_keys(0);
    let mut n = 0;
    while n < 16 * (MAX_SHORT + 1) {
        let both = k[0] as u128 | (k[1] as u128) << 64;
        if n > 0 {
            keys[ROW * (n % 16) + MAX_SHORT - n / 16] = both;
        }
        if n < 16 {
            let mask = if n > 0 { !0 << (128 - 8 * n) } else { 0 };
            keys[ROW * n + LAST_KEYS] = both;
            keys[ROW * n + LAST_MASK] = mask;
            keys[ROW * n + FULL_MASK] = if n > 0 { mask } else { !0 };
        }
        k = next_fold_keys(k);
        n += 1;
    }
    keys
});
const LAST_KEYS: usize = ROW - 3;
const LAST_MASK: usize = ROW - 2;
const FULL_MASK: usize = ROW - 1;

/// `GATHER[n]` is the `TBL` index that moves the `n` bytes that `fold_tiny` loads to the top of a
/// vector, in their order, and zeroes the rest, as indexes outside the vector give zero.
static GATHER: Lines<[[u8; 16]; 16]> = Lines({
    let mut index = [[0xFF; 16]; 16];
    let mut n = 0;
    while n < 16 {
        let mut i = 0;
        while i < n {
            // `fold_tiny` loads 8 bytes to 0, then 4 to 8, 2 to 12 and 1 to 14: each count that
            // `n` has in binary.
            index[n][16 - n + i] = if i < n & 8 {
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
    index
});

/// The first 16 bytes of `bytes` as a vector: one load.
#[inline]
#[target_feature(enable = "aes")]
fn load(bytes: &[u8]) -> arch::uint64x2_t {
    let bytes: [u8; 16] = bytes[..16].try_into().unwrap();
    arch::vreinterpretq_u64_p128(u128::from_le_bytes(bytes))
}

/// Loads the next 16 bytes of `data` and advances `data` past them.
#[inline]
#[target_feature(enable = "aes")]
fn get(data: &mut &[u8]) -> arch::uint64x2_t {
    let v = load(data);
    *data = &data[16..];
    v
}

/// The two fold constants as a vector, low lane first.
#[inline]
#[target_feature(enable = "aes")]
fn keys(k: [u64; 2]) -> arch::uint64x2_t {
    arch::vreinterpretq_u64_p128(u128::from(k[0]) | u128::from(k[1]) << 64)
}

/// Where `KEYS` holds the keys that fold a vector to the end of `n` more bytes, up to `MAX_SHORT`
/// vectors and 15 bytes. The entries after it are for a vector 16 bytes further on, then 32 and
/// so on, and zero for one at the end or past it.
#[inline]
fn keys_at(n: usize) -> usize {
    debug_assert!(n < 16 * (MAX_SHORT + 1));
    ROW * (n % 16) + MAX_SHORT - n / 16
}

/// The keys at `at` in `KEYS` as a vector.
#[inline]
#[target_feature(enable = "aes")]
fn keys_from(at: usize) -> arch::uint64x2_t {
    arch::vreinterpretq_u64_p128(KEYS[at])
}

/// Folds `a` forward by the distance `k` is for and adds it to `b`: `a.lo * k.lo + a.hi * k.hi +
/// b`, carry-less.
#[inline]
#[target_feature(enable = "aes")]
fn fold(a: arch::uint64x2_t, b: arch::uint64x2_t, k: arch::uint64x2_t) -> arch::uint64x2_t {
    let lo = arch::vmull_p64(arch::vgetq_lane_u64::<0>(a), arch::vgetq_lane_u64::<0>(k));
    let hi = arch::vmull_high_p64(
        arch::vreinterpretq_p64_u64(a),
        arch::vreinterpretq_p64_u64(k),
    );
    arch::veorq_u64(
        b,
        arch::veorq_u64(
            arch::vreinterpretq_u64_p128(lo),
            arch::vreinterpretq_u64_p128(hi),
        ),
    )
}

/// The CRC of `data`, which is shorter than `MIN_PMULL_BYTES`: a new `Hasher`'s first input,
/// which most often is its only one.
///
/// Nothing waits for a new CRC's state, so this takes the least work rather than the least
/// time from one CRC to the next. The work depends on the length in few steps, so the CPU has
/// few branches to guess wrong when lengths vary: up to 1, 2 and 5 vectors. Every load is of
/// the input's own bytes at any address, so none waits for an aligned one.
#[cfg_attr(all(target_feature = "crc", target_feature = "aes"), inline)]
#[cfg_attr(
    not(all(target_feature = "crc", target_feature = "aes")),
    inline(never)
)]
#[target_feature(enable = "crc", enable = "aes")]
pub(super) fn once(data: &[u8]) -> u32 {
    // The bytes after the first vector, which the last vector starts at.
    let n = data.len().wrapping_sub(16);
    if super::STATIC {
        // A signed test: a comparison of the length makes the compiler build `fold_into` another
        // way.
        if n as isize <= 0 {
            return tiny(data);
        }
    } else if n == 0 || n >= TAIL {
        return new_by_bytes(data);
    }
    let new = arch::vsetq_lane_u64::<0>(0xFFFF_FFFF, arch::vdupq_n_u64(0));
    let x = arch::veorq_u64(load(data), new);
    // `State::step` leaves this test to here, out of the way of shorter input.
    if super::STATIC && data.len() > TAIL {
        crate::unlikely();
        return new_by_bytes(data);
    }
    let at = keys_at(n);
    let last = data.len() - 16;
    let keep = keys_from(ROW * (n % 16) + FULL_MASK);
    let mut sum = arch::vandq_u64(load(&data[last..]), keep);
    each!(i in 0..2 {
        let vector = whole(load(&data[(16 + 16 * i).min(last)..]));
        sum = fold_end(vector, sum, whole(keys_from(at + 1 + i)));
    });
    finish(fold_end(x, sum, whole(keys_from(at))))
}

/// `once` for up to a vector. Where the target lacks the features, callers go straight to it.
///
/// From a zero state, neither inversion takes a step: what the two add to a CRC is the CRC of as
/// many zeros.
#[cfg_attr(all(target_feature = "crc", target_feature = "aes"), inline)]
#[cfg_attr(
    not(all(target_feature = "crc", target_feature = "aes")),
    inline(never)
)]
#[target_feature(enable = "crc")]
pub(super) fn tiny(data: &[u8]) -> u32 {
    let n = data.len();
    debug_assert!(n <= 16);
    // Whole words need none of the work below, and none of theirs waits for the length. One test
    // for both lengths suits Apple's CPUs, and one for each suits the others.
    if APPLE && n % 8 == 0 {
        crate::unlikely();
        if n < 8 {
            crate::unlikely();
            return 0;
        }
        return whole_words(data);
    }
    if !APPLE && n == 8 {
        crate::unlikely();
        return whole_words(data);
    }
    if !APPLE && n == 16 {
        crate::unlikely();
        return whole_words(data);
    }
    // One test for 4 to 16 bytes.
    if n.wrapping_sub(4) <= 12 {
        return two_words(data);
    }
    let first = match *data {
        [] => return 0,
        [first, ..] if n < 4 => first,
        _ => return new_by_bytes(data),
    };
    // The first, the middle and the last byte, at the end of a word.
    let (from, middle) = (4 - n, n / 2);
    let word = u32::from(first) << (8 * from)
        | u32::from(data[middle]) << (8 * (from + middle))
        | u32::from(data[n - 1]) << 24;
    arch::__crc32w(0, word) ^ OF_FEW_ZEROS[n]
}

/// `tiny` for 8 or 16 bytes.
#[inline]
#[target_feature(enable = "crc")]
fn whole_words(data: &[u8]) -> u32 {
    let first = u64::from_le_bytes(chunk(data, 0)) ^ BEFORE;
    if data.len() < 16 {
        return arch::__crc32d(0, first ^ AFTER);
    }
    let last = u64::from_le_bytes(chunk(data, 8)) ^ AFTER;
    arch::__crc32d(arch::__crc32d(0, first), last)
}

/// `tiny` for 4 to 16 bytes, but not for 8. Each length takes the same work: they are at the end of
/// two words, after zeros, which leave a zero state as it is.
#[inline]
#[target_feature(enable = "crc")]
fn two_words(data: &[u8]) -> u32 {
    let n = data.len();
    debug_assert!((4..=16).contains(&n) && n != 8);
    // The last 8 bytes, or as many as there are: two loads, which overlap below 8. Turning the
    // first to the right by what there is puts it before the end of the word.
    let end = n.min(8);
    let low = u64::from(u32::from_le_bytes(chunk(&data[n - end..], 0)));
    let high = u64::from(u32::from_le_bytes(chunk(data, n - 4)));
    let last = low.rotate_right(8 * end as u32) | high << 32;
    // The bytes before them, or zeros if there are none.
    let first = data.get(..8).unwrap_or(OF_ZEROS[..2].as_flattened());
    let first = u64::from_le_bytes(first.try_into().unwrap()) << (8 * (16 - n) % 64);
    arch::__crc32d(arch::__crc32d(0, first), last) ^ u32::from_le_bytes(OF_ZEROS[n])
}

/// The CRC of `n` zeros.
const fn of_zeros(n: usize) -> u32 {
    let (mut c, mut i) = (!0u32, 0);
    while i < 8 * n {
        c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        i += 1;
    }
    !c
}

/// `OF_ZEROS[n]` is `of_zeros(n)`, for `n` from 4 up. The first two are 0: `two_words` loads them in
/// place of input, so that it computes one address.
static OF_ZEROS: [[u8; 4]; 17] = {
    let (mut t, mut n) = ([[0; 4]; 17], 4);
    while n < t.len() {
        t[n] = of_zeros(n).to_le_bytes();
        n += 1;
    }
    t
};

/// `of_zeros(n)` for the least `n`.
static OF_FEW_ZEROS: [u32; 4] = [0, of_zeros(1), of_zeros(2), of_zeros(3)];

/// The CRC after `crc` of up to a vector of `data`. The next CRC often waits for this one, so each
/// length takes as little time as it can from one to the next, with few jumps: Apple's CPUs take
/// one a cycle. A function of its own, so that `Hasher::update` can call it straight.
///
/// From 4 bytes up, neither inversion of the state is a step of its own. A `crc32x` starts with the
/// exclusive or of the state and the data, so the first inversion goes onto the data. The second
/// goes in with the last bytes, as `AFTER`, which a zero state turns into ones.
#[inline(never)]
#[target_feature(enable = "crc")]
pub(super) fn few(crc: u32, data: &[u8]) -> u32 {
    // This test, this way around, comes first: 8 bytes take no jump, and longer input takes one.
    if data.len() >= 8 {
        return at_least_8(crc, data);
    }
    let (n, state) = (data.len(), u64::from(crc));
    if n < 4 {
        return less_than_4(crc, data);
    }
    let first = u32::from_le_bytes(chunk(data, 0));
    if n == 4 {
        return arch::__crc32w(crc, first ^ !(AFTER >> 32) as u32);
    }
    // 5 to 7 bytes: two loads that overlap, at the end of a word, after zeros. Those leave a
    // zero state as it is, so the state goes onto the bytes.
    let up = 64 - 8 * n;
    let last = u64::from(u32::from_le_bytes(chunk(data, n - 4))) << 32;
    let word = u64::from(first) << up | last;
    arch::__crc32d(0, word ^ (state ^ BEFORE) << up ^ AFTER)
}

/// The inversion of the state before the data, for the first word.
const BEFORE: u64 = 0xFFFF_FFFF;

/// The one after the data, for the last word.
const AFTER: u64 = 0x9226_F562 << 32;

/// `AFTER` for a last word with one more byte after it.
const AFTER_9: u64 = 0xF47B_F9CC << 32;

/// `few` for 8 bytes or more.
#[inline]
#[target_feature(enable = "crc")]
fn at_least_8(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    let first = u64::from_le_bytes(chunk(data, 0)) ^ BEFORE;
    if n == 8 {
        return arch::__crc32d(crc, first ^ AFTER);
    }
    let last = u64::from_le_bytes(chunk(data, n - 8)) ^ AFTER;
    if n == 16 {
        return arch::__crc32d(arch::__crc32d(crc, first), last);
    }
    if n == 9 {
        crate::unlikely();
        return arch::__crc32b(arch::__crc32d(crc, first ^ AFTER_9), data[8]);
    }
    if n > 16 {
        crate::unlikely();
        return by_bytes(crc, data);
    }
    let (c, onto) = split_first(crc, first, n);
    arch::__crc32d(c, last ^ onto)
}

/// Takes the first 1 to 8 of `n` bytes, which leaves whole words. `first` is the word that they
/// start. Returns the state after them, and what goes onto the next word.
///
/// The bytes go in after zeros. What they don't take of the state goes onto the next word.
#[inline]
#[target_feature(enable = "crc")]
fn split_first(crc: u32, first: u64, n: usize) -> (u32, u64) {
    let (state, more) = (u64::from(crc), 8 * ((n - 1) % 8));
    // First, because the caller may wait for it, and an Apple M1 takes one of these a cycle.
    let c = arch::__crc32d(0, state << (56 - more));
    // `ones` is `BEFORE >> 8 >> more`, written so that the compiler doesn't merge it with the
    // state's shifts, which would take the state a step longer.
    let ones = if more < 24 { !0 >> 8 >> more } else { 0 };
    let head = arch::__crc32d(0, first << (56 - more)) ^ ones;
    (c, u64::from(head) ^ state >> 8 >> more)
}

/// `few` for 17 to 63 bytes.
#[cfg_attr(all(target_feature = "crc", target_feature = "aes"), inline)]
#[cfg_attr(
    not(all(target_feature = "crc", target_feature = "aes")),
    inline(never)
)]
#[target_feature(enable = "crc")]
pub(super) fn dozens(crc: u32, data: &[u8]) -> u32 {
    let n = data.len();
    if !(17..64).contains(&n) {
        crate::unlikely();
        return few(crc, data);
    }
    let first = u64::from_le_bytes(chunk(data, 0)) ^ BEFORE;
    let last = u64::from_le_bytes(chunk(data, n - 8)) ^ AFTER;
    // Whole words take an instruction each, and so does one more byte.
    if n % 8 == 0 {
        crate::unlikely();
        return arch::__crc32d(words(crc, first, &data[8..n - 8]), last);
    }
    if n % 8 == 1 {
        crate::unlikely();
        let last = u64::from_le_bytes(chunk(data, n - 9)) ^ AFTER_9;
        let c = arch::__crc32d(words(crc, first, &data[8..n - 9]), last);
        return arch::__crc32b(c, data[n - 1]);
    }
    let (mut c, mut onto) = split_first(crc, first, n);
    for word in data[1..n - 8].rchunks_exact(8).rev() {
        c = arch::__crc32d(c, u64::from_le_bytes(word.try_into().unwrap()) ^ onto);
        onto = 0;
    }
    arch::__crc32d(c, last)
}

/// Advances the state `c` over the word `first`, then the whole words of `data`.
#[inline]
#[target_feature(enable = "crc")]
fn words(mut c: u32, first: u64, data: &[u8]) -> u32 {
    c = arch::__crc32d(c, first);
    for word in data.chunks_exact(8) {
        c = arch::__crc32d(c, u64::from_le_bytes(word.try_into().unwrap()));
    }
    c
}

/// `few` for less than 4 bytes.
#[inline]
#[target_feature(enable = "crc")]
fn less_than_4(crc: u32, data: &[u8]) -> u32 {
    match *data {
        [] => crc,
        [a] => !arch::__crc32b(!crc, a),
        [a, b, ref more @ ..] => {
            let c = arch::__crc32h(!crc, u16::from_le_bytes([a, b]));
            match *more {
                [] => !c,
                [last, ..] => !arch::__crc32b(c, last),
            }
        }
    }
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
#[target_feature(enable = "aes")]
fn fold_tiny(x: arch::uint64x2_t, data: &[u8]) -> arch::uint64x2_t {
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
    let loaded = arch::vreinterpretq_u64_p128(u128::from(low) | u128::from(high) << 64);
    let bytes = arch::vqtbl1q_u8(
        arch::vreinterpretq_u8_u64(loaded),
        arch::vreinterpretq_u8_u64(load(&GATHER[n])),
    );
    fold(x, arch::vreinterpretq_u64_u8(bytes), keys_from(keys_at(n)))
}

/// Folds the last `n` bytes of `data`, 1 to `TAIL`, into the accumulator `x`, whose keys are at
/// `at` in `KEYS`. Those for the first vector of the `n` bytes are at `after`. `data` has 16
/// bytes or more, of which the bytes before those are only loaded. `sum` is what the bytes
/// before them fold to.
///
/// The work is the same for each `n`. Three vectors start 0, 16 and 32 bytes into the `n` bytes,
/// and each that would pass the end of `data` moves back to end there, where its keys are zero.
/// A last one ends `data`, with only the bytes that no other vector folds. Each folds straight
/// to the end with the keys for its distance in bytes.
#[inline]
#[target_feature(enable = "aes")]
fn fold_tail(
    x: arch::uint64x2_t,
    mut sum: arch::uint64x2_t,
    data: &[u8],
    n: usize,
    at: usize,
    after: usize,
) -> arch::uint64x2_t {
    debug_assert!((1..=TAIL).contains(&n) && n <= data.len() && data.len() >= 16);
    let (from, last) = (data.len() - n, data.len() - 16);
    let keep = keys_from(ROW * (n % 16) + FULL_MASK);
    sum = arch::veorq_u64(sum, arch::vandq_u64(load(&data[last..]), keep));
    each!(i in 0..3 {
        let vector = whole(load(&data[(from + 16 * i).min(last)..]));
        sum = fold_end(vector, sum, whole(keys_from(after + i)));
    });
    // Last, so that the next call waits for one multiply.
    fold_end(x, sum, whole(keys_from(at)))
}

/// Returns the sum of the whole blocks of `TAIL` bytes in `data`, up to four, with each vector
/// folded forward by its keys in `k`, which holds four for each block.
///
/// Straight-line code for each block: a loop would end in one more branch for the CPU to guess,
/// which an Apple M4 gets wrong often enough to double the time for two blocks.
#[inline]
#[target_feature(enable = "aes")]
#[allow(unused_assignments)] // of the last block
fn fold_blocks(mut data: &[u8], mut k: &[u128]) -> arch::uint64x2_t {
    let mut sum = arch::vdupq_n_u64(0);
    'done: {
        each!(_block in 0..4 {
            let (Some((block, rest)), Some((four, more))) =
                (data.split_first_chunk::<TAIL>(), k.split_first_chunk::<4>())
            else {
                break 'done;
            };
            each!(i in 0..4 {
                let vector = whole(load(&block[16 * i..]));
                sum = fold_end(vector, sum, whole(arch::vreinterpretq_u64_p128(four[i])));
            });
            (data, k) = (rest, more);
        });
    }
    sum
}

/// Returns the accumulator `x` with `data` added: the input it holds, without reducing it to a
/// CRC.
///
/// The C calling convention passes and returns a vector in a register. Rust's own passes it in
/// memory here, which the next call would wait for.
#[target_feature(enable = "crc", enable = "aes")]
#[cfg_attr(target_feature = "sha3", target_feature(enable = "sha3"))]
#[allow(improper_ctypes_definitions)] // only Rust calls this
pub(super) extern "C-unwind" fn fold_into(x: arch::uint64x2_t, data: &[u8]) -> arch::uint64x2_t {
    let n = data.len();
    if n <= 16 {
        if n == 16 {
            // One whole vector, which input often comes in: no key to look up.
            fold(x, load(data), keys(FOLD_128))
        } else {
            fold_tiny(x, data)
        }
    } else if n <= TAIL {
        let at = keys_at(n);
        fold_tail(x, arch::vdupq_n_u64(0), data, n, at, at + 1)
    } else if n < 16 * (MAX_SHORT + 1) {
        fold_many(x, data)
    } else {
        fold_far(x, data)
    }
}

/// `fold_into` after the CRC `crc` of the input so far, where no accumulator exists yet: `first`,
/// the 16 bytes before `data`, makes one that holds that input too. As `fold_streams` starts: the
/// inverse of the CRC goes onto the first four bytes.
#[target_feature(enable = "crc", enable = "aes")]
#[cfg_attr(target_feature = "sha3", target_feature(enable = "sha3"))]
#[allow(improper_ctypes_definitions)] // only Rust calls this
pub(super) extern "C-unwind" fn fold_from(
    crc: u32,
    first: &[u8; 16],
    data: &[u8],
) -> arch::uint64x2_t {
    // As an `f64`, as in `fold_streams`: one `FMOV`.
    let crc = arch::vsetq_lane_f64::<0>(f64::from_bits(u64::from(!crc)), arch::vdupq_n_f64(0.0));
    fold_into(
        arch::veorq_u64(load(first), arch::vreinterpretq_u64_f64(crc)),
        data,
    )
}

/// The CRC after `crc` of `data`, which holds 4 KiB or more. A function of its own, which
/// `calculate_pmull` jumps to with its own arguments.
#[target_feature(enable = "crc", enable = "aes")]
#[cfg_attr(target_feature = "sha3", target_feature(enable = "sha3"))]
#[inline(never)]
pub(super) fn crc_far(crc: u32, data: &[u8]) -> u32 {
    // The keys that fold a vector back by one: x^(2^32 - 1) is 1 modulo p(x), so 2^32 - 2
    // vectors forward is one back.
    const BACK_128: [u64; 2] = fold_keys(128 * (0xFFFF_FFFF - 1));
    // The state goes onto the first 4 bytes of `data`, as in `fold_streams`. Folded back by one
    // vector, it is the accumulator before `data`.
    let x = arch::vmull_p64(u64::from(!crc), BACK_128[0]);
    finish(fold_far(arch::vreinterpretq_u64_p128(x), data))
}

/// The most bytes, plus one, that `crc_streams` takes: `LATE` has a key for each 16.
pub(super) const STREAMS_MAX: usize = 4096;

/// The streams of `crc_streams`. The count costs nothing but registers: whatever it is, each vector
/// takes one fold.
const STREAMS: usize = 16;

/// The least input that `fold_far` takes 16 streams for, not 8. Apple's CPUs start four `PMULL`s a
/// cycle, so 16 streams pay for all that gets there. Where a CPU starts one, 8 keep it busy, and
/// joining 16 takes longer.
const WIDE: usize = if APPLE { 0 } else { 2048 };

/// The keys that fold `STREAMS` vectors forward: in the second row plus p(x), which folds alike, so
/// that the compiler can't take them for constants, which take seven instructions to build. The
/// length picks a row.
static ROUND: [u128; 2] = {
    let k = FOLD_ROUND[0] as u128 | (FOLD_ROUND[1] as u128) << 64;
    [k, k ^ (0x1_DB71_0641 << 64 | 0x1_DB71_0641)]
};
const FOLD_ROUND: [u64; 2] = fold_keys(128 * STREAMS as u64);

/// `LATE[q]` is x^(128 q - 97) modulo p(x), reflected: times the CRC state, it is what the state
/// adds to the last of `q` vectors after it. So a call that waits for the CRC of the one before
/// waits for two multiplies, not for every fold.
static LATE: [u32; STREAMS_MAX / 16] = {
    let mut t = [0; STREAMS_MAX / 16];
    // x^31, then times x^128 for each next `q`.
    let mut k: u32 = 1;
    let mut q = 1;
    while q < STREAMS_MAX / 16 {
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

/// The most bytes that `crc_near` takes, each vector straight to the end.
pub(super) const NEAR: usize = 16 * MAX_SHORT - 1;

/// The CRC after `crc` of `data`, 64 to `NEAR` bytes: each vector folds straight to the end, with
/// the keys for its own distance. When lengths vary, the CPU can guess one branch wrong, not one
/// for each bit of the length. The CRC state goes in last, so that a call that waits for the CRC of
/// the one before doesn't wait for every fold.
#[inline]
#[target_feature(enable = "crc", enable = "aes")]
#[cfg_attr(target_feature = "sha3", target_feature(enable = "sha3"))]
pub(super) fn crc_near(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(TAIL..=NEAR).contains(&len) {
        return by_bytes(crc, data);
    }
    let k = keys_at(len - 16);
    // The last 1 to 16 bytes, then the vectors before them.
    let last = arch::vandq_u64(
        load(&data[len - 16..]),
        keys_from(ROW * (len % 16) + FULL_MASK),
    );
    let mut sums = [last, arch::vdupq_n_u64(0)];
    fold_sums(
        1,
        whole(load(&data[16..])),
        &mut sums,
        whole(keys_from(k + 1)),
    );
    // An exit after each vector. Written out: a loop would have one exit, which the CPU then
    // guesses wrong.
    macro_rules! fold_each {
        ($done:lifetime $($i:literal)*) => {
            $(
                if len <= 16 * $i + 16 {
                    break $done;
                }
                let x = whole(load(&data[16 * $i..]));
                fold_sums($i, x, &mut sums, whole(keys_from(k + $i)));
            )*
        };
    }
    'done: {
        fold_each!('done 2 3 4 5 6 7 8 9 10 11 12 13 14);
    }
    let crc = arch::vsetq_lane_f64::<0>(f64::from_bits(u64::from(!crc)), arch::vdupq_n_f64(0.0));
    let first = arch::veorq_u64(load(data), arch::vreinterpretq_u64_f64(crc));
    let sum = arch::veorq_u64(sums[0], sums[1]);
    finish(fold3(first, sum, whole(keys_from(k))))
}

/// `crc_near` for `MID_MAX` bytes to below `STREAMS_MAX`, with a second branch to guess: a loop.
///
/// The streams take whole rounds of a vector each. The vectors that are too many for that go in
/// first, each onto its stream. In the end, each stream folds straight to the end with the keys for
/// its own distance in bytes, so no fold waits for another.
#[inline(never)]
#[target_feature(enable = "crc", enable = "aes")]
pub(super) fn crc_streams(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if len < MID_MAX {
        return by_bytes(crc, data);
    }
    let vectors = len / 16;
    let (odd, rounds) = data.split_at(16 * (vectors % STREAMS));
    let Some((round, mut rest)) = rounds.split_first_chunk::<{ 16 * STREAMS }>() else {
        return by_bytes(crc, data);
    };
    let k = whole(arch::vreinterpretq_u64_p128(ROUND[len % 2]));
    let mut v = [k; STREAMS];
    each!(i in 0..16 { v[i] = load(&round[16 * i..]) });
    let mut odd = odd.rchunks_exact(16);
    'done: {
        each!(i in [15 14 13 12 11 10 9 8 7 6 5 4 3 2 1] {
            let Some(x) = odd.next() else {
                break 'done;
            };
            v[i] = fold_end(whole(load(x)), v[i], k);
        });
    }
    // As constants, the halves of the key take a register each. The compiler then puts an `EOR`
    // after each `PMULL`, which Apple's CPUs run as one.
    let k = keys(FOLD_ROUND);
    while let Some((round, more)) = rest.split_first_chunk::<{ 16 * STREAMS }>() {
        each!(i in 0..16 { v[i] = fold(v[i], load(&round[16 * i..]), k) });
        rest = more;
    }
    // The last 0 to 15 bytes, and the keys for what comes before them.
    let row = ROW * (len % 16);
    let mut sum = arch::vandq_u64(load(&data[len - 16..]), keys_from(row + LAST_MASK));
    each!(i in [0 1 2 3 4 5 6 7 8 9 10 11 12 13 14] {
        let vectors = STREAMS - 1 - i;
        // Not `fold_end`: its `EOR3` leaves Apple's CPUs no `EOR` to run as one with a `PMULL`.
        sum = fold(v[i], sum, whole(keys_from(row + MAX_SHORT - vectors)));
    });
    let late = arch::vmull_p64(u64::from(!crc), u64::from(LATE[vectors % LATE.len()]));
    let last = arch::veorq_u64(v[STREAMS - 1], arch::vreinterpretq_u64_p128(late));
    // Most common lengths leave no bytes to fold over. With `EOR3`, the compiler then orders the
    // loop worse, so not there.
    if !EOR3 && len % 16 == 0 {
        return finish(arch::veorq_u64(last, sum));
    }
    finish(fold_end(last, sum, whole(keys_from(row + LAST_KEYS))))
}

/// `fold`, with one `EOR3` for its two `EOR`s where `EOR3` says so.
#[cfg(not(all(target_feature = "sha3", target_vendor = "apple")))]
#[inline]
#[target_feature(enable = "aes")]
fn fold3(a: arch::uint64x2_t, b: arch::uint64x2_t, k: arch::uint64x2_t) -> arch::uint64x2_t {
    fold(a, b, k)
}
#[cfg(all(target_feature = "sha3", target_vendor = "apple"))]
#[inline]
#[target_feature(enable = "aes", enable = "sha3")]
fn fold3(a: arch::uint64x2_t, b: arch::uint64x2_t, k: arch::uint64x2_t) -> arch::uint64x2_t {
    let lo = arch::vmull_p64(arch::vgetq_lane_u64::<0>(a), arch::vgetq_lane_u64::<0>(k));
    let hi = arch::vmull_high_p64(
        arch::vreinterpretq_p64_u64(a),
        arch::vreinterpretq_p64_u64(k),
    );
    arch::veor3q_u64(
        b,
        arch::vreinterpretq_u64_p128(lo),
        arch::vreinterpretq_u64_p128(hi),
    )
}

/// Folds vector `i` onto the exclusive or of two sums, each of which has the time of a fold for its
/// own. Without `EOR3`, the low product goes onto one and the high one onto the other.
#[cfg(not(all(target_feature = "sha3", target_vendor = "apple")))]
#[inline]
#[target_feature(enable = "aes")]
fn fold_sums(
    _i: usize,
    a: arch::uint64x2_t,
    sums: &mut [arch::uint64x2_t; 2],
    k: arch::uint64x2_t,
) {
    let lo = arch::vmull_p64(arch::vgetq_lane_u64::<0>(a), arch::vgetq_lane_u64::<0>(k));
    let hi = arch::vmull_high_p64(
        arch::vreinterpretq_p64_u64(a),
        arch::vreinterpretq_p64_u64(k),
    );
    sums[0] = arch::veorq_u64(sums[0], arch::vreinterpretq_u64_p128(lo));
    sums[1] = arch::veorq_u64(sums[1], arch::vreinterpretq_u64_p128(hi));
}
/// Folds vector `i` onto one of two sums in turn, which leaves each the time of a fold for its own.
#[cfg(all(target_feature = "sha3", target_vendor = "apple"))]
#[inline]
#[target_feature(enable = "aes", enable = "sha3")]
fn fold_sums(i: usize, a: arch::uint64x2_t, sums: &mut [arch::uint64x2_t; 2], k: arch::uint64x2_t) {
    sums[i % 2] = fold3(a, sums[i % 2], k);
}

/// `crc_near` for more than `NEAR` bytes to below `MID_MAX`. The last 16 vectors make eight
/// streams. Each vector before them folds straight onto its stream, with the keys for its own
/// distance, and the first 0 to 31 bytes, on their own, to the end.
#[inline(never)]
#[target_feature(enable = "crc", enable = "aes")]
#[cfg_attr(target_feature = "sha3", target_feature(enable = "sha3"))]
pub(super) fn crc_mid(crc: u32, data: &[u8]) -> u32 {
    let len = data.len();
    if !(NEAR + 1..MID_MAX).contains(&len) {
        return by_bytes(crc, data);
    }
    let (before, streams) = data.split_at(len - 256);
    // A multiple of 32 bytes, in a form that the compiler makes paired loads from.
    let before = &before[before.len() % 32..];
    let before = &before[..before.len() & !31];
    let ahead = &AHEAD[len % 2];
    let k = whole(arch::vreinterpretq_u64_p128(ahead[3]));
    let mut v = [k; 8];
    each!(i in 0..8 {
        let x = whole(load(&streams[16 * i..]));
        v[i] = fold3(x, load(&streams[128 + 16 * i..]), k);
    });
    // An exit after each two vectors, written out as in `crc_near`.
    macro_rules! fold_pairs {
        ($done:lifetime $($i:literal $k:literal)*) => {
            $done: {
                $(
                    let Some((before, pair)) = before.split_last_chunk::<32>() else {
                        break $done;
                    };
                    let k = whole(arch::vreinterpretq_u64_p128(ahead[$k]));
                    v[$i] = fold3(whole(load(pair)), v[$i], k);
                    v[$i + 1] = fold3(whole(load(&pair[16..])), v[$i + 1], k);
                )*
                let _ = before;
            }
        };
    }
    // The first stream of a pair and its key.
    fold_pairs!('done
        6 4 4 4 2 4 0 4
        6 5 4 5 2 5 0 5
        6 6 4 6 2 6 0 6
        6 7 4 7 2 7 0 7
        6 8 4 8 2 8 0 8
        6 9 4 9 2 9
    );
    // The first 0 to 31 bytes, folded to the end. Most inputs with none have a common length, so a
    // branch pays.
    let crc = arch::vsetq_lane_f64::<0>(f64::from_bits(u64::from(!crc)), arch::vdupq_n_f64(0.0));
    let crc = arch::vreinterpretq_u64_f64(crc);
    let zero = arch::vdupq_n_u64(0);
    let head = if len % 32 == 0 {
        let late = u64::from(LATE[len / 16 % LATE.len()]);
        arch::vreinterpretq_u64_p128(arch::vmull_p64(arch::vgetq_lane_u64::<0>(crc), late))
    } else {
        let n = len % 32 - 1;
        let first = arch::vandq_u64(load(data), load(&FIRST[15 - n % 16..]));
        let first = arch::veorq_u64(first, crc);
        let more = arch::vandq_u64(
            load(&data[n % 16 + 1..]),
            arch::vreinterpretq_u64_p128(MORE[n / 16]),
        );
        let first = fold3(first, more, whole(arch::vreinterpretq_u64_p128(START[n])));
        let k = whole(arch::vreinterpretq_u64_p128(TO_END[(len / 32 - 8) % 24]));
        fold3(first, zero, k)
    };
    let k = whole(arch::vreinterpretq_u64_p128(ahead[2]));
    each!(i in 0..4 { v[4 + i] = fold3(v[i], v[4 + i], k) });
    let k = whole(arch::vreinterpretq_u64_p128(ahead[1]));
    each!(i in 0..2 { v[6 + i] = fold3(v[4 + i], v[6 + i], k) });
    let last = fold3(v[6], v[7], whole(arch::vreinterpretq_u64_p128(ahead[0])));
    finish(arch::veorq_u64(last, head))
}

/// The keys that fold 1, 2, 4 and 8 vectors forward, then 16, 24 and so on to 56, twice, as in
/// `ROUND`.
static AHEAD: Lines<[[u128; 16]; 2]> = Lines({
    let mut t = [[0; 16]; 2];
    let mut i = 0;
    while i < 10 {
        let vectors = if i < 4 { 1 << i } else { 8 * (i - 2) };
        let k = fold_keys(128 * vectors as u64);
        t[0][i] = k[0] as u128 | (k[1] as u128) << 64;
        t[1][i] = t[0][i] ^ (0x1_DB71_0641 << 64 | 0x1_DB71_0641);
        i += 1;
    }
    t
});

/// `FIRST[16 - n..][..16]` is the mask that keeps the first `n` bytes of a vector.
static FIRST: Lines<[u8; 32]> = Lines({
    let mut mask = [0; 32];
    let mut i = 0;
    while i < 16 {
        mask[i] = 0xFF;
        i += 1;
    }
    mask
});

/// Whether the first bytes are more than one vector, as a mask.
static MORE: [u128; 2] = [0, !0];

/// `START[n]` folds a vector `n - 15` bytes forward.
static START: Lines<[u128; 32]> = Lines({
    let mut t = [0; 32];
    let mut n = 0;
    while n < 32 {
        let k = fold_keys(8 * ((n as u64 + 0xFFFF_FFFF - 15) % 0xFFFF_FFFF));
        t[n] = k[0] as u128 | (k[1] as u128) << 64;
        n += 1;
    }
    t
});

/// `TO_END[i]` folds a vector `16 + 2 * i` vectors forward.
static TO_END: Lines<[u128; 24]> = Lines({
    let mut t = [0; 24];
    let mut i = 0;
    while i < 24 {
        let k = fold_keys(128 * (16 + 2 * i as u64));
        t[i] = k[0] as u128 | (k[1] as u128) << 64;
        i += 1;
    }
    t
});

/// The most bytes, plus one, that `crc_mid` takes.
pub(super) const MID_MAX: usize = 1024;

/// `v`, as a value that the compiler keeps in one vector register: it splits a load of which only
/// the halves are used into two. The shift by 0 leaves no instruction.
#[inline]
#[target_feature(enable = "neon")]
fn whole(v: arch::uint64x2_t) -> arch::uint64x2_t {
    arch::vrshlq_u64(v, arch::vdupq_n_s64(0))
}

/// `fold` for a sum that no other fold waits for. The compiler takes one `EOR3` for the two `EOR`s
/// if they are in this order.
#[inline]
#[target_feature(enable = "aes")]
fn fold_end(a: arch::uint64x2_t, b: arch::uint64x2_t, k: arch::uint64x2_t) -> arch::uint64x2_t {
    if !EOR3 {
        return fold(a, b, k);
    }
    let lo = arch::vmull_p64(arch::vgetq_lane_u64::<0>(a), arch::vgetq_lane_u64::<0>(k));
    let hi = arch::vmull_high_p64(
        arch::vreinterpretq_p64_u64(a),
        arch::vreinterpretq_p64_u64(k),
    );
    arch::veorq_u64(
        arch::veorq_u64(b, arch::vreinterpretq_u64_p128(lo)),
        arch::vreinterpretq_u64_p128(hi),
    )
}

/// `by_bytes` for a new CRC.
#[cold]
#[inline(never)]
fn new_by_bytes(data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(0, data)
}

/// Never called: rather than a panic, which would make every call save registers.
#[cold]
#[inline(never)]
fn by_bytes(crc: u32, data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(crc, data)
}

/// `fold_into` for more than `TAIL` bytes, up to `MAX_SHORT` vectors and 15 bytes: whole blocks
/// of `TAIL` bytes, then the last 1 to `TAIL`.
#[inline]
#[target_feature(enable = "aes")]
fn fold_many(x: arch::uint64x2_t, data: &[u8]) -> arch::uint64x2_t {
    let n = data.len();
    debug_assert!(n > TAIL && n < 16 * (MAX_SHORT + 1));
    // The tail takes a byte or more, so the blocks are the whole ones before the last byte.
    // `KEYS` has the keys for the accumulator, then for each vector of the blocks, then for
    // those of the tail.
    let (at, vectors) = (keys_at(n), 4 * ((n - 1) / TAIL));
    let sum = fold_blocks(&data[..n - 1], &KEYS[at + 1..at + 1 + vectors]);
    fold_tail(x, sum, data, n - 16 * vectors, at, at + 1 + vectors)
}

/// `fold_into` for more than `MAX_SHORT` vectors: streams, then the bytes that those leave. A
/// function of its own, so that shorter input doesn't pay for the registers it saves.
#[target_feature(enable = "crc", enable = "aes")]
#[cfg_attr(target_feature = "sha3", target_feature(enable = "sha3"))]
#[allow(improper_ctypes_definitions)] // only Rust calls this
#[inline(never)]
extern "C-unwind" fn fold_far(x: arch::uint64x2_t, data: &[u8]) -> arch::uint64x2_t {
    // One check here spares the bounds checks below.
    assert!(data.len() >= 16 * (MAX_SHORT + 1));
    let (x, rest) = if data.len() < WIDE {
        fold_long::<8>(x, data, FOLD_1024)
    } else {
        fold_long::<16>(x, data, FOLD_2048)
    };
    fold_into(x, rest)
}

/// Folds whole rounds of `N` vectors of `data` into the accumulator `x` with `N` streams, 8 or
/// 16, as `fold_streams` does, and returns it with the rest of `data`, which is less than 8
/// vectors. `k` folds a vector `N` vectors forward. `data` has at least `N` vectors.
///
/// The accumulator is `N` vectors before the last stream's first vector, so it folds onto that
/// one with `k`. The streams then halve towards the last one, with one key for each level as
/// in `fold_streams`: a key for each stream costs more, as the compiler builds every key in
/// general registers. The last stream only takes XORs on the way, so the next call waits for
/// one multiply here, and for one in each round.
#[inline]
#[target_feature(enable = "aes")]
#[cfg_attr(target_feature = "sha3", target_feature(enable = "sha3"))]
fn fold_long<const N: usize>(
    x: arch::uint64x2_t,
    mut data: &[u8],
    k: [u64; 2],
) -> (arch::uint64x2_t, &[u8]) {
    debug_assert!((N == 8 || N == 16) && data.len() >= 16 * N);
    let k = keys(k);
    // A loop, so that the compiler leaves these loads in front of the caller's branch. The copy
    // lets it keep the streams in registers where it doesn't unroll the loop.
    let mut first = [x; N];
    for v in &mut first {
        *v = get(&mut data);
    }
    let mut v = first;
    v[N - 1] = fold(x, v[N - 1], k);

    // A load for each index: with `get` for each stream in turn, the compiler orders the loop of
    // 8 streams another way on Linux, which a Neoverse N2 runs 8% slower.
    while data.len() >= 16 * N {
        each!(i in 0..16 {
            if i < N {
                v[i] = fold(v[i], load(&data[16 * i..]), k);
            }
        });
        data = &data[16 * N..];
    }

    // 16 streams halve to the last 8, which take 8 more vectors if `data` has them.
    if N == 16 {
        let k = keys(FOLD_1024);
        each!(i in 0..8 { v[i + 8] = fold3(v[i], v[i + 8], k) });
        if data.len() >= 16 * 8 {
            each!(i in 0..8 { v[i + 8] = fold(v[i + 8], get(&mut data), k) });
        }
    }

    // The 8 halve to the last one. What the others fold to goes onto it in one XOR.
    let v = &v[N - 8..];
    let k = keys(FOLD_512);
    let (a, b, c) = (
        fold3(v[0], v[4], k),
        fold3(v[1], v[5], k),
        fold3(v[2], v[6], k),
    );
    let sum = fold3(v[3], arch::vdupq_n_u64(0), k);
    let k = keys(FOLD_256);
    let (a, sum) = (fold3(a, c, k), fold3(b, sum, k));
    let sum = fold3(a, sum, keys(FOLD_128));
    (arch::veorq_u64(v[7], sum), data)
}

/// Returns the CRC of the input that the accumulator `x` holds: the CRC of its 16 bytes from a
/// zero state.
#[inline]
#[target_feature(enable = "crc", enable = "neon")]
#[allow(improper_ctypes_definitions)] // only Rust calls this
pub(super) extern "C-unwind" fn finish(x: arch::uint64x2_t) -> u32 {
    let c = arch::__crc32d(0, arch::vgetq_lane_u64::<0>(x));
    !arch::__crc32d(c, arch::vgetq_lane_u64::<1>(x))
}
/// The CRC after `crc` of the first `N` bytes of `data`, and the bytes after them. `crc32x` takes
/// eight bytes at a time and leaves the multiplier to the rest.
#[inline]
#[target_feature(enable = "crc")]
pub(super) fn by_words<const N: usize>(crc: u32, data: &[u8]) -> (u32, &[u8]) {
    let Some((first, rest)) = data.split_first_chunk::<N>() else {
        return (crc, data);
    };
    let mut c = !crc;
    let mut i = 0;
    while i < N {
        c = arch::__crc32d(c, u64::from_le_bytes(chunk(first, i)));
        i += 8;
    }
    (!c, rest)
}

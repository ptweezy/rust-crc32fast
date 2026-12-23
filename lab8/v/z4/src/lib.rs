//! Fast, SIMD-accelerated CRC32 (IEEE) checksum computation.
//!
//! ## Usage
//!
//! ### Simple usage
//!
//! For simple use-cases, you can call the [`hash()`] convenience function to
//! directly compute the CRC32 checksum for a given byte slice:
//!
//! ```rust
//! let checksum = crc32fast::hash(b"foo bar baz");
//! ```
//!
//! ### Advanced usage
//!
//! For use-cases that require more flexibility or performance, for example when
//! processing large amounts of data, you can create and manipulate a [`Hasher`]:
//!
//! ```rust
//! use crc32fast::Hasher;
//!
//! let mut hasher = Hasher::new();
//! hasher.update(b"foo bar baz");
//! let checksum = hasher.finalize();
//! ```
//!
//! ## Performance
//!
//! This crate contains multiple CRC32 implementations:
//!
//! - A fast baseline implementation: slicing-by-16, and from 640 bytes on most targets a
//!   table-free XOR fold
//! - An optimized implementation for modern `x86` using `sse` and `pclmulqdq` instructions
//! - Wider `x86` implementations using `vpclmulqdq` on 256-bit (`avx2`) and 512-bit (`avx512f`
//!   and `avx512vl`) registers (available when built with Rust 1.89 or newer)
//! - An optimized implementation for `aarch64` using `crc32` instructions, interleaving three
//!   chains on larger inputs, and on CPUs with `pmull` (the `aes` feature), one that folds all but
//!   the shortest input with carry-less multiplies
//!
//! At runtime, the crate detects the CPU's features and selects the best implementation for them.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(missing_docs)]
#![deny(unsafe_code)]
use core::fmt;
use core::hash;
use core::mem::size_of;

mod baseline;
mod combine;
mod specialized;
mod table;

use specialized::Pick;

/// Computes the CRC32 hash of a byte slice.
///
/// Check out [`Hasher`] for more advanced use-cases.
// Small, so that opt-levels 2 and 3 inline it for every caller, with all of `hash_inline`. At the
// others, callers share it.
#[cfg_attr(not(dev_profile), inline)]
pub fn hash(buf: &[u8]) -> u32 {
    specialized::hash(buf)
}

#[derive(Clone)]
/// Represents an in-progress CRC32 computation.
// In this order, the accumulator in `mode` sits 16 bytes in, where `_align` keeps each load and
// store of it within one cache line: one that straddles two costs more than deferring saves.
#[repr(C)]
pub struct Hasher {
    /// The CRC of the input so far, unless `mode` is `Folding`. With this first, each load of it has
    /// the address in the form that the store before it had, which Zen 3 and Zen 4 need to forward
    /// it without a delay.
    state: u32,
    /// How many more updates run straight to a CRC, whatever their length.
    left: i16,
    pick: Pick,
    amount: Amount,
    mode: Mode,
    _align: [specialized::Acc; 0],
}

/// The length of the input so far, at an odd address: only there is it next to the bytes before it.
#[derive(Clone, Copy)]
#[repr(packed)]
struct Amount(u64);

const DEFAULT_INIT_STATE: u32 = 0;

/// The updates of a `Hasher` that run straight to a CRC, before its accumulator starts. Reducing an
/// accumulator takes three multiplies in series, which pay off when more updates follow.
const EAGER: i16 = 4;

/// Whether this build has a kernel that folds. Without one, `mode` stays `Direct`.
const FOLDS: bool = specialized::State::MIN_FOLD_BYTES != usize::MAX;

/// An accumulator next to a one-byte tag: at its own alignment, `Mode` would take 32 bytes.
#[derive(Clone, Copy)]
#[repr(packed)]
struct Packed {
    /// The kernel that folds. Where this is a byte, it's the tag too: the compiler gives the other
    /// mode a value that it can't have. So an update of a hasher that folds tests one byte.
    spec: specialized::State,
    acc: specialized::Acc,
}

/// How a `Hasher` takes its next input.
#[derive(Clone, Copy)]
#[allow(dead_code)] // nothing reads what `EMPTY` holds
enum Mode {
    /// Input runs straight to a CRC, in `state`.
    Direct(Empty),
    /// The accumulator holds the input so far, and `state` is out of date: a hardware kernel has
    /// folded the input into 128 bits, and nothing has reduced them to a CRC.
    Folding(Packed),
}

/// Whether going from one CRC to the next takes the least time for `len` bytes: up to 4, or 8. A test of one bit takes less code than `len & (len - 1) == 0`, which the compiler
/// turns into a count of bits.
#[inline(always)]
fn is_word(len: usize) -> bool {
    len < 16 && 0x11F >> len & 1 != 0
}

/// Zeros in the place of the accumulator of `Folding`. Nothing reads them, but without them the
/// compiler would keep an accumulator from before, through a loop that makes a `Hasher` each time
/// around and across calls.
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct Empty([u8; size_of::<specialized::Acc>()]);

const EMPTY: Empty = Empty([0; size_of::<specialized::Acc>()]);

/// Marks the path that calls it as the unlikely one, which the compiler then moves out of the
/// way of the likely one.
#[cold]
#[inline]
pub(crate) fn unlikely() {}

impl Hasher {
    /// Create a new `Hasher`.
    ///
    /// At runtime, a `Hasher` selects the best implementation for the CPU.
    #[cfg_attr(not(dev_profile), inline)]
    pub fn new() -> Self {
        Self::new_with_initial(DEFAULT_INIT_STATE)
    }

    /// Create a new `Hasher` with an initial CRC32 state.
    ///
    /// This works just like `Hasher::new`, except that it allows for an initial
    /// CRC32 state to be passed in.
    #[cfg_attr(not(dev_profile), inline)]
    pub fn new_with_initial(init: u32) -> Self {
        Self::new_with_initial_len(init, 0)
    }

    /// Create a new `Hasher` with an initial CRC32 state.
    ///
    /// As `new_with_initial`, but also accepts a length (in bytes). The
    /// resulting object can then be used with `combine` to compute `crc(a ||
    /// b)` from `crc(a)`, `crc(b)`, and `len(b)`.
    #[cfg_attr(not(dev_profile), inline)]
    pub fn new_with_initial_len(init: u32, amount: u64) -> Self {
        Self::with_pick(init, amount, Pick::peek())
    }

    #[doc(hidden)]
    // Internal-only API. Don't use.
    #[inline]
    pub fn internal_new_baseline(init: u32, amount: u64) -> Self {
        Self::with_pick(init, amount, Pick::PORTABLE)
    }

    #[doc(hidden)]
    // Internal-only API. Don't use.
    #[inline]
    pub fn internal_new_specialized(init: u32, amount: u64) -> Option<Self> {
        let spec = specialized::State::new()?;
        Some(Self::with_pick(init, amount, Pick::only(spec)))
    }

    #[doc(hidden)]
    // Internal-only API. Don't use. Calls `f` with a `Hasher` for each SIMD implementation the CPU
    // supports, not just the one `new` picks, so the fuzz target can exercise all of them.
    pub fn internal_for_each_specialized(init: u32, amount: u64, mut f: impl FnMut(Self)) {
        specialized::State::for_each_supported(|spec| {
            f(Self::with_pick(init, amount, Pick::only(spec)))
        });
    }

    /// A `Hasher` that goes on from the CRC `init` with the code that `pick` names.
    #[inline]
    fn with_pick(init: u32, amount: u64, pick: Pick) -> Self {
        Hasher {
            amount: Amount(amount),
            state: init,
            left: EAGER,
            pick,
            mode: Mode::Direct(EMPTY),
            _align: [],
        }
    }

    /// Process the given byte slice and update the hash state.
    // Always inlined: only then does the compiler see which path a new `Hasher` takes, and keep it
    // out of memory.
    #[cfg_attr(not(dev_profile), inline(always))]
    pub fn update(&mut self, buf: &[u8]) {
        self.amount.0 += buf.len() as u64;
        // An accumulator takes input of any length, and stays one. With this first, the compiler
        // keeps it in a register through a loop of updates.
        if let Mode::Folding(packed) = &mut self.mode {
            packed.acc = packed.spec.fold(packed.acc, buf);
            return;
        }
        if let (true, [byte]) = (FOLDS && !cfg!(target_arch = "aarch64"), buf) {
            self.state = baseline::one(self.state, *byte);
            return;
        }
        let Some(spec) = self.pick.kernel() else {
            (self.state, self.pick) = specialized::without_kernel(self.state, buf, self.pick);
            return;
        };
        if FOLDS {
            self.left -= 1;
            if self.left < 0 {
                if cfg!(target_arch = "aarch64") && is_word(buf.len()) {
                    self.left = 0;
                } else if let Some(acc) = spec.nothing() {
                    // The mode first, so that the compiler keeps nothing but `self` over the call.
                    self.mode = Mode::Folding(Packed { spec, acc });
                    let acc = spec.start(self.state, buf);
                    if let Mode::Folding(packed) = &mut self.mode {
                        packed.acc = acc;
                    }
                    return;
                }
            }
        }
        self.state = spec.next(self.state, buf);
    }

    /// The CRC of the input so far.
    #[inline]
    fn current(&self) -> u32 {
        match self.mode {
            Mode::Folding(Packed { spec, acc }) => spec.reduce(acc),
            Mode::Direct(_) => self.state,
        }
    }

    /// Returns the total number of bytes represented by this hash state.
    ///
    /// This includes the length passed to [`Hasher::new_with_initial_len`] and
    /// the lengths of any hash states added with [`Hasher::combine`].
    /// [`Hasher::reset`] sets the length back to zero.
    ///
    /// A state created with [`Hasher::new_with_initial`] starts with a length
    /// of zero because the length of the initial state is not known.
    ///
    /// ```
    /// use crc32fast::Hasher;
    ///
    /// let mut hasher = Hasher::new();
    /// hasher.update(b"hello");
    /// hasher.update(b" world");
    /// assert_eq!(hasher.total_len(), 11);
    /// ```
    #[cfg_attr(not(dev_profile), inline)]
    pub fn total_len(&self) -> u64 {
        self.amount.0
    }

    /// Finalize the hash state and return the computed CRC32 value.
    #[cfg_attr(not(dev_profile), inline)]
    pub fn finalize(self) -> u32 {
        self.current()
    }

    /// Reset the hash state.
    #[cfg_attr(not(dev_profile), inline)]
    pub fn reset(&mut self) {
        *self = Self::with_pick(DEFAULT_INIT_STATE, 0, self.pick);
    }

    /// Combine the hash state with the hash state for the subsequent block of bytes.
    pub fn combine(&mut self, other: &Self) {
        self.amount.0 += other.amount.0;
        self.state = combine::combine(self.current(), other.current(), other.amount.0);
        self.mode = Mode::Direct(EMPTY);
    }
}

impl fmt::Debug for Hasher {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("crc32fast::Hasher").finish()
    }
}

impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl hash::Hasher for Hasher {
    fn write(&mut self, bytes: &[u8]) {
        self.update(bytes)
    }

    fn finish(&self) -> u64 {
        u64::from(self.clone().finalize())
    }
}

#[cfg(test)]
mod test {
    use super::Hasher;

    #[test]
    fn total_len_tracks_resumed_and_combined_blocks() {
        let prefix = b"hello";
        let suffix = b" world";
        let mut hasher = Hasher::new_with_initial_len(super::hash(prefix), prefix.len() as u64);
        assert_eq!(hasher.total_len(), 5);
        hasher.update(b" ");
        assert_eq!(hasher.total_len(), 6);

        let mut remaining = Hasher::new();
        remaining.update(&suffix[1..]);
        hasher.combine(&remaining);
        assert_eq!(hasher.total_len(), 11);
        assert_eq!(hasher.clone().finalize(), super::hash(b"hello world"));
        assert_eq!(remaining.total_len(), 5);

        hasher.reset();
        assert_eq!(hasher.total_len(), 0);
        hasher.update(b"again");
        assert_eq!(hasher.total_len(), 5);
        assert_eq!(hasher.finalize(), super::hash(b"again"));
    }

    #[test]
    fn total_len_for_empty_and_unknown_initial_length() {
        let mut hasher = Hasher::new();
        assert_eq!(hasher.total_len(), 0);
        hasher.update(b"");
        hasher.combine(&Hasher::new());
        assert_eq!(hasher.total_len(), 0);
        assert_eq!(
            Hasher::new_with_initial(super::hash(b"prefix")).total_len(),
            0
        );
        assert_eq!(
            Hasher::new_with_initial_len(0, u64::MAX).total_len(),
            u64::MAX
        );
    }

    /// Every load and store of the accumulator stays within one cache line.
    #[test]
    fn accumulator_is_aligned() {
        let mut hasher = Hasher::new();
        for _ in 0..3 {
            hasher.update(&[1; 256]);
        }
        if let super::Mode::Folding(packed) = &hasher.mode {
            let offset =
                core::ptr::addr_of!(packed.acc) as usize - core::ptr::addr_of!(hasher) as usize;
            assert_eq!(offset, 16);
            assert_eq!(core::mem::size_of_val(&hasher), 32);
            let align = core::mem::align_of::<super::specialized::Acc>();
            assert_eq!(core::mem::align_of_val(&hasher), align);
        }
    }

    /// Short input goes into an accumulator only where it would take longer without one.
    #[test]
    fn short_updates_start_an_accumulator() {
        let folds = |lens: &[usize]| {
            let mut hasher = Hasher::new();
            for &len in lens {
                hasher.update(&[1; 64][..len]);
            }
            matches!(hasher.mode, super::Mode::Folding(_))
        };
        assert!(!folds(&[4, 5]));
        assert!(!folds(&[4, 1, 2, 4, 8, 4, 0]));
        assert!(!folds(&[64, 3]));
        // Where long input folds.
        let kernels = folds(&[64, 64]);
        if kernels {
            assert!(folds(&[4, 5, 5]));
            assert!(folds(&[8, 3, 8]));
            assert!(folds(&[4, 5, 0]));
        }
        // The first input, only where that takes no longer than its CRC.
        let x86 = cfg!(any(target_arch = "x86", target_arch = "x86_64"));
        for len in 0..64 {
            let first = kernels && x86 && matches!(len, 5..=7 | 9..=15);
            assert_eq!(folds(&[len]), first, "{} bytes", len);
        }
    }

    /// A hasher from `new` takes its first input on paths of its own. However it gets to them,
    /// it agrees with the baseline, which has none.
    #[test]
    fn check_new_hasher_against_baseline() {
        let data: Vec<u8> = (0..640u32)
            .map(|i| ((i * 31) >> 2) as u8 ^ i as u8)
            .collect();
        for len in 0..600 {
            for offset in [0, 1, 9] {
                let input = &data[offset..offset + len];
                let mut baseline = Hasher::internal_new_baseline(0, 0);
                baseline.update(input);
                let want = baseline.finalize();
                assert_eq!(super::hash(input), want, "{} bytes from {}", len, offset);

                let mut reset = Hasher::new();
                reset.update(b"some other input, long enough to fold");
                reset.reset();
                reset.update(input);
                assert_eq!(reset.finalize(), want, "{} bytes after a reset", len);

                let (first, second) = input.split_at(len / 3);
                let mut pieces = Hasher::new();
                pieces.update(first);
                pieces.update(second);
                assert_eq!(pieces.clone().finalize(), want, "{} bytes in two", len);
                pieces.reset();
                assert_eq!(pieces.clone().finalize(), 0);

                let mut whole = Hasher::new();
                whole.update(input);
                assert_eq!(whole.clone().finalize(), want, "{} bytes in one", len);
                let mut combined = Hasher::new();
                combined.combine(&whole);
                assert_eq!(combined.clone().finalize(), want, "{} bytes combined", len);
                combined.update(input);
                whole.update(input);
                assert_eq!(combined.finalize(), whole.finalize(), "{} bytes twice", len);
            }
        }
    }

    /// Every way of feeding the input gives the CRC that one call gives, with each kernel this CPU
    /// supports.
    #[test]
    fn check_updates_in_pieces_against_one_call() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let data: Vec<u8> = (0..20_000).map(|_| next() as u8).collect();
        let init = 0x1234_5678;
        let mut hashers = vec![Hasher::internal_new_baseline(init, 0)];
        Hasher::internal_for_each_specialized(init, 0, |hasher| hashers.push(hasher));
        let update_slow = crate::baseline::update_slow;
        for new in hashers {
            // Fixed piece sizes.
            for size in (1..200).chain([255, 256, 257, 1000, 2047, 2048, 2049, 4096, 5000]) {
                let total = (size * 9).min(data.len());
                let mut hasher = new.clone();
                let mut want = init;
                for piece in data[..total].chunks(size) {
                    hasher.update(piece);
                    want = update_slow(want, piece);
                    assert_eq!(hasher.clone().finalize(), want, "size {}", size);
                }
            }
            // Random piece sizes, with a reset and a combine along the way.
            for round in 0..300 {
                let mut hasher = new.clone();
                let limit = [3, 20, 70, 300, 5000][round % 5];
                let (mut done, mut want) = (0, init);
                while done < 6000 {
                    let n = (next() % limit) as usize;
                    hasher.update(&data[done..done + n]);
                    want = update_slow(want, &data[done..done + n]);
                    done += n;
                    if next() % 16 == 0 {
                        assert_eq!(hasher.clone().finalize(), want);
                    }
                }
                assert_eq!(hasher.total_len(), done as u64);
                let mut other = Hasher::new();
                other.update(&data[done..done + 100]);
                other.update(&data[done + 100..done + 333]);
                hasher.combine(&other);
                hasher.update(&data[done + 333..done + 400]);
                want = update_slow(want, &data[done..done + 400]);
                assert_eq!(hasher.clone().finalize(), want);
                hasher.reset();
                hasher.update(&data[..5]);
                hasher.update(&data[5..90]);
                assert_eq!(hasher.finalize(), update_slow(0, &data[..90]));
            }
        }
    }

    quickcheck::quickcheck! {
        fn combine(bytes_1: Vec<u8>, bytes_2: Vec<u8>) -> bool {
            let mut hash_a = Hasher::new();
            hash_a.update(&bytes_1);
            hash_a.update(&bytes_2);
            let mut hash_b = Hasher::new();
            hash_b.update(&bytes_2);
            let mut hash_c = Hasher::new();
            hash_c.update(&bytes_1);
            hash_c.combine(&hash_b);

            hash_a.finalize() == hash_c.finalize()
        }

        fn combine_from_len(bytes_1: Vec<u8>, bytes_2: Vec<u8>) -> bool {
            let mut hash_a = Hasher::new();
            hash_a.update(&bytes_1);

            let mut hash_b = Hasher::new();
            hash_b.update(&bytes_2);

            let mut hash_ab = Hasher::new();
            hash_ab.update(&bytes_1);
            hash_ab.update(&bytes_2);
            let ab = hash_ab.finalize();

            hash_a.combine(&hash_b);
            hash_a.finalize() == ab
        }
    }
}

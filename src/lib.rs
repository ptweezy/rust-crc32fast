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
use core::mem::{size_of, MaybeUninit};

mod baseline;
mod combine;
mod specialized;
mod table;

use specialized::Pick;

/// Computes the CRC32 hash of a byte slice.
///
/// Check out [`Hasher`] for more advanced use-cases.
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
    amount: u64,
    /// The CRC of the input so far, unless `mode` is `Folding`.
    state: u32,
    /// How many more updates run straight to a CRC.
    left: i8,
    /// A byte that is always 0, so that the compiler stores the start of a new `Hasher` in one go.
    _gap: [u8; GAP],
    pick: Pick,
    mode: Mode,
    _align: [specialized::Acc; 0],
}

/// 1, but 0 on Arm, where `Mode` has a tag of its own.
const GAP: usize = !cfg!(target_arch = "aarch64") as usize;

const DEFAULT_INIT_STATE: u32 = 0;

/// The updates of a `Hasher` that run straight to a CRC, before its accumulator starts. Reducing an
/// accumulator takes three multiplies in series, which pay off when more updates follow.
const EAGER: i8 = 4;

/// Whether this build has a kernel that folds. Without one, `mode` stays `Direct`.
const FOLDS: bool = specialized::State::FOLDS;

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
///
/// On Arm, the tag has its own byte. In a loop of updates, the compiler then follows it from one
/// update to the next, and splits the loop by mode.
#[derive(Clone, Copy)]
#[cfg_attr(all(target_arch = "aarch64", fold_kernels), repr(u8))]
#[allow(dead_code)] // nothing reads what an `Empty` holds
enum Mode {
    /// Input runs straight to a CRC, in `state`.
    Direct(Empty),
    /// The accumulator holds the input so far, and `state` is out of date: a hardware kernel has
    /// folded the input into 128 bits, and nothing has reduced them to a CRC.
    Folding(Packed),
    /// No input so far, and the CRC is 0. The first update takes that 0 without a load: the M1 is
    /// slow to load from where the last CRC of the hasher before is about to be stored.
    #[cfg(all(target_arch = "aarch64", fold_kernels))]
    New(Empty),
}

/// What an update of `len` bytes takes off `Hasher::left`: 1, but on Arm nothing for 1, 2, 4, 8 or
/// 16 bytes, which one or two instructions add to a CRC. This takes no branch, which the CPU would
/// guess wrong when lengths vary.
#[inline(always)]
fn counts(len: usize) -> i8 {
    let mixed = len & len.wrapping_sub(1) != 0;
    i8::from(!cfg!(target_arch = "aarch64") | (len > 16) | mixed)
}

/// What the other modes hold in the place of the accumulator.
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct Empty([MaybeUninit<u8>; size_of::<specialized::Acc>()]);

/// No value. Storing it tells the compiler to drop the accumulator from before. The compiler skips
/// that store for a plain constant, but not for one behind a reference.
const EMPTY: &Empty = &Empty([MaybeUninit::uninit(); size_of::<specialized::Acc>()]);

/// Marks the path that calls it as the unlikely one, which the compiler then moves out of the way.
#[cold]
#[inline]
#[allow(dead_code)] // in builds without the fold kernels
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
            amount,
            state: init,
            left: EAGER,
            _gap: [0; GAP],
            pick,
            mode: match init {
                #[cfg(all(target_arch = "aarch64", fold_kernels))]
                0 => Mode::New(*EMPTY),
                _ => Mode::Direct(*EMPTY),
            },
            _align: [],
        }
    }

    /// Process the given byte slice and update the hash state.
    // Always inlined: only then does the compiler see which path a new `Hasher` takes, and keep it
    // out of memory.
    #[cfg_attr(not(dev_profile), inline(always))]
    #[allow(unreachable_code, unused_variables)] // in builds that can't make an `Acc`
    pub fn update(&mut self, buf: &[u8]) {
        self.amount += buf.len() as u64;
        if specialized::NONE {
            self.state = baseline::update_fast_16(self.state, buf);
            return;
        }
        // An accumulator takes input of any length, and stays one. With this first, the compiler
        // keeps it in a register through a loop of updates.
        match &mut self.mode {
            Mode::Folding(packed) => {
                packed.acc = packed.spec.fold(packed.acc, buf);
                return;
            }
            // Otherwise, the compiler can save the last accumulator over the calls below, and keep
            // it on the stack for that. On x86, it doesn't, and this would take one more jump.
            #[cfg(all(target_arch = "aarch64", fold_kernels))]
            Mode::Direct(empty) => *empty = *EMPTY,
            #[cfg(all(target_arch = "aarch64", fold_kernels))]
            Mode::New(_) => {
                self.mode = Mode::Direct(*EMPTY);
                if let Some(spec) = self.pick.kernel() {
                    self.left -= counts(buf.len());
                    self.state = spec.next(0, buf);
                    return;
                }
            }
            #[cfg(not(all(target_arch = "aarch64", fold_kernels)))]
            Mode::Direct(_) => {}
        }
        // Without a call, one byte takes a third of the time.
        if let (true, [byte]) = (FOLDS && !cfg!(target_arch = "aarch64"), buf) {
            unlikely();
            self.state = baseline::one(self.state, *byte);
            return;
        }
        let spec = match self.pick.kernel() {
            Some(spec) => spec,
            None => {
                (self.state, self.pick) = specialized::without_kernel(self.state, buf, self.pick);
                return;
            }
        };
        if FOLDS {
            self.left -= counts(buf.len());
            if self.left < 0 {
                unlikely();
                if let Some(acc) = spec.nothing() {
                    // The mode first, so that the compiler keeps nothing but `self` over the call.
                    self.mode = Mode::Folding(Packed { spec, acc });
                    if let Mode::Folding(packed) = &mut self.mode {
                        packed.acc = spec.start(self.state, buf);
                    }
                    return;
                }
                self.left = 0;
            }
        }
        self.state = spec.next(self.state, buf);
    }

    /// The CRC of the input so far.
    #[inline]
    fn current(&self) -> u32 {
        match self.mode {
            Mode::Folding(Packed { spec, acc }) => {
                unlikely();
                spec.reduce(acc)
            }
            _ => self.state,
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
        self.amount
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
        self.amount += other.amount;
        self.state = combine::combine(self.current(), other.current(), other.amount);
        self.mode = Mode::Direct(*EMPTY);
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

    /// `combine` leaves a hasher that takes its next input as any other: also one that had no
    /// input before, one that already folds, and one after a `reset`.
    #[test]
    fn updates_after_combine() {
        let data: Vec<u8> = (0..700u32).map(|i| ((i * 37) >> 3) as u8).collect();
        for before in 0..=super::EAGER as usize + 2 {
            for len in [0, 1, 4, 5, 8, 16, 17, 32, 64, 100, 300] {
                let mut hasher = Hasher::new();
                for reset in [false, true] {
                    if reset {
                        hasher.reset();
                    }
                    for _ in 0..before {
                        hasher.update(&data[..len]);
                    }
                    let mut other = Hasher::new();
                    other.update(&data[..70]);
                    hasher.combine(&other);
                    hasher.update(&data[100..100 + len]);
                    hasher.update(&data[..9]);

                    let mut input = data[..len].repeat(before);
                    input.extend_from_slice(&data[..70]);
                    input.extend_from_slice(&data[100..100 + len]);
                    input.extend_from_slice(&data[..9]);
                    let mut baseline = Hasher::internal_new_baseline(0, 0);
                    baseline.update(&input);
                    let want = baseline.finalize();
                    let got = hasher.clone().finalize();
                    assert_eq!(got, want, "{} updates of {} bytes", before, len);
                    assert_eq!(hasher.total_len(), input.len() as u64);
                }
            }
        }
    }

    /// Every load and store of the accumulator stays within one cache line.
    #[test]
    fn accumulator_is_aligned() {
        let mut hasher = Hasher::new();
        for _ in 0..=super::EAGER {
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

    /// An accumulator starts after a few updates, however long they are, and stays.
    #[test]
    fn accumulator_starts_after_a_few_updates() {
        let folds = |lens: &[usize]| {
            let mut hasher = Hasher::new();
            for &len in lens {
                hasher.update(&[1; 300][..len]);
            }
            matches!(hasher.mode, super::Mode::Folding(_))
        };
        assert!(!folds(&[300; 4]));
        assert!(!folds(&[7, 300, 17, 64]));
        // Where any input folds.
        if folds(&[300; 5]) {
            assert!(folds(&[7, 300, 17, 64, 5]));
            assert!(folds(&[300, 300, 300, 300, 300, 1, 4, 0]));
            // On Arm, these don't count, however many there are.
            let words = [4, 8, 1, 2, 0, 16, 16, 16, 8, 8];
            assert_eq!(folds(&words), !cfg!(target_arch = "aarch64"));
            assert!(folds(&[3, 4, 3, 1, 3, 2, 3, 4, 3]));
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

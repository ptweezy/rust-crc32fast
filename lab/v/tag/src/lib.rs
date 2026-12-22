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

/// Computes the CRC32 hash of a byte slice.
///
/// Check out [`Hasher`] for more advanced use-cases.
// Small, so that opt-levels 2 and 3 inline it for every caller, with all of `hash_inline`. At the
// others, callers share it.
#[cfg_attr(not(dev_profile), inline)]
pub fn hash(buf: &[u8]) -> u32 {
    hash_inline(buf)
}

#[inline(always)]
fn hash_inline(buf: &[u8]) -> u32 {
    use specialized::{State, Sum};

    if !FOLDS {
        return match State::new() {
            Some(spec) => spec.eager(DEFAULT_INIT_STATE, buf),
            None => baseline::update_fast_16(DEFAULT_INIT_STATE, buf),
        };
    }
    // What a new `Hasher` does with its first input, but never an accumulator: `finalize` is next.
    match State::peek() {
        Some(Some(spec)) => spec.update(Sum::New, buf, false).crc(),
        Some(None) => baseline::update_fast_16(DEFAULT_INIT_STATE, buf),
        None => hash_detecting(DEFAULT_INIT_STATE, buf).0,
    }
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
    spec: Option<specialized::State>,
    /// Whether a long input came. The first one runs straight to a CRC, and the next one gets
    /// folded.
    primed: bool,
    /// Whether each short input after the first one had 0 bytes or a power of two. After any other,
    /// the next short one gets folded.
    words: bool,
    mode: Mode,
    _align: [specialized::Acc; 0],
}

const DEFAULT_INIT_STATE: u32 = 0;

/// Whether this build has a kernel that folds. Without one, `mode` stays `Direct`.
const FOLDS: bool = specialized::State::MIN_FOLD_BYTES != usize::MAX;

/// An accumulator next to a one-byte tag: at its own alignment, `Mode` would take 32 bytes.
#[derive(Clone, Copy)]
#[repr(packed)]
struct Packed {
    /// The kernel that folds. Where this is a byte, it's the tag too: the compiler gives the other
    /// modes values that it can't have. So an update of a hasher that folds tests one byte.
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
    /// No input yet, and `spec` is `None`: `new` and `new_with_initial` leave the CPU's kernel
    /// for the first input to look up. From a state of 0, nothing waits for the CRC of that input,
    /// so the kernel computes it with the least work, not the least time from state to state, or
    /// leaves the input in an accumulator where that adds no work.
    New(Empty),
}

/// The bits for 0 and for the powers of two up to 16: the lengths that take the least time from one
/// CRC to the next. A test of one bit takes less code than `len & (len - 1) == 0`, which the
/// compiler turns into a count of bits.
const POWERS_OF_TWO: u32 = 0x1_0117;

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
        if !FOLDS {
            return Self::detected(init, amount);
        }
        Hasher {
            amount,
            state: init,
            spec: None,
            primed: false,
            words: true,
            mode: Mode::New(EMPTY),
            _align: [],
        }
    }

    /// `new_with_initial_len`, with the CPU's kernel looked up now.
    #[inline]
    fn detected(init: u32, amount: u64) -> Self {
        Self::internal_new_specialized(init, amount)
            .unwrap_or_else(|| Self::internal_new_baseline(init, amount))
    }

    #[doc(hidden)]
    // Internal-only API. Don't use.
    #[inline]
    pub fn internal_new_baseline(init: u32, amount: u64) -> Self {
        Self::with_spec(init, amount, None)
    }

    #[doc(hidden)]
    // Internal-only API. Don't use.
    #[inline]
    pub fn internal_new_specialized(init: u32, amount: u64) -> Option<Self> {
        Some(Self::with_spec(
            init,
            amount,
            Some(specialized::State::new()?),
        ))
    }

    #[doc(hidden)]
    // Internal-only API. Don't use. Calls `f` with a `Hasher` for each SIMD implementation the CPU
    // supports, not just the one `new` picks, so the fuzz target can exercise all of them.
    pub fn internal_for_each_specialized(init: u32, amount: u64, mut f: impl FnMut(Self)) {
        specialized::State::for_each_supported(|spec| f(Self::with_spec(init, amount, Some(spec))));
    }

    /// A `Hasher` that goes on from the CRC `init` with the kernel `spec`, or without one, with
    /// the portable code.
    #[inline]
    fn with_spec(init: u32, amount: u64, spec: Option<specialized::State>) -> Self {
        Hasher {
            amount,
            state: init,
            spec,
            primed: false,
            words: true,
            mode: Mode::Direct(EMPTY),
            _align: [],
        }
    }

    /// Process the given byte slice and update the hash state.
    // Always inlined: only then does the compiler see which path a new `Hasher` takes, and keep it
    // out of memory.
    #[cfg_attr(not(dev_profile), inline(always))]
    pub fn update(&mut self, buf: &[u8]) {
        use specialized::{State, Sum};

        self.amount += buf.len() as u64;
        // An accumulator takes input of any length, and stays one. With this first, the compiler
        // keeps it in a register through a loop of updates.
        if let Mode::Folding(packed) = &mut self.mode {
            let spec = packed.spec;
            if let Sum::Acc(acc) = spec.update(Sum::Acc(packed.acc), buf, true) {
                self.mode = Mode::Folding(Packed { spec, acc });
            }
            return;
        }
        // Moves what follows out of the loop above, where some x86 CPUs lose two cycles to a jump
        // right after a call. On Arm, updates that don't fold would take a jump more, but at
        // level `s` the compiler would keep the accumulator in memory.
        if FOLDS && cfg!(any(not(target_arch = "aarch64"), opt_level_s)) {
            unlikely();
        }
        let spec = if let Some(spec) = self.spec {
            spec
        } else {
            // Once for each hasher, where the CPU has a kernel.
            unlikely();
            if !FOLDS || !matches!(self.mode, Mode::New(_)) {
                // As it was, but this tells the compiler.
                self.mode = Mode::Direct(EMPTY);
                self.state = baseline::update_fast_16(self.state, buf);
                return;
            }
            match State::peek() {
                // A CRC to resume goes on as if `new_with_initial` had looked the kernel up.
                Some(Some(spec)) if self.state != DEFAULT_INIT_STATE => {
                    self.spec = Some(spec);
                    self.mode = Mode::Direct(EMPTY);
                    spec
                }
                peeked => return self.first(buf, peeked),
            }
        };
        if !FOLDS {
            self.state = spec.eager(self.state, buf);
            return;
        }
        if buf.len() < State::MIN_FOLD_BYTES {
            if self.words {
                self.words = POWERS_OF_TWO >> buf.len() & 1 != 0;
                self.mode = Mode::Direct(EMPTY);
                self.state = spec.update(Sum::Crc(self.state), buf, false).crc();
                return;
            }
        } else if !self.primed {
            // One `update` and `finalize` is the common use.
            self.primed = true;
            self.mode = Mode::Direct(EMPTY);
            self.state = spec.eager(self.state, buf);
            return;
        }
        // The accumulator starts here. Nothing reduces it to a CRC until something asks for the
        // CRC: the next input only needs the accumulator.
        match spec.update(Sum::Crc(self.state), buf, true) {
            Sum::Acc(acc) => self.mode = Mode::Folding(Packed { spec, acc }),
            // The CPU can't fold.
            sum => self.state = sum.crc(),
        }
    }

    /// `update` for a hasher in `Mode::New`, given what `State::peek` returned: a kernel only from
    /// a state of 0.
    #[inline(always)]
    fn first(&mut self, buf: &[u8], peeked: Option<Option<specialized::State>>) {
        use specialized::{State, Sum};

        let short = buf.len() < State::MIN_FOLD_BYTES;
        self.state = match peeked {
            Some(Some(spec)) => {
                self.spec = Some(spec);
                // `primed` gets a constant on each path. That takes fewer instructions than
                // `!short`, and the compiler doesn't join the ends of the paths by a chain of
                // jumps.
                if !short {
                    // On x86, a jump costs a short slice from a list more than a long one.
                    if cfg!(not(target_arch = "aarch64")) {
                        unlikely();
                    }
                    self.primed = true;
                    self.mode = Mode::Direct(EMPTY);
                    self.state = spec.update(Sum::New, buf, false).crc();
                    return;
                }
                self.primed = false;
                match spec.update(Sum::New, buf, true) {
                    Sum::Acc(acc) => {
                        // The one store of `mode` on this path: with another one just before, a
                        // Zen 3 may take the wrong one for the next load of it, 20 ns lost.
                        self.mode = Mode::Folding(Packed { spec, acc });
                        return;
                    }
                    sum => {
                        self.mode = Mode::Direct(EMPTY);
                        sum.crc()
                    }
                }
            }
            Some(None) => {
                self.mode = Mode::Direct(EMPTY);
                baseline::update_fast_16(self.state, buf)
            }
            None => {
                self.primed = !short;
                self.mode = Mode::Direct(EMPTY);
                let (crc, spec) = hash_detecting(self.state, buf);
                self.spec = spec;
                crc
            }
        };
    }

    /// The CRC of the input so far.
    #[inline]
    fn current(&self) -> u32 {
        match self.mode {
            Mode::Folding(Packed { spec, acc }) => {
                spec.update(specialized::Sum::Acc(acc), &[], false).crc()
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
        self.state = 0;
        self.amount = 0;
        self.primed = false;
        self.words = true;
        match self.spec {
            // The next input starts a new CRC, and looks the kernel up again.
            Some(_) if FOLDS => {
                self.spec = None;
                self.mode = Mode::New(EMPTY);
            }
            Some(_) => self.mode = Mode::Direct(EMPTY),
            None => {
                if !matches!(self.mode, Mode::New(_)) {
                    self.mode = Mode::Direct(EMPTY);
                }
            }
        }
    }

    /// Combine the hash state with the hash state for the subsequent block of bytes.
    pub fn combine(&mut self, other: &Self) {
        self.amount += other.amount;
        self.state = combine::combine(self.current(), other.current(), other.amount);
        match self.mode {
            Mode::Folding(_) => {
                self.primed = true;
                self.mode = Mode::Direct(EMPTY);
            }
            // `state` is no longer that of a new CRC.
            Mode::New(_) => {
                self.spec = specialized::State::new();
                self.mode = Mode::Direct(EMPTY);
            }
            _ => {}
        }
    }
}

/// The CRC of `buf` after `init`, for the first input that a process hashes, and the kernel it
/// found. Detecting the CPU's kernel takes a call, which `Hasher::update` leaves to this function:
/// a path that makes a call and goes on would have every path of the code around it save
/// registers.
#[cold]
#[inline(never)]
fn hash_detecting(init: u32, buf: &[u8]) -> (u32, Option<specialized::State>) {
    let mut hasher = Hasher::detected(init, 0);
    hasher.update(buf);
    (hasher.clone().finalize(), hasher.spec)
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

    /// Every way of feeding the input gives the CRC that one call gives.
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
        let hashers: [fn() -> Option<Hasher>; 2] = [
            || Hasher::internal_new_specialized(0x1234_5678, 0),
            || Some(Hasher::internal_new_baseline(0x1234_5678, 0)),
        ];
        for new in hashers {
            let one_call = |bytes: &[u8]| crate::baseline::update_slow(0x1234_5678, bytes);
            // Fixed piece sizes.
            for size in (1..200).chain([255, 256, 257, 1000, 2047, 2048, 2049, 4096, 5000]) {
                let total = (size * 9).min(data.len());
                let mut hasher = match new() {
                    Some(hasher) => hasher,
                    None => continue,
                };
                let mut done = 0;
                for piece in data[..total].chunks(size) {
                    hasher.update(piece);
                    done += piece.len();
                    assert_eq!(
                        hasher.clone().finalize(),
                        one_call(&data[..done]),
                        "size {}",
                        size
                    );
                }
            }
            // Random piece sizes, with a reset and a combine along the way.
            for round in 0..300 {
                let mut hasher = match new() {
                    Some(hasher) => hasher,
                    None => continue,
                };
                let limit = [3, 20, 70, 300, 5000][round % 5];
                let mut done = 0;
                while done < 6000 {
                    let n = (next() % limit) as usize;
                    hasher.update(&data[done..done + n]);
                    done += n;
                    if next() % 16 == 0 {
                        assert_eq!(hasher.clone().finalize(), one_call(&data[..done]));
                    }
                }
                assert_eq!(hasher.total_len(), done as u64);
                let mut other = Hasher::new();
                other.update(&data[done..done + 100]);
                other.update(&data[done + 100..done + 333]);
                hasher.combine(&other);
                hasher.update(&data[done + 333..done + 400]);
                assert_eq!(hasher.clone().finalize(), one_call(&data[..done + 400]));
                hasher.reset();
                hasher.update(&data[..5]);
                hasher.update(&data[5..90]);
                assert_eq!(
                    hasher.finalize(),
                    crate::baseline::update_slow(0, &data[..90])
                );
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

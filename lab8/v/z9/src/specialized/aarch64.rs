use core::arch::aarch64 as arch;

use super::Sum;

/// The kernels in safe code: from a CRC to a CRC, and into an accumulator. They need a toolchain
/// on which intrinsics are safe to call.
#[cfg(all(
    safe_arch_intrinsics,
    target_feature = "neon",
    target_endian = "little"
))]
mod fold;

/// Input that the kernel has folded into 128 bits and not reduced to a CRC. Only `State::update`
/// makes one, on a CPU where it found `PMULL`, and takes it back to fold more input into or to
/// reduce.
#[cfg(all(
    safe_arch_intrinsics,
    target_feature = "neon",
    target_endian = "little"
))]
#[derive(Clone, Copy)]
pub struct Acc(arch::uint64x2_t);

/// Without the fold kernel, nothing makes an accumulator.
#[cfg(not(all(
    safe_arch_intrinsics,
    target_feature = "neon",
    target_endian = "little"
)))]
#[derive(Clone, Copy)]
pub enum Acc {}

/// Which kernels the CPU has the instructions for. The values are the codes of `CACHE`.
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum Kind {
    /// Nothing has looked it up yet.
    Unknown = 0,
    /// The CPU has no kernel.
    Portable = 1,
    /// `crc` alone.
    Crc = 2,
    /// `crc`, and `aes` with its `PMULL`.
    Pmull = 3,
}

impl Kind {
    /// Decodes what `CACHE` holds. The compiler makes one instruction of this, as each value of two
    /// bits is a kind.
    #[cfg(feature = "std")]
    #[inline]
    fn decode(code: u8) -> Kind {
        match code % 4 {
            1 => Kind::Portable,
            2 => Kind::Crc,
            3 => Kind::Pmull,
            _ => Kind::Unknown,
        }
    }
}

#[derive(Clone, Copy)]
pub struct State {
    kind: Kind,
}

#[cfg(feature = "std")]
use core::sync::atomic::{AtomicU8, Ordering};

/// What `State::detect` found: a `Kind`. Racing threads store the same value, so relaxed ordering is
/// enough.
#[cfg(feature = "std")]
static CACHE: AtomicU8 = AtomicU8::new(0);

/// Whether the target promises every feature that `State` checks. If so, it checks none, and its
/// functions can hold the kernels.
#[allow(dead_code)] // without `std` and the fold kernel
const STATIC: bool = cfg!(all(target_feature = "crc", target_feature = "aes"));

/// The functions that `State::step` is the body of: those that callers inline, `eager` and
/// `first_short`.
const CALLER: u8 = 0;
const EAGER: u8 = 1;
#[allow(dead_code)] // `first_short` isn't always there
const FIRST: u8 = 2;

impl State {
    /// The least input that counts as long: more than a vector. Up to there, `crc32x` is as fast.
    /// Without the fold kernel, a `Hasher` folds none.
    pub const MIN_FOLD_BYTES: usize = if cfg!(all(
        safe_arch_intrinsics,
        target_feature = "neon",
        target_endian = "little"
    )) {
        17
    } else {
        usize::MAX
    };

    /// The kernel for this CPU, if any.
    #[inline]
    pub fn new() -> Option<Self> {
        let kind = Self::peek();
        #[cfg(feature = "std")]
        if kind == Kind::Unknown {
            return Self::from_kind(Self::detect());
        }
        Self::from_kind(kind)
    }

    #[cfg(feature = "std")]
    #[cold]
    fn detect() -> Kind {
        let kind = if !std::arch::is_aarch64_feature_detected!("crc") {
            Kind::Portable
        } else if std::arch::is_aarch64_feature_detected!("aes") {
            Kind::Pmull
        } else {
            Kind::Crc
        };
        CACHE.store(kind as u8, Ordering::Relaxed);
        kind
    }

    /// What `new` returns, if this process has detected it before, without stopping to detect:
    /// that takes a call, and code that makes a call saves registers for it on every path.
    #[inline]
    pub(super) fn peek() -> Kind {
        if STATIC {
            return Kind::Pmull;
        }
        #[cfg(feature = "std")]
        return Kind::decode(CACHE.load(Ordering::Relaxed));
        #[cfg(not(feature = "std"))]
        if cfg!(target_feature = "crc") {
            Kind::Crc
        } else {
            Kind::Portable
        }
    }

    /// The `State` of `kind`, if it is a kernel's. The caller has it from `peek` or `kind`.
    #[inline]
    pub(super) fn from_kind(kind: Kind) -> Option<Self> {
        if kind as u8 <= Kind::Portable as u8 {
            return None;
        }
        // SAFETY: So the CPU supports the instructions of the `Kind`.
        Some(Self { kind })
    }

    #[inline]
    pub(super) fn kind(self) -> Kind {
        self.kind
    }

    /// Calls `f` with a `State` for every kernel the CPU supports, for tests and the fuzz target.
    /// There is one: it picks between the `crc32` chains and `PMULL` by length, so inputs of
    /// different lengths reach both.
    pub fn for_each_supported(f: impl FnMut(Self)) {
        Self::new().into_iter().for_each(f);
    }

    /// The CRC after `crc` of `buf`.
    ///
    /// This and the next four are always inline: they only pick between functions that every caller
    /// shares, and the accumulator goes in and out by value. A pointer into a `Hasher` would keep the
    /// whole `Hasher` in memory, and a vector passes in a register.
    #[inline(always)]
    pub fn next(self, crc: u32, buf: &[u8]) -> u32 {
        Self::step::<CALLER>(Sum::Crc(crc), buf, false).crc()
    }

    /// `next` from 0. Nothing waits for the CRC of what comes first, so this takes the least work,
    /// not the least time from one CRC to the next.
    #[inline(always)]
    pub fn first(self, buf: &[u8]) -> u32 {
        Self::step::<CALLER>(Sum::New, buf, false).crc()
    }

    /// Starts an accumulator from the CRC `crc`, and adds `buf`. Only where `nothing` returns one.
    #[inline(always)]
    pub fn start(self, crc: u32, buf: &[u8]) -> Acc {
        Self::step::<CALLER>(Sum::Crc(crc), buf, true).acc()
    }

    /// An accumulator that holds nothing, to put one in the place of. `None` without `PMULL`.
    #[inline(always)]
    pub fn nothing(self) -> Option<Acc> {
        if !cfg!(target_feature = "aes") && !matches!(self.kind, Kind::Pmull) {
            return None;
        }
        Some(Self::step::<CALLER>(Sum::New, &[], true).acc())
    }

    /// The accumulator `acc` with `buf` added.
    #[inline(always)]
    pub fn fold(self, acc: Acc, buf: &[u8]) -> Acc {
        Self::step::<CALLER>(Sum::Acc(acc), buf, true).acc()
    }

    /// The CRC of what `acc` holds.
    #[inline(always)]
    pub fn reduce(self, acc: Acc) -> u32 {
        Self::step::<CALLER>(Sum::Acc(acc), &[], false).crc()
    }

    /// `next` in a function of its own.
    ///
    /// Checking `aes` here rather than taking a `State` leaves the arguments where the kernels want
    /// them. The short inputs go to their kernels from here, too: where the target lacks `aes`,
    /// `calculate_pmull` can't be inlined into this function, and a second call through it costs
    /// them 20-30%.
    fn eager(state: u32, buf: &[u8]) -> u32 {
        Self::step::<EAGER>(Sum::Crc(state), buf, false).crc()
    }

    /// `first` for up to `fold::ONCE_MAX` bytes of input, in a function of its own, as `eager` is,
    /// and with its parameters, so that a caller can pick between the two.
    ///
    /// Only where the target has the kernels' features, so that this function can hold them.
    /// Elsewhere it could only jump to them, which its callers do themselves.
    #[cfg(all(
        safe_arch_intrinsics,
        target_feature = "neon",
        target_feature = "crc",
        target_feature = "aes",
        target_endian = "little"
    ))]
    fn first_short(_state: u32, buf: &[u8]) -> u32 {
        Self::step::<FIRST>(Sum::New, buf, false).crc()
    }

    /// The body of the functions that `FOR` names. Only for callers with a `State`, and with `fold`
    /// only from one with `PMULL`. Where the target has the kernels' features, only `eager` calls
    /// those that go from a CRC to a CRC, except for `fold::few`, so that the compiler inlines them
    /// into it. The others call `eager` for them. Elsewhere, `first` calls `calculate_pmull`, too.
    #[inline(always)]
    fn step<const FOR: u8>(sum: Sum, buf: &[u8], fold: bool) -> Sum {
        // SAFETY: Calling a `#[target_feature]` function is only unsafe because the CPU might lack
        // that feature. A `State` only exists for a CPU with the `crc` feature, and
        // `calculate_pmull` (which also needs `aes`, for `PMULL`) is only called once `has_pmull`
        // found that too. So are the kernels of `fold` that need `aes`: straight after `has_pmull`,
        // from `start`, or with an `Acc`, which only comes from there. `fold::few`, `dozens` and
        // `tiny` need only `crc`.
        unsafe {
            #[cfg(all(
                safe_arch_intrinsics,
                target_feature = "neon",
                target_endian = "little"
            ))]
            let state = match sum {
                Sum::Acc(acc) => {
                    return if fold {
                        Sum::Acc(Acc(fold::fold_into(acc.0, buf)))
                    } else {
                        Sum::Crc(fold::finish(acc.0))
                    };
                }
                Sum::Crc(state) if fold => return Sum::Acc(Acc(fold::fold_from(state, buf))),
                Sum::New if fold => return Sum::Acc(Acc(fold::nothing())),
                Sum::Crc(state) => {
                    if FOR == CALLER && buf.len() < Self::MIN_FOLD_BYTES {
                        return Sum::Crc(fold::few(state, buf));
                    }
                    if FOR == EAGER {
                        if buf.len() > 16 && buf.len() <= fold::ONCE_MAX && has_pmull() {
                            return Sum::Crc(fold::once_from(state, buf));
                        }
                        if buf.len() < MIN_PMULL_BYTES {
                            return Sum::Crc(fold::dozens(state, buf));
                        }
                    }
                    state
                }
                #[cfg(all(target_feature = "crc", target_feature = "aes"))]
                Sum::New if FOR != FIRST => {
                    // Only `first` gets here, but if this said so, dead calls in the others would
                    // keep the compiler from inlining `once` into `first_short`.
                    //
                    // Two jumps with the same arguments. The first is the fall-through: a branch
                    // taken costs short input the most.
                    if buf.len() <= fold::ONCE_MAX {
                        return Sum::Crc(Self::first_short(0, buf));
                    }
                    return Sum::Crc(Self::eager(0, buf));
                }
                Sum::New => {
                    // `once` takes up to a vector only where it's static.
                    if !STATIC && buf.len() <= 16 {
                        return Sum::Crc(fold::tiny(buf));
                    }
                    // Where it's static, only `first_short` gets here, and `once` tests for more.
                    if STATIC || buf.len() <= fold::ONCE_MAX {
                        if has_pmull() {
                            return Sum::Crc(fold::once(buf));
                        }
                    } else if !STATIC && has_pmull() {
                        return Sum::Crc(calculate_pmull(0, buf));
                    }
                    0
                }
            };
            #[cfg(not(all(
                safe_arch_intrinsics,
                target_feature = "neon",
                target_endian = "little"
            )))]
            let state = match (sum, fold) {
                (Sum::Crc(state), _) => state,
                (Sum::New, _) => 0,
                (Sum::Acc(acc), _) => match acc {},
            };
            if FOR != EAGER {
                return Sum::Crc(Self::eager(state, buf));
            }
            #[cfg(all(target_feature = "neon", target_endian = "little"))]
            {
                // Opt-level `z` keeps the order of the branches, and one that's taken costs short
                // input a cycle.
                if cfg!(opt_level_z) && buf.len() < MIN_PMULL_BYTES {
                    return Sum::Crc(calculate(state, buf));
                }
                // Unoptimized, each vector takes several calls, so the chains are always faster.
                if !cfg!(opt_level_0) && buf.len() >= MIN_PMULL_BYTES && has_pmull() {
                    return Sum::Crc(calculate_pmull(state, buf));
                }
            }
            Sum::Crc(calculate(state, buf))
        }
    }
}

// The `PMULL` kernel, and everything only it uses, is compiled only with `neon` on little-endian
// targets. Its `aes` feature enables `neon` too, which the soft-float targets refuse: their ABI
// passes floats and vectors in integer registers, which `neon` code would not
// (rust-lang/rust#134375). On `aarch64_be`, reinterpreting loaded bytes as `u64` lanes byte-swaps
// each lane and reinterpreting a `p128` product as `u64` lanes swaps the two halves, whereas the
// kernel assumes little-endian layout for both. The `crc32` chains read via `u64::from_le_bytes`
// and are endian-neutral.

/// Whether the CPU has `PMULL` (part of the `aes` feature), for a caller that holds a `State`:
/// `State::new` has filled `CACHE` by then.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
#[inline]
fn has_pmull() -> bool {
    #[cfg(feature = "std")]
    {
        cfg!(target_feature = "aes") || CACHE.load(Ordering::Relaxed) >= 3
    }
    #[cfg(not(feature = "std"))]
    {
        cfg!(target_feature = "aes")
    }
}

// Bytes per stream in the 3-way loops. Merging the streams appends zero bytes to the earlier CRC
// states, which for a fixed length is a multiplication by a constant: four lookups in a table built
// at compile time. Shorter blocks would help cores with a slow `crc32x` (Apple M1), but cost a
// little on cores where one chain already keeps up (Neoverse N2), so the 3-way loop starts at
// 3 * SHORT = 1.5 KiB, as before.
const LONG: usize = 32768;
const SHORT: usize = 512;

// The 3-way loop advances each chain four words (32 bytes) at a time, so blocks leave no remainder.
const _: () = assert!(LONG % 32 == 0 && SHORT % 32 == 0);

static LONG_SHIFT: [[u32; 256]; 4] = crate::combine::shift_table(LONG as u64);
static SHORT_SHIFT: [[u32; 256]; 4] = crate::combine::shift_table(SHORT as u64);

/// Reads the `i`-th 8-byte word of `b` as a little-endian `u64`, the byte order `crc32x` expects.
#[inline(always)]
fn quad(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap())
}

// target_feature is necessary to allow rustc to inline the crc32* wrappers
//
// `#[inline]` keeps this a function of this crate alone, with `State::eager` as its one caller,
// which it is then inlined into where the target has `crc`. Without it, `State::step`, which
// other crates inline, would make it a function that they share. The functions it calls have
// `#[inline]` for the same reason: shared ones would stay calls.
#[inline]
#[target_feature(enable = "crc")]
unsafe fn calculate(crc: u32, mut data: &[u8]) -> u32 {
    // At opt-levels 0 and `z`, a slice's methods and iterators are calls, so the code below takes
    // longer to find the words than to checksum them. A slice pattern isn't a call. For long input
    // at `z`, three chains are faster all the same.
    if cfg!(opt_level_0) || cfg!(opt_level_z) && data.len() < 3 * SHORT {
        let mut state = !crc;
        while let &[a, b, c, d, e, f, g, h, ref rest @ ..] = data {
            let low = a as u32 | (b as u32) << 8 | (c as u32) << 16 | (d as u32) << 24;
            let high = e as u32 | (f as u32) << 8 | (g as u32) << 16 | (h as u32) << 24;
            state = arch::__crc32d(state, low as u64 | (high as u64) << 32);
            data = rest;
        }
        if let &[a, b, c, d, ref rest @ ..] = data {
            let word = a as u32 | (b as u32) << 8 | (c as u32) << 16 | (d as u32) << 24;
            state = arch::__crc32w(state, word);
            data = rest;
        }
        while let &[byte, ref rest @ ..] = data {
            state = arch::__crc32b(state, byte);
            data = rest;
        }
        return !state;
    }

    // Split the input into unaligned leading bytes, 8-byte-aligned words, and trailing bytes.
    let head = data.as_ptr().align_offset(8).min(data.len());
    let (pre_quad, rest) = data.split_at(head);
    let (mut quads, post_quad) = rest.split_at(rest.len() / 8 * 8);

    // Unaligned leading bytes, then switch to the internal (bit-inverted) state.
    let mut c0 = !crc_bytes(crc, pre_quad);

    // A single `crc32d` chain is latency-bound: each instruction depends on the previous result.
    // While enough words remain, advance three independent chains over three consecutive blocks of
    // `n` bytes. B and C start from a zero state, so appending them to A is linear: shift A's state
    // past B's bytes and XOR in B's state, then the same for C.
    for &(n, shift) in &[(LONG, &LONG_SHIFT), (SHORT, &SHORT_SHIFT)] {
        while quads.len() >= 3 * n {
            let (a, rest) = quads.split_at(n);
            let (b, rest) = rest.split_at(n);
            let (c, rest) = rest.split_at(n);
            quads = rest;

            let mut c1 = 0;
            let mut c2 = 0;
            for ((qa, qb), qc) in a
                .chunks_exact(32)
                .zip(b.chunks_exact(32))
                .zip(c.chunks_exact(32))
            {
                for k in 0..4 {
                    c0 = arch::__crc32d(c0, quad(qa, k));
                    c1 = arch::__crc32d(c1, quad(qb, k));
                    c2 = arch::__crc32d(c2, quad(qc, k));
                }
            }
            c0 = crate::combine::shift(shift, c0) ^ c1;
            c0 = crate::combine::shift(shift, c0) ^ c2;
        }
    }

    // Remaining words, then unaligned trailing bytes.
    let r = crc_quads(!c0, quads);
    crc_bytes(r, post_quad)
}

/// CRCs a byte slice whose length is a multiple of 8, a word at a time.
#[inline]
#[target_feature(enable = "crc")]
unsafe fn crc_quads(crc: u32, quads: &[u8]) -> u32 {
    let mut c = !crc;

    // unrolling increases performance by a lot
    let mut quad_iter = quads.chunks_exact(64);
    for chunk in &mut quad_iter {
        c = arch::__crc32d(c, quad(chunk, 0));
        c = arch::__crc32d(c, quad(chunk, 1));
        c = arch::__crc32d(c, quad(chunk, 2));
        c = arch::__crc32d(c, quad(chunk, 3));
        c = arch::__crc32d(c, quad(chunk, 4));
        c = arch::__crc32d(c, quad(chunk, 5));
        c = arch::__crc32d(c, quad(chunk, 6));
        c = arch::__crc32d(c, quad(chunk, 7));
    }
    c = quad_iter
        .remainder()
        .chunks_exact(8)
        .fold(c, |acc, q| arch::__crc32d(acc, quad(q, 0)));

    !c
}

#[inline]
#[target_feature(enable = "crc")]
unsafe fn crc_bytes(crc: u32, bytes: &[u8]) -> u32 {
    let c = bytes.iter().fold(!crc, |acc, &b| arch::__crc32b(acc, b));
    !c
}

#[cfg(all(target_feature = "neon", target_endian = "little"))]
use crate::combine::fold_keys;

#[cfg(all(target_feature = "neon", target_endian = "little"))]
const FOLD_128: [u64; 2] = fold_keys(128);
#[cfg(all(target_feature = "neon", target_endian = "little"))]
const FOLD_256: [u64; 2] = fold_keys(256);
#[cfg(all(target_feature = "neon", target_endian = "little"))]
const FOLD_512: [u64; 2] = fold_keys(512);
#[cfg(all(target_feature = "neon", target_endian = "little"))]
const FOLD_1024: [u64; 2] = fold_keys(1024);
#[cfg(all(target_feature = "neon", target_endian = "little"))]
const FOLD_2048: [u64; 2] = fold_keys(2048);

/// The least input that `calculate_pmull` takes: below this, the `crc32` chains are faster than its
/// kernels. Opt-level `z` leaves out the kernel for the shortest input, and when the next one pays
/// depends on the chains: Apple's CPUs take three cycles for each `crc32x` of a chain, Arm's
/// Neoverse take one.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
const MIN_PMULL_BYTES: usize = if !cfg!(opt_level_z) {
    64
} else if cfg!(target_vendor = "apple") {
    128
} else {
    384
};

/// The CRC after `crc` of `data`, which holds at least `MIN_PMULL_BYTES`, by folding. Where `fold`
/// isn't built, it takes as many 128-bit streams as pay for their setup and collapse at this
/// length: each fold of a stream waits for the last, so more streams keep more `PMULL`s in flight.
/// Their crossovers are an Apple M4's.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
// At level 0, nothing calls this, but `inline(never)` would compile it all the same.
#[cfg_attr(
    any(opt_level_0, all(target_feature = "crc", target_feature = "aes")),
    inline
)]
#[cfg_attr(
    not(any(opt_level_0, all(target_feature = "crc", target_feature = "aes"))),
    inline(never)
)]
#[target_feature(enable = "crc", enable = "aes")]
unsafe fn calculate_pmull(crc: u32, data: &[u8]) -> u32 {
    debug_assert!(data.len() >= MIN_PMULL_BYTES);
    // `crc32x` takes the first bytes while the kernel's multiplies run. That's slower on Apple's
    // CPUs, which have more multipliers: their targets skip it, and the shorter chain below 304
    // bytes keeps the loss small in a Linux build that runs on one. The shortest input takes one
    // test here.
    #[cfg(safe_arch_intrinsics)]
    let (crc, data) = if data.len() < 240 || fold::APPLE {
        (crc, data)
    } else if data.len() < 304 {
        fold::by_words::<48>(crc, data)
    } else if data.len() < fold::STREAMS_MAX {
        fold::by_words::<64>(crc, data)
    } else {
        (crc, data)
    };
    // The kernels of `fold`, where it's built.
    #[cfg(safe_arch_intrinsics)]
    return if data.len() <= fold::NEAR {
        fold::crc_near(crc, data)
    } else if data.len() < fold::MID_MAX {
        fold::crc_mid(crc, data)
    } else if data.len() < fold::STREAMS_MAX {
        fold::crc_streams(crc, data)
    } else {
        fold::crc_far(crc, data)
    };
    #[cfg(not(safe_arch_intrinsics))]
    match data.len() {
        0..=255 if !cfg!(opt_level_z) => fold_streams::<4>(crc, data, FOLD_512),
        0..=4095 => fold_streams::<8>(crc, data, FOLD_1024),
        _ => fold_streams::<16>(crc, data, FOLD_2048),
    }
}

/// `N` streams of 16 bytes each are folded forward by `16 * N` bytes (`k`) with carry-less
/// multiplies until fewer than that remain, then halved (each fold of a half into the other a
/// level of latency, not a fold of every stream in turn) down to one, absorbing what remains of
/// the input on the way. What is left is 16 bytes whose CRC (from a zero state), followed by the
/// last 0 to 15 bytes, is the CRC of the whole. `data` holds at least `16 * N` bytes, and `N` is
/// 4, 8 or 16.
#[cfg(all(
    not(safe_arch_intrinsics),
    target_feature = "neon",
    target_endian = "little"
))]
#[target_feature(enable = "crc", enable = "aes")]
#[inline]
unsafe fn fold_streams<const N: usize>(crc: u32, mut data: &[u8], k: [u64; 2]) -> u32 {
    let mut v = [arch::vdupq_n_u64(0); N];
    if cfg!(any(opt_level_s, opt_level_z)) {
        // These levels don't unroll the loop below, which would then fill `v` in memory.
        each!(i in 0..16 {
            if i < N {
                v[i] = load(&mut data);
            }
        });
    } else {
        for x in v.iter_mut() {
            *x = load(&mut data);
        }
    }
    // The CRC state (inverted, the internal form) goes into the first 4 bytes.
    v[0] = arch::veorq_u64(
        v[0],
        arch::vsetq_lane_u64::<0>(!crc as u64, arch::vdupq_n_u64(0)),
    );

    let k = keys(k);
    while data.len() >= 16 * N {
        each!(i in 0..16 {
            if i < N {
                v[i] = fold(v[i], load(&mut data), k);
            }
        });
    }

    // Fewer than `16 * N` bytes remain. Halve `2h` streams to `h` by folding each of the first
    // half `h` blocks forward into its partner, then let the `h` take `16 * h` more bytes if
    // there are that many: fewer than `16 * h` remain after each level. The levels are written
    // out: as a loop, the streams no longer stay in registers.
    macro_rules! halve {
        ($h:expr, $keys:expr) => {
            if N >= 2 * $h {
                let k = keys($keys);
                each!(i in 0..8 {
                    if i < $h {
                        v[i] = fold(v[i], v[i + $h], k);
                    }
                });
                if data.len() >= 16 * $h {
                    each!(i in 0..8 {
                        if i < $h {
                            v[i] = fold(v[i], load(&mut data), k);
                        }
                    });
                }
            }
        };
    }
    halve!(8, FOLD_1024);
    halve!(4, FOLD_512);
    halve!(2, FOLD_256);
    halve!(1, FOLD_128);

    let c = arch::__crc32d(0, arch::vgetq_lane_u64::<0>(v[0]));
    let c = arch::__crc32d(c, arch::vgetq_lane_u64::<1>(v[0]));
    !crc_tail(c, data)
}

/// Advances the internal (inverted) state `c` over the last 0 to 15 bytes: at most one each of
/// `crc32x`, `crc32w`, `crc32h` and `crc32b`, rather than a `crc32b` for each.
#[cfg(all(
    not(safe_arch_intrinsics),
    target_feature = "neon",
    target_endian = "little"
))]
#[target_feature(enable = "crc")]
#[inline]
unsafe fn crc_tail(mut c: u32, mut data: &[u8]) -> u32 {
    // Often there's none: without this, the 4-stream kernel runs 64 bytes 28% slower.
    if data.is_empty() {
        return c;
    }
    // No slicing: at opt-level `z`, that's a call, and the last bytes would take 4-6 ns longer.
    if let Some((x, rest)) = data.split_first_chunk() {
        c = arch::__crc32d(c, u64::from_le_bytes(*x));
        data = rest;
    }
    if let Some((x, rest)) = data.split_first_chunk() {
        c = arch::__crc32w(c, u32::from_le_bytes(*x));
        data = rest;
    }
    if let Some((x, rest)) = data.split_first_chunk() {
        c = arch::__crc32h(c, u16::from_le_bytes(*x));
        data = rest;
    }
    if let Some(&b) = data.first() {
        c = arch::__crc32b(c, b);
    }
    c
}

/// The two fold constants as a vector, low lane first.
#[cfg(all(
    not(safe_arch_intrinsics),
    target_feature = "neon",
    target_endian = "little"
))]
#[inline(always)]
unsafe fn keys(k: [u64; 2]) -> arch::uint64x2_t {
    arch::vld1q_u64(k.as_ptr())
}

/// Folds `a` forward by the distance `k` is for and adds it to `b`: `a.lo * k.lo + a.hi * k.hi +
/// b`, carry-less.
#[cfg(all(
    not(safe_arch_intrinsics),
    target_feature = "neon",
    target_endian = "little"
))]
#[target_feature(enable = "aes")]
#[inline]
unsafe fn fold(a: arch::uint64x2_t, b: arch::uint64x2_t, k: arch::uint64x2_t) -> arch::uint64x2_t {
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

/// Loads the next 16 bytes of `a`, little-endian lanes, and advances `a` past them.
#[cfg(all(
    not(safe_arch_intrinsics),
    target_feature = "neon",
    target_endian = "little"
))]
#[inline(always)]
unsafe fn load(a: &mut &[u8]) -> arch::uint64x2_t {
    // Indexing `a[..16]` first makes a miscounted length panic instead of reading out of bounds;
    // the callers' loop conditions imply it, so the check compiles away.
    let r = arch::vreinterpretq_u64_u8(arch::vld1q_u8(a[..16].as_ptr()));
    // At opt-level `z`, slicing is a call.
    *a = if cfg!(opt_level_z) {
        a.get(16..).unwrap()
    } else {
        &a[16..]
    };
    r
}

#[cfg(test)]
mod test {
    /// `update` gives, for input in three pieces after a CRC, the CRC of the whole, whether or
    /// not it folds them.
    #[test]
    fn check_fold_against_baseline() {
        use super::Sum;
        let state = super::State::new().expect("not supported");
        let data: Vec<u8> = (0..14000u32)
            .map(|i| ((i * i) >> 5) as u8 ^ i as u8)
            .collect();
        let firsts = (0..56).chain([127, 128, 255, 256, 300, 4096, 4300]);
        for first in firsts {
            let seconds = (0..300)
                .chain((300..600).step_by(7))
                .chain([1000, 4095, 4096, 4097, 4111, 4223, 4224, 4351, 4352, 5000]);
            for second in seconds {
                for third in [0, 5, 16, 17, 33, 280] {
                    let crc = 0x1234_5678 ^ (first as u32).wrapping_mul(0x0101_0101);
                    let whole = &data[first % 5..][..first + second + third];
                    let (a, rest) = whole.split_at(first);
                    let (b, c) = rest.split_at(second);
                    let sum = state.update(Sum::Crc(crc), a, true);
                    let sum = state.update(state.update(sum, b, true), c, true);
                    let got = state.update(sum, &[], false).crc();
                    assert_eq!(
                        got,
                        crate::baseline::update_slow(crc, whole),
                        "{} then {} then {} bytes",
                        first,
                        second,
                        third
                    );
                }
            }
        }
    }

    /// `update` and `eager` give the CRC of a `Hasher`'s first input, new or from a CRC, at each
    /// length that `once` takes and a few past them, wherever the input starts.
    #[test]
    fn check_once_against_baseline() {
        use super::Sum;
        let state = super::State::new().expect("not supported");
        let data: Vec<u8> = (0..200u32)
            .map(|i| ((i * i) >> 3) as u8 ^ i as u8)
            .collect();
        for len in 0..150 {
            for offset in 0..33 {
                let input = &data[offset..offset + len];
                let want = crate::baseline::update_slow(0, input);
                let got = state.update(Sum::New, input, false).crc();
                assert_eq!(got, want, "{} bytes from {}", len, offset);
                for init in [0, 0x1234_5678, !0] {
                    let want = crate::baseline::update_slow(init, input);
                    let got = state.eager(init, input);
                    assert_eq!(got, want, "{} bytes from {} after {:x}", len, offset, init);
                }
            }
        }
    }

    /// Every implementation this CPU supports, to test each: the `crc32` chains, and `State`, which
    /// folds with `PMULL` when the CPU has it.
    fn kernels() -> Vec<fn(u32, &[u8]) -> u32> {
        assert!(super::State::new().is_some(), "not supported");
        vec![
            // SAFETY: `State::new` found the `crc` feature.
            |c, d| unsafe { super::calculate(c, d) },
            |c, d| super::State::new().unwrap().eager(c, d),
        ]
    }

    /// Set by CI, on runners whose CPU features it knows, to the name of the kernel detection
    /// should pick: "none" (no `crc` feature), "crc" (the `crc32` chains only) or "pmull" (folding
    /// with `PMULL` for longer inputs, too).
    const EXPECT: &str = "CRC32FAST_EXPECT";

    #[test]
    fn picks_the_expected_kernel() {
        // Unset or "" on runners whose CPU CI does not pin down.
        let want = std::env::var(EXPECT).unwrap_or_default();
        if want.is_empty() {
            return;
        }
        let got = match super::State::new() {
            None => "none",
            #[cfg(all(target_feature = "neon", target_endian = "little"))]
            Some(_) if super::has_pmull() => "pmull",
            Some(_) => "crc",
        };
        assert_eq!(got, want, "{EXPECT}");
    }

    quickcheck::quickcheck! {
        fn check_against_baseline(init: u32, chunks: Vec<(Vec<u8>, usize)>) -> bool {
            kernels().iter().all(|kernel| {
                let mut baseline = init;
                let mut aarch64 = init;
                for (chunk, offset) in &chunks {
                    // simulate random alignments by offsetting the slice by up to 15 bytes
                    let chunk = &chunk[(offset & 0xF).min(chunk.len())..];
                    baseline = crate::baseline::update_fast_16(baseline, chunk);
                    aarch64 = kernel(aarch64, chunk);
                }
                aarch64 == baseline
            })
        }
    }

    /// A CRC that goes on from another is right at every length `crc_near` and `crc_streams`
    /// take, where each length has its own keys, and past their limit.
    #[test]
    fn check_every_length_after_a_crc() {
        let state = super::State::new().expect("not supported");
        let data: Vec<u8> = (0..4400u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
            .collect();
        for len in 0..4353 {
            for offset in [0, 1] {
                let input = &data[offset..offset + len];
                for init in [0, 1, 0x1234_5678, !0] {
                    let want = crate::baseline::update_fast_16(init, input);
                    let got = state.eager(init, input);
                    assert_eq!(got, want, "{} bytes from {} after {:x}", len, offset, init);
                }
            }
        }
    }

    // Exercises the 3-way interleaved and the folding paths across the sizes and alignments where
    // they switch.
    #[test]
    fn check_large_inputs_against_baseline() {
        let mut data = vec![0u8; 8200];
        let mut s: u32 = 0x1234_5678;
        for byte in data.iter_mut() {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *byte = (s >> 24) as u8;
        }

        for kernel in kernels() {
            for &len in &[
                0usize, 1, 7, 8, 15, 16, 63, 64, 65, 79, 80, 127, 128, 129, 191, 192, 193, 255,
                256, 257, 271, 272, 383, 384, 385, 1535, 1536, 1537, 4095, 4096, 4097, 4111, 4112,
                4351, 4352, 4353, 8192, 8199,
            ] {
                for &offset in &[0usize, 1, 3, 7, 8, 15] {
                    if offset + len > data.len() {
                        continue;
                    }
                    let slice = &data[offset..offset + len];
                    let baseline = crate::baseline::update_fast_16(0, slice);
                    let specialized = kernel(0, slice);

                    assert_eq!(
                        specialized, baseline,
                        "mismatch for len={len} offset={offset}",
                    );
                }
            }
        }
    }
}

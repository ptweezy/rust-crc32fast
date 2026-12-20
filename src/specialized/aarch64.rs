use core::arch::aarch64 as arch;

use super::Sum;

/// The kernel that folds into an accumulator, in safe code. It needs what `calculate_pmull`
/// needs, and a toolchain on which intrinsics are safe to call.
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

#[derive(Clone, Copy)]
pub struct State(());

#[cfg(feature = "std")]
use core::sync::atomic::{AtomicU8, Ordering};

/// What `State::detect` found: 0 = not detected yet, 1 = no `crc`, 2 = `crc` alone, 3 = `crc` and
/// `aes`, 4 = `crc`, `aes` and `sha3`. Racing threads store the same value, so relaxed ordering is
/// enough.
#[cfg(feature = "std")]
static CACHE: AtomicU8 = AtomicU8::new(0);

/// Whether the target promises every feature that `State` checks, so that it checks none.
#[cfg(feature = "std")]
const STATIC: bool = cfg!(all(target_feature = "crc", target_feature = "aes"));

impl State {
    /// The least input that starts an accumulator: one vector. Without the fold kernel, no input
    /// starts one.
    pub const MIN_FOLD_BYTES: usize = if cfg!(all(
        safe_arch_intrinsics,
        target_feature = "neon",
        target_endian = "little"
    )) {
        16
    } else {
        usize::MAX
    };

    /// An accumulator takes shorter input too: going back to a CRC for it costs two `crc32x`
    /// first, and a branch on the length that the CPU guesses wrong when lengths vary.
    pub const FOLDS_SHORT: bool = true;

    #[cfg(not(feature = "std"))]
    pub fn new() -> Option<Self> {
        if cfg!(target_feature = "crc") {
            // SAFETY: The conditions above ensure that all
            //         required instructions are supported by the CPU.
            Some(Self(()))
        } else {
            None
        }
    }

    /// Where the target doesn't promise the features, the answer is cached: after the first
    /// call, this is one load, where `is_aarch64_feature_detected` would be a call.
    #[cfg(feature = "std")]
    #[inline]
    pub fn new() -> Option<Self> {
        let crc = STATIC
            || match CACHE.load(Ordering::Relaxed) {
                0 => Self::detect(),
                code => code >= 2,
            };
        if crc {
            // SAFETY: The condition above ensures that all
            //         required instructions are supported by the CPU.
            Some(Self(()))
        } else {
            None
        }
    }

    #[cfg(feature = "std")]
    #[cold]
    fn detect() -> bool {
        let crc = std::arch::is_aarch64_feature_detected!("crc");
        let code = match (crc, std::arch::is_aarch64_feature_detected!("aes")) {
            (false, _) => 1,
            (true, false) => 2,
            (true, true) if std::arch::is_aarch64_feature_detected!("sha3") => 4,
            (true, true) => 3,
        };
        CACHE.store(code, Ordering::Relaxed);
        crc
    }

    /// What `new` returns, if it is known without stopping to detect: that takes a call, and
    /// code that makes a call saves registers for it on every path.
    #[inline]
    pub fn peek() -> Option<Option<Self>> {
        #[cfg(feature = "std")]
        if !STATIC {
            return match CACHE.load(Ordering::Relaxed) {
                0 => None,
                1 => Some(None),
                _ => Some(Some(Self(()))),
            };
        }
        Some(Self::new())
    }

    /// Takes `buf` after the input that `sum` holds, and returns what holds both: a CRC, or with
    /// `fold` an accumulator, which leaves out the reduction that the next input would wait for.
    /// An accumulator takes `PMULL` and, after a CRC, `MIN_FOLD_BYTES` of input: without them,
    /// this returns a CRC.
    ///
    /// Always inlined, and the accumulator goes in and out by value: a pointer into a `Hasher`
    /// would keep the whole `Hasher` in memory, and a vector passes in a register.
    #[inline(always)]
    pub fn update(self, sum: Sum, buf: &[u8], fold: bool) -> Sum {
        self.step::<false, false>(sum, buf, fold)
    }

    /// `update` from a CRC to a CRC, in a function of its own.
    ///
    /// Checking `aes` here rather than storing it from `new` keeps `State` zero-sized, which
    /// makes `hash()` of 8 to 48 bytes, which builds a `Hasher` each call, 18-35% faster on an
    /// Apple M4 (and `#[inline]` here undoes it). The short inputs go to the `crc32` chains
    /// from here, too: a second call through `calculate_pmull`, which can't be inlined into
    /// this function, costs them 20-30%.
    pub fn eager(self, state: u32, buf: &[u8]) -> u32 {
        self.step::<true, false>(Sum::Crc(state), buf, false).crc()
    }

    /// `update` from `Sum::New` for less than `MIN_PMULL_BYTES` of input, in a function of its
    /// own, as `eager` is, and with its parameters, so that a caller can pick between the two.
    #[cfg(all(
        safe_arch_intrinsics,
        target_feature = "neon",
        target_endian = "little"
    ))]
    fn first_short(self, _state: u32, buf: &[u8]) -> u32 {
        self.step::<false, true>(Sum::New, buf, false).crc()
    }

    /// `update`, for it, for `eager` and, with `FIRST`, for `first_short`. Only with `EAGER` does
    /// this hold the kernels that go from a CRC to a CRC, so that `eager` is the one function
    /// that calls them, and the compiler inlines them into it where the target has their
    /// features. Otherwise, it calls `eager` for them.
    #[inline(always)]
    fn step<const EAGER: bool, const FIRST: bool>(self, sum: Sum, buf: &[u8], fold: bool) -> Sum {
        // SAFETY: Calling a `#[target_feature]` function is only unsafe because the CPU might lack
        // that feature. A `State` only exists if `new` found the `crc` feature, and
        // `calculate_pmull` (which also needs `aes`, for `PMULL`) is only called once `has_pmull`
        // found that too. So is the fold kernel: straight after `has_pmull`, or with an `Acc`,
        // which only comes from the first case.
        unsafe {
            #[cfg(all(
                safe_arch_intrinsics,
                target_feature = "neon",
                target_endian = "little"
            ))]
            let state = match sum {
                Sum::Acc(acc) => {
                    let x = acc.0;
                    if fold {
                        return Sum::Acc(Acc(fold::fold_into(x, buf)));
                    }
                    let state = fold::finish(x);
                    return Sum::Crc(if buf.is_empty() {
                        state
                    } else {
                        self.eager(state, buf)
                    });
                }
                Sum::Crc(state) if fold => {
                    if buf.len() >= Self::MIN_FOLD_BYTES && has_pmull() {
                        #[allow(clippy::incompatible_msrv)] // gated to rustc >= 1.87 by build.rs
                        let split = buf.split_first_chunk::<16>();
                        if let Some((first, rest)) = split {
                            return Sum::Acc(Acc(fold::fold_from(state, first, rest)));
                        }
                    }
                    return Sum::Crc(self.eager(state, buf));
                }
                Sum::Crc(state) => state,
                Sum::New => {
                    if FIRST {
                        if buf.len() < MIN_PMULL_BYTES && has_pmull() {
                            return Sum::Crc(fold::once(buf));
                        }
                    } else if !EAGER {
                        // Two jumps with the same arguments. The hint makes the one to `eager`
                        // the fall-through, so that long input takes no branch more than it
                        // does from any other state.
                        if buf.len() < MIN_PMULL_BYTES {
                            crate::unlikely();
                            return Sum::Crc(self.first_short(0, buf));
                        }
                        return Sum::Crc(self.eager(0, buf));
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
            if !EAGER {
                return Sum::Crc(self.eager(state, buf));
            }
            #[cfg(all(target_feature = "neon", target_endian = "little"))]
            if buf.len() >= MIN_PMULL_BYTES && has_pmull() {
                return Sum::Crc(calculate_pmull(state, buf));
            }
            Sum::Crc(calculate(state, buf))
        }
    }

    /// Like `eager`, for fewer than `MIN_FOLD_BYTES` bytes when folding is built in, and for
    /// any input when it isn't.
    #[inline]
    pub fn update_short(self, state: u32, buf: &[u8]) -> u32 {
        self.eager(state, buf)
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

/// Whether the CPU has `EOR3` (part of the `sha3` feature), where the target doesn't promise it,
/// for a caller that found `PMULL` with `has_pmull`. Only `State::new` checks, so with `crc` and
/// `aes` static this is false.
#[cfg(all(safe_arch_intrinsics, not(target_feature = "sha3")))]
#[inline]
fn has_sha3() -> bool {
    #[cfg(feature = "std")]
    {
        !STATIC && CACHE.load(Ordering::Relaxed) == 4
    }
    #[cfg(not(feature = "std"))]
    {
        false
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
// other crates inline, would make it a function that they share.
#[inline]
#[target_feature(enable = "crc")]
unsafe fn calculate(crc: u32, data: &[u8]) -> u32 {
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

/// Below this, the `crc32` chains are faster than folding.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
const MIN_PMULL_BYTES: usize = 64;

/// Folds `data` with as many 128-bit streams as pay for their setup and collapse at its length:
/// each fold of a stream waits for the last, so more streams keep more `PMULL`s in flight. The
/// crossovers are an Apple M4's. `data` holds at least `MIN_PMULL_BYTES`.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
#[inline] // as on `calculate`
#[target_feature(enable = "crc", enable = "aes")]
unsafe fn calculate_pmull(crc: u32, data: &[u8]) -> u32 {
    debug_assert!(data.len() >= MIN_PMULL_BYTES);
    match data.len() {
        // Ahead of the `sha3` check, so that shorter input still takes one compare. The compiler
        // then builds this kernel twice: 700 bytes.
        0..=191 => fold_streams::<4>(crc, data, FOLD_512),
        // `EOR3` where the target doesn't promise it, from the length where a Neoverse N2 gains
        // with it too. Where the target does, `fold_streams` has it.
        #[cfg(all(safe_arch_intrinsics, not(target_feature = "sha3")))]
        192..=4095 if has_sha3() => fold::crc_near_eor3(crc, data),
        0..=255 => fold_streams::<4>(crc, data, FOLD_512),
        256..=4095 => fold_streams::<8>(crc, data, FOLD_1024),
        // Where `aes` isn't static, `eager` calls this function, and 16 streams here would make
        // every call save registers. The fold kernel's own, in a function of their own, don't.
        #[cfg(all(safe_arch_intrinsics, not(target_feature = "aes")))]
        _ => fold::crc_far(crc, data),
        #[cfg(not(all(safe_arch_intrinsics, not(target_feature = "aes"))))]
        _ => fold_streams::<16>(crc, data, FOLD_2048),
    }
}

/// `N` streams of 16 bytes each are folded forward by `16 * N` bytes (`k`) with carry-less
/// multiplies until fewer than that remain, then halved (each fold of a half into the other a
/// level of latency, not a fold of every stream in turn) down to one, absorbing what remains of
/// the input on the way. What is left is 16 bytes whose CRC (from a zero state), followed by the
/// last 0 to 15 bytes, is the CRC of the whole. `data` holds at least `16 * N` bytes, and `N` is
/// 4, 8 or 16.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
#[target_feature(enable = "crc", enable = "aes")]
#[inline]
unsafe fn fold_streams<const N: usize>(crc: u32, mut data: &[u8], k: [u64; 2]) -> u32 {
    // Below 16 streams, the CRC that this one goes on from enters last (see `LATE`), and the
    // state of a new CRC, a constant, first.
    let late = N < 16;
    let vectors = data.len() / 16;
    let mut v = [arch::vdupq_n_u64(0); N];
    for x in v.iter_mut() {
        *x = load(&mut data);
    }
    // The CRC state (inverted, the internal form) goes into the first 4 bytes. As an `f64` it
    // takes one `FMOV`, which zeroes the rest of the vector: an integer lane takes a slower insert,
    // which a call that waits for the state waits for too.
    let first = if late { 0 } else { crc };
    let state =
        arch::vsetq_lane_f64::<0>(f64::from_bits(u64::from(!first)), arch::vdupq_n_f64(0.0));
    v[0] = arch::veorq_u64(v[0], arch::vreinterpretq_u64_f64(state));

    let k = keys(k);
    while data.len() >= 16 * N {
        for x in v.iter_mut() {
            *x = fold::<false>(*x, load(&mut data), k);
        }
    }

    // Fewer than `16 * N` bytes remain. Halve `2h` streams to `h` by folding each of the first
    // half `h` blocks forward into its partner, then let the `h` take `16 * h` more bytes if
    // there are that many: fewer than `16 * h` remain after each level. The levels are written
    // out: as a loop, the streams no longer stay in registers.
    macro_rules! halve {
        ($h:expr, $keys:expr) => {
            if N >= 2 * $h {
                let k = keys($keys);
                for i in 0..$h {
                    v[i] = fold::<true>(v[i], v[i + $h], k);
                }
                if data.len() >= 16 * $h {
                    for x in v[..$h].iter_mut() {
                        *x = fold::<true>(*x, load(&mut data), k);
                    }
                }
            }
        };
    }
    halve!(8, FOLD_1024);
    halve!(4, FOLD_512);
    halve!(2, FOLD_256);
    halve!(1, FOLD_128);

    let c = arch::__crc32d(0, arch::vgetq_lane_u64::<0>(v[0]));
    let mut hi = arch::vgetq_lane_u64::<1>(v[0]);
    if late && crc != 0 {
        // Out of line, so that `hash` takes no branch.
        crate::unlikely();
        hi ^= (arch::vmull_p64(u64::from(crc), u64::from(LATE[vectors % 256])) as u64) << 1;
    }
    let c = arch::__crc32d(c, hi);
    !crc_tail(c, data)
}

/// `LATE[q]` is x^(128 q - 32) modulo p(x), reflected. Times a CRC, shifted left by one, it is what
/// the CRC adds to the high half of the last of `q` vectors after it, which the last `crc32x`
/// takes: crc(c, data) is crc(0, data) + c x^(8 n) modulo p(x), for `n` bytes. So a call that
/// waits for the CRC of the one before waits for one multiply and the last `crc32x`, not for every
/// fold.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
static LATE: [u32; 256] = {
    let mut t = [0; 256];
    let mut k = (fold_keys(64)[0] >> 1) as u32;
    let mut q = 1;
    while q < 256 {
        t[q] = k;
        // Times x^128.
        let mut i = 0;
        while i < 128 {
            k = (k >> 1) ^ (0xEDB8_8320 & (k & 1).wrapping_neg());
            i += 1;
        }
        q += 1;
    }
    t
};

/// Advances the internal (inverted) state `c` over the last 0 to 15 bytes: at most one each of
/// `crc32x`, `crc32w`, `crc32h` and `crc32b`, rather than a `crc32b` for each.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
#[target_feature(enable = "crc")]
#[inline]
unsafe fn crc_tail(mut c: u32, mut data: &[u8]) -> u32 {
    // Often there's none: without this, the 4-stream kernel runs 64 bytes 28% slower.
    if data.is_empty() {
        return c;
    }
    if data.len() >= 8 {
        c = arch::__crc32d(c, quad(data, 0));
        data = &data[8..];
    }
    if data.len() >= 4 {
        c = arch::__crc32w(c, u32::from_le_bytes(data[..4].try_into().unwrap()));
        data = &data[4..];
    }
    if data.len() >= 2 {
        c = arch::__crc32h(c, u16::from_le_bytes(data[..2].try_into().unwrap()));
        data = &data[2..];
    }
    if let Some(&b) = data.first() {
        c = arch::__crc32b(c, b);
    }
    c
}

/// The two fold constants as a vector, low lane first.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
#[inline(always)]
unsafe fn keys(k: [u64; 2]) -> arch::uint64x2_t {
    arch::vld1q_u64(k.as_ptr())
}

/// Folds `a` forward by the distance `k` is for and adds it to `b`: `a.lo * k.lo + a.hi * k.hi +
/// b`, carry-less. With `EOR3`, where `sha3` is static, the two `EOR`s are one, which the compiler
/// doesn't fuse itself: for the levels that halve the streams, where each fold waits for the
/// last. A Neoverse N2 runs `EOR3` on the one pipe `PMULL` takes, so the stream loop keeps two.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
#[target_feature(enable = "aes")]
#[inline]
unsafe fn fold<const EOR3: bool>(
    a: arch::uint64x2_t,
    b: arch::uint64x2_t,
    k: arch::uint64x2_t,
) -> arch::uint64x2_t {
    let lo = arch::vmull_p64(arch::vgetq_lane_u64::<0>(a), arch::vgetq_lane_u64::<0>(k));
    let hi = arch::vmull_high_p64(
        arch::vreinterpretq_p64_u64(a),
        arch::vreinterpretq_p64_u64(k),
    );
    #[cfg(all(safe_arch_intrinsics, target_feature = "sha3"))]
    if EOR3 {
        return arch::veor3q_u64(
            b,
            arch::vreinterpretq_u64_p128(lo),
            arch::vreinterpretq_u64_p128(hi),
        );
    }
    arch::veorq_u64(
        b,
        arch::veorq_u64(
            arch::vreinterpretq_u64_p128(lo),
            arch::vreinterpretq_u64_p128(hi),
        ),
    )
}

/// Loads the next 16 bytes of `a`, little-endian lanes, and advances `a` past them.
#[cfg(all(target_feature = "neon", target_endian = "little"))]
#[inline(always)]
unsafe fn load(a: &mut &[u8]) -> arch::uint64x2_t {
    // Indexing `a[..16]` first makes a miscounted length panic instead of reading out of bounds;
    // the callers' loop conditions imply it, so the check compiles away.
    let r = arch::vreinterpretq_u64_u8(arch::vld1q_u8(a[..16].as_ptr()));
    *a = &a[16..];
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
        for len in 0..84 {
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

    /// A CRC that goes on from another is right at every length the streams take, each of which
    /// has its own key in `LATE`.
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

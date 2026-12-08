//! Cancel-fold, generalized: in every period of `P` vector units the last one is cancelled.
//!
//! A cancelled unit `k` (`k % P == P - 1`) is XORed into the units `k + d`, `d` in `TAPS`, where
//! `sum_d x^(-U d) = 1 (mod G)`. No tap is a multiple of `P`, so every target is a kept unit, and
//! a kept unit `t` simply XORs in the original input at `t - d` for the taps with
//! `d % P == (t + 1) % P`. A block holds `4 / (P - 1)` periods, so 4 kept units, one per
//! accumulator; each accumulator folds forward one block at a time.
//!
//! `LATE`: sum a unit's sources first (they were read recently, so they are in L1) and XOR the
//! unit itself, the newest load, in last. Otherwise LLVM is free to put it at the head of the
//! XOR chain, and every operation of the chain waits in the scheduler for that load.
//!
//! The last `D` units can't be cancelled, so after the blocks comes a tail of `>= D` units folded
//! one by one with 4 accumulators; those of its units that are targets still take their sources.

use core::arch::asm;
use core::arch::x86_64::*;
use core::marker::PhantomData;

use crate::cx::{fold128, fold_keys, k128, reduce_128_to_crc, upstream, K3K4, ZERO};

pub trait Spec {
    const P: usize;
    /// The taps, padded with zeros to 8; `N` of them are real.
    const TAPS: [usize; 8];
    const N: usize;
    const LATE: bool;
    /// Prefetch the units this far ahead, in bytes (0: leave it to the hardware).
    const PF: usize;
    /// Timing experiments only (wrong CRC): taps whose bit is set read 32 bytes further on.
    const SKEW: u32 = 0;
    /// Software-pipeline the blocks: sum the next block's sources while folding this one.
    const PIPE: bool = false;
    /// Timing experiments only (wrong CRC): 1 drops the sources, 2 replaces the multiplies
    /// by XORs, 4 loads the sources unfused (each into a register first), 8 sums them as a tree.
    const EXP: u32 = 0;
}

pub const fn pad(t: &[usize]) -> [usize; 8] {
    let mut a = [0; 8];
    let mut i = 0;
    while i < t.len() {
        a[i] = t[i];
        i += 1;
    }
    a
}

pub trait Unit: Copy {
    const U: usize;
    unsafe fn ld(p: *const u8) -> Self;
    unsafe fn zero() -> Self;
    unsafe fn xor(a: Self, b: Self) -> Self;
    unsafe fn keys(k: [u64; 2]) -> Self;
    /// `a` times the key, plus `b`.
    unsafe fn fold(a: Self, b: Self, k: Self) -> Self;
    /// `a` times the key, plus `s`, then plus `d` last.
    unsafe fn fold_late(a: Self, s: Self, d: Self, k: Self) -> Self;
    unsafe fn with_crc(a: Self, crc: u32) -> Self;
    /// `a`, opaque to the optimizer.
    unsafe fn opaque(a: Self) -> Self;
    /// The 4 accumulators, in message order, folded into one 128-bit lane.
    unsafe fn collapse(v: [Self; 4]) -> __m128i;
}

#[target_feature(enable = "avx")]
#[inline]
unsafe fn barrier256(mut a: __m256i) -> __m256i {
    asm!("/* {0} */", inout(ymm_reg) a, options(pure, nomem, nostack, preserves_flags));
    a
}

#[target_feature(enable = "avx512f")]
#[inline]
unsafe fn barrier512(mut a: __m512i) -> __m512i {
    asm!("/* {0} */", inout(zmm_reg) a, options(pure, nomem, nostack, preserves_flags));
    a
}

impl Unit for __m256i {
    const U: usize = 32;
    #[inline(always)]
    unsafe fn ld(p: *const u8) -> Self {
        _mm256_loadu_si256(p as *const _)
    }
    #[inline(always)]
    unsafe fn zero() -> Self {
        _mm256_setzero_si256()
    }
    #[inline(always)]
    unsafe fn xor(a: Self, b: Self) -> Self {
        _mm256_xor_si256(a, b)
    }
    #[inline(always)]
    unsafe fn keys(k: [u64; 2]) -> Self {
        _mm256_set_epi64x(k[1] as i64, k[0] as i64, k[1] as i64, k[0] as i64)
    }
    #[inline(always)]
    unsafe fn fold(a: Self, b: Self, k: Self) -> Self {
        let t1 = _mm256_clmulepi64_epi128(a, k, 0x00);
        let t2 = _mm256_clmulepi64_epi128(a, k, 0x11);
        _mm256_xor_si256(_mm256_xor_si256(t1, t2), b)
    }
    #[inline(always)]
    unsafe fn fold_late(a: Self, s: Self, d: Self, k: Self) -> Self {
        let t1 = _mm256_clmulepi64_epi128(a, k, 0x00);
        let t2 = _mm256_clmulepi64_epi128(a, k, 0x11);
        let x = barrier256(_mm256_xor_si256(_mm256_xor_si256(t1, s), t2));
        _mm256_xor_si256(x, d)
    }
    #[inline(always)]
    unsafe fn with_crc(a: Self, crc: u32) -> Self {
        _mm256_xor_si256(a, _mm256_setr_epi32(!crc as i32, 0, 0, 0, 0, 0, 0, 0))
    }
    #[inline(always)]
    unsafe fn opaque(a: Self) -> Self {
        barrier256(a)
    }
    #[inline(always)]
    unsafe fn collapse(v: [Self; 4]) -> __m128i {
        let k = k128(K3K4);
        let mut x = _mm256_castsi256_si128(v[0]);
        x = fold128(x, _mm256_extracti128_si256(v[0], 1), k);
        for w in [v[1], v[2], v[3]] {
            x = fold128(x, _mm256_castsi256_si128(w), k);
            x = fold128(x, _mm256_extracti128_si256(w, 1), k);
        }
        x
    }
}

impl Unit for __m512i {
    const U: usize = 64;
    #[inline(always)]
    unsafe fn ld(p: *const u8) -> Self {
        _mm512_loadu_si512(p as *const _)
    }
    #[inline(always)]
    unsafe fn zero() -> Self {
        _mm512_setzero_si512()
    }
    #[inline(always)]
    unsafe fn xor(a: Self, b: Self) -> Self {
        _mm512_xor_si512(a, b)
    }
    #[inline(always)]
    unsafe fn keys(k: [u64; 2]) -> Self {
        let (lo, hi) = (k[0] as i64, k[1] as i64);
        _mm512_set_epi64(hi, lo, hi, lo, hi, lo, hi, lo)
    }
    #[inline(always)]
    unsafe fn fold(a: Self, b: Self, k: Self) -> Self {
        let t1 = _mm512_clmulepi64_epi128(a, k, 0x00);
        let t2 = _mm512_clmulepi64_epi128(a, k, 0x11);
        _mm512_ternarylogic_epi64(b, t1, t2, 0x96)
    }
    #[inline(always)]
    unsafe fn fold_late(a: Self, s: Self, d: Self, k: Self) -> Self {
        let t1 = _mm512_clmulepi64_epi128(a, k, 0x00);
        let t2 = _mm512_clmulepi64_epi128(a, k, 0x11);
        let x = barrier512(_mm512_ternarylogic_epi64(s, t1, t2, 0x96));
        _mm512_xor_si512(x, d)
    }
    #[inline(always)]
    unsafe fn with_crc(a: Self, crc: u32) -> Self {
        let c = _mm512_setr_epi32(!crc as i32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
        _mm512_xor_si512(a, c)
    }
    #[inline(always)]
    unsafe fn opaque(a: Self) -> Self {
        barrier512(a)
    }
    #[inline(always)]
    unsafe fn collapse(v: [Self; 4]) -> __m128i {
        let k = k128(K3K4);
        let mut x = _mm512_castsi512_si128(v[0]);
        x = fold128(x, _mm512_extracti32x4_epi32(v[0], 1), k);
        x = fold128(x, _mm512_extracti32x4_epi32(v[0], 2), k);
        x = fold128(x, _mm512_extracti32x4_epi32(v[0], 3), k);
        for w in [v[1], v[2], v[3]] {
            x = fold128(x, _mm512_castsi512_si128(w), k);
            x = fold128(x, _mm512_extracti32x4_epi32(w, 1), k);
            x = fold128(x, _mm512_extracti32x4_epi32(w, 2), k);
            x = fold128(x, _mm512_extracti32x4_epi32(w, 3), k);
        }
        x
    }
}

const fn max(t: &[usize]) -> usize {
    let mut i = 0;
    let mut m = 0;
    while i < t.len() {
        if t[i] > m {
            m = t[i];
        }
        i += 1;
    }
    m
}

/// Unit of kept unit `i` within its block.
const fn pos(i: usize, p: usize) -> usize {
    i / (p - 1) * p + i % (p - 1)
}

const fn gcd(a: usize, b: usize) -> usize {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

pub struct C<W, S>(PhantomData<(W, S)>);

impl<W: Unit, S: Spec> C<W, S> {
    const D: usize = max(&S::TAPS);
    /// Kept units per block: a multiple of 4 (kept unit `j` goes to accumulator `j % 4`) and of
    /// the `P - 1` kept units per period.
    const L: usize = (S::P - 1) * 4 / gcd(S::P - 1, 4);
    const BLK: usize = Self::L / (S::P - 1) * S::P;
    const TAIL: usize = (Self::D + 3) / 4 * 4;
    const SAFE: usize = (Self::D + Self::BLK - 1) / Self::BLK;
    pub const MIN: usize = W::U * (Self::TAIL + Self::D + 8 * Self::BLK);
    /// Fold keys to kept unit `j` of a block from the previous unit of its accumulator.
    const KEYS: [[u64; 2]; 24] = {
        let mut k = [[0u64; 2]; 24];
        let mut j = 0;
        while j < Self::L {
            let d = if j >= 4 {
                pos(j, S::P) - pos(j - 4, S::P)
            } else {
                Self::BLK + pos(j, S::P) - pos(j + Self::L - 4, S::P)
            };
            k[j] = fold_keys((8 * W::U * d) as u64);
            j += 1;
        }
        k
    };
    const KT: [u64; 2] = fold_keys((8 * W::U * 4) as u64);
    const TR: [[u64; 2]; 4] = [
        fold_keys((8 * W::U * (Self::BLK - pos(Self::L - 4, S::P))) as u64),
        fold_keys((8 * W::U * (Self::BLK - pos(Self::L - 3, S::P) + 1)) as u64),
        fold_keys((8 * W::U * (Self::BLK - pos(Self::L - 2, S::P) + 2)) as u64),
        fold_keys((8 * W::U * (Self::BLK - pos(Self::L - 1, S::P) + 3)) as u64),
    ];
    const OK: () = {
        assert!(S::P >= 2 && S::P <= 9 && Self::L <= 24);
        assert!(!S::PIPE || Self::L == 4);
        let mut i = 0;
        while i < S::N {
            assert!(S::TAPS[i] % S::P != 0 && S::TAPS[i] >= Self::BLK);
            i += 1;
        }
    };
}

/// The sum of unit `t`'s sources for residue `r`: those `t - d` that exist (`GUARD`: `t >= d`)
/// and, in the tail, that are still in the block region (`t - d < m`). Whether there are any is
/// known at compile time.
#[inline(always)]
unsafe fn srcs<W: Unit, S: Spec, const GUARD: bool, const TAIL: bool>(
    base: *const u8,
    t: usize,
    r: usize,
    m: usize,
) -> (W, bool) {
    let want = (r + 1) % S::P;
    let mut s = W::zero();
    let mut any = false;
    if S::EXP & 1 != 0 {
        return (s, false);
    }
    let mut parts = [W::zero(); 8];
    let mut np = 0;
    // Unrolled by hand: every condition but the range checks is known at compile time.
    macro_rules! tap {
        ($j:expr) => {
            if $j < S::N && S::TAPS[$j] % S::P == want {
                let d = S::TAPS[$j];
                let ok = (!GUARD || t >= d) && (!TAIL || t - d < m);
                let skew = if S::SKEW >> $j & 1 == 1 { 32 } else { 0 };
                let p = if ok { base.add(W::U * (t - d) + skew) } else { ZERO.0.as_ptr() };
                let x = if S::EXP & 4 != 0 { W::opaque(W::ld(p)) } else { W::ld(p) };
                if S::EXP & 8 != 0 {
                    parts[np] = x;
                    np += 1;
                } else {
                    s = W::xor(s, x);
                }
                any = true;
            }
        };
    }
    tap!(0);
    tap!(1);
    tap!(2);
    tap!(3);
    tap!(4);
    tap!(5);
    tap!(6);
    tap!(7);
    if S::EXP & 8 != 0 && np > 0 {
        // Pairwise, each level pinned so LLVM can't relinearize it.
        let mut n = np;
        while n > 1 {
            let mut i = 0;
            while 2 * i + 1 < n {
                parts[i] = W::opaque(W::xor(parts[2 * i], parts[2 * i + 1]));
                i += 1;
            }
            if n % 2 == 1 {
                parts[i] = parts[n - 1];
                i += 1;
            }
            n = i;
        }
        s = parts[0];
    }
    (s, any)
}

/// `acc` folded forward over unit `t`, with the sum of its sources `s` (if `any`).
#[inline(always)]
unsafe fn fold_unit<W: Unit, S: Spec>(acc: W, base: *const u8, t: usize, s: W, any: bool, k: W) -> W {
    let data = W::ld(base.add(W::U * t));
    if S::EXP & 2 != 0 {
        return W::xor(W::xor(acc, data), s);
    }
    if !any {
        W::fold(acc, data, k)
    } else if S::LATE {
        W::fold_late(acc, s, data, k)
    } else {
        W::fold(acc, W::xor(data, s), k)
    }
}

#[inline(always)]
unsafe fn unit<W: Unit, S: Spec, const GUARD: bool, const TAIL: bool>(
    acc: W,
    base: *const u8,
    t: usize,
    r: usize,
    m: usize,
    k: W,
) -> W {
    let (s, any) = srcs::<W, S, GUARD, TAIL>(base, t, r, m);
    fold_unit::<W, S>(acc, base, t, s, any, k)
}

/// The source sums of block `b`'s 4 kept units.
#[inline(always)]
unsafe fn block_srcs<W: Unit, S: Spec, const GUARD: bool>(base: *const u8, b: usize) -> [(W, bool); 4] {
    let p = S::P;
    let t = C::<W, S>::BLK * b;
    [
        srcs::<W, S, GUARD, false>(base, t + pos(0, p), 0, 0),
        srcs::<W, S, GUARD, false>(base, t + pos(1, p), 1 % (p - 1), 0),
        srcs::<W, S, GUARD, false>(base, t + pos(2, p), 2 % (p - 1), 0),
        srcs::<W, S, GUARD, false>(base, t + pos(3, p), 3 % (p - 1), 0),
    ]
}

/// Blocks `range`, given the source sums of the first one; returns those of the block after.
#[inline(always)]
unsafe fn blocks_piped<W: Unit, S: Spec, const GUARD: bool>(
    a: &mut [W; 4],
    base: *const u8,
    range: core::ops::Range<usize>,
    mut s: [(W, bool); 4],
    km: W,
) -> [(W, bool); 4] {
    let p = S::P;
    let blk = C::<W, S>::BLK;
    for b in range {
        let next = block_srcs::<W, S, GUARD>(base, b + 1);
        let t = blk * b;
        for i in 0..4 {
            a[i] = fold_unit::<W, S>(a[i], base, t + pos(i, p), s[i].0, s[i].1, km);
        }
        s = next;
    }
    s
}

#[inline(always)]
unsafe fn tail_unit<W: Unit, S: Spec>(acc: W, base: *const u8, t: usize, m: usize, k: W) -> W {
    match t % S::P {
        0 => unit::<W, S, false, true>(acc, base, t, 0, m, k),
        1 => unit::<W, S, false, true>(acc, base, t, 1, m, k),
        2 => unit::<W, S, false, true>(acc, base, t, 2, m, k),
        3 => unit::<W, S, false, true>(acc, base, t, 3, m, k),
        4 => unit::<W, S, false, true>(acc, base, t, 4, m, k),
        5 => unit::<W, S, false, true>(acc, base, t, 5, m, k),
        6 => unit::<W, S, false, true>(acc, base, t, 6, m, k),
        7 => unit::<W, S, false, true>(acc, base, t, 7, m, k),
        _ => unit::<W, S, false, true>(acc, base, t, 8, m, k),
    }
}

#[inline(always)]
unsafe fn blocks<W: Unit, S: Spec, const GUARD: bool>(
    a: &mut [W; 4],
    base: *const u8,
    range: core::ops::Range<usize>,
) {
    let p = S::P;
    let blk = C::<W, S>::BLK;
    for b in range {
        let t = blk * b;
        if S::PF > 0 {
            let ahead = base.wrapping_add(W::U * t + S::PF);
            let mut j = 0;
            while j < blk * W::U {
                _mm_prefetch::<_MM_HINT_T0>(ahead.wrapping_add(j) as *const i8);
                j += 64;
            }
        }
        // Unrolled by hand, so each kept unit's residue and key are known at compile time.
        macro_rules! step {
            ($($j:expr),*) => {$(
                if $j < C::<W, S>::L {
                    let k = W::keys(C::<W, S>::KEYS[$j]);
                    a[$j % 4] = unit::<W, S, GUARD, false>(a[$j % 4], base, t + pos($j, p), $j % (p - 1), 0, k);
                }
            )*};
        }
        step!(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23);
    }
}

#[inline(always)]
unsafe fn body<W: Unit, S: Spec>(crc: u32, data: &[u8]) -> u32 {
    #[allow(clippy::let_unit_value)]
    let () = C::<W, S>::OK;
    let u = W::U;
    let p = S::P;
    let blk = C::<W, S>::BLK;
    if data.len() < C::<W, S>::MIN {
        return upstream(crc, data);
    }
    // Align the units to cache lines, so no load splits one.
    let head = data.as_ptr().align_offset(64);
    let crc = upstream(crc, &data[..head]);
    let body = &data[head..];
    let base = body.as_ptr();
    let k = body.len() / u;
    let m = (k - C::<W, S>::TAIL) / blk * blk;
    let nb = m / blk;

    // Block 0 has no sources: every tap reaches back past unit 0.
    let mut a = [
        W::with_crc(W::ld(base.add(u * pos(0, p))), crc),
        W::ld(base.add(u * pos(1, p))),
        W::ld(base.add(u * pos(2, p))),
        W::ld(base.add(u * pos(3, p))),
    ];
    // The rest of block 0's kept units, likewise without sources.
    macro_rules! step0 {
        ($($j:expr),*) => {$(
            if $j < C::<W, S>::L {
                let k = W::keys(C::<W, S>::KEYS[$j]);
                a[$j % 4] = W::fold(a[$j % 4], W::ld(base.add(u * pos($j, p))), k);
            }
        )*};
    }
    step0!(4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23);
    let safe = C::<W, S>::SAFE.min(nb);
    if S::PIPE {
        let km = W::keys(C::<W, S>::KEYS[0]);
        // The block after the last one is in the tail, so its sources (computed, then dropped)
        // are still inside the message.
        let s = block_srcs::<W, S, true>(base, 1);
        let s = blocks_piped::<W, S, true>(&mut a, base, 1..safe, s, km);
        blocks_piped::<W, S, false>(&mut a, base, safe..nb, s, km);
    } else {
        blocks::<W, S, true>(&mut a, base, 1..safe);
        blocks::<W, S, false>(&mut a, base, safe..nb);
    }

    // Into the tail: accumulator i is at unit m - blk + pos(L - 4 + i), its stream at m + i.
    let tr = C::<W, S>::TR;
    let mut v = [
        tail_unit::<W, S>(a[0], base, m, m, W::keys(tr[0])),
        tail_unit::<W, S>(a[1], base, m + 1, m, W::keys(tr[1])),
        tail_unit::<W, S>(a[2], base, m + 2, m, W::keys(tr[2])),
        tail_unit::<W, S>(a[3], base, m + 3, m, W::keys(tr[3])),
    ];
    let nt = (k - m) / 4;
    let kt = W::keys(C::<W, S>::KT);
    for c in 1..nt {
        let t = m + 4 * c;
        v[0] = tail_unit::<W, S>(v[0], base, t, m, kt);
        v[1] = tail_unit::<W, S>(v[1], base, t + 1, m, kt);
        v[2] = tail_unit::<W, S>(v[2], base, t + 2, m, kt);
        v[3] = tail_unit::<W, S>(v[3], base, t + 3, m, kt);
    }
    reduce_128_to_crc(W::collapse(v), body, &body[u * (m + 4 * nt)..])
}

macro_rules! variant {
    ($name:ident, $w:ident, $p:expr, $taps:expr, $late:expr) => {
        variant!($name, $w, $p, $taps, $late, 0);
    };
    ($name:ident, $w:ident, $p:expr, $taps:expr, $late:expr, $pf:expr, skew $skew:expr) => {
        pub mod $name {
            use super::*;
            pub struct S;
            impl Spec for S {
                const P: usize = $p;
                const TAPS: [usize; 8] = pad(&$taps);
                const N: usize = $taps.len();
                const LATE: bool = $late;
                const PF: usize = $pf;
                const SKEW: u32 = $skew;
            }
            pub const MIN: usize = C::<$w, S>::MIN;
            variant!(@update $w);
        }
    };
    ($name:ident, $w:ident, $p:expr, $taps:expr, exp $exp:expr) => {
        pub mod $name {
            use super::*;
            pub struct S;
            impl Spec for S {
                const P: usize = $p;
                const TAPS: [usize; 8] = pad(&$taps);
                const N: usize = $taps.len();
                const LATE: bool = true;
                const PF: usize = 0;
                const EXP: u32 = $exp;
            }
            pub const MIN: usize = C::<$w, S>::MIN;
            variant!(@update $w);
        }
    };
    ($name:ident, $w:ident, $p:expr, $taps:expr, $late:expr, $pf:expr, pipe) => {
        pub mod $name {
            use super::*;
            pub struct S;
            impl Spec for S {
                const P: usize = $p;
                const TAPS: [usize; 8] = pad(&$taps);
                const N: usize = $taps.len();
                const LATE: bool = $late;
                const PF: usize = $pf;
                const PIPE: bool = true;
            }
            pub const MIN: usize = C::<$w, S>::MIN;
            variant!(@update $w);
        }
    };
    ($name:ident, $w:ident, $p:expr, $taps:expr, $late:expr, $pf:expr) => {
        pub mod $name {
            use super::*;
            pub struct S;
            impl Spec for S {
                const P: usize = $p;
                const TAPS: [usize; 8] = pad(&$taps);
                const N: usize = $taps.len();
                const LATE: bool = $late;
                const PF: usize = $pf;
            }
            pub const MIN: usize = C::<$w, S>::MIN;
            variant!(@update $w);
        }
    };
    (@update __m256i) => {
        #[target_feature(enable = "avx2,avx,vpclmulqdq,pclmulqdq,sse4.1,ssse3")]
        pub unsafe fn update(crc: u32, data: &[u8]) -> u32 {
            body::<__m256i, S>(crc, data)
        }
        pub fn safe(crc: u32, data: &[u8]) -> u32 {
            if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("vpclmulqdq") {
                unsafe { update(crc, data) }
            } else {
                upstream(crc, data)
            }
        }
    };
    (@update __m512i) => {
        #[target_feature(enable = "avx512f,avx512vl,vpclmulqdq,pclmulqdq,sse4.1,ssse3,avx2,avx")]
        pub unsafe fn update(crc: u32, data: &[u8]) -> u32 {
            body::<__m512i, S>(crc, data)
        }
        pub fn safe(crc: u32, data: &[u8]) -> u32 {
            if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("vpclmulqdq") {
                unsafe { update(crc, data) }
            } else {
                upstream(crc, data)
            }
        }
    };
}

const T25: [usize; 5] = [31, 177, 295, 327, 363];
const T26: [usize; 6] = [15, 101, 131, 207, 235, 261];
const T28: [usize; 8] = [31, 35, 41, 43, 63, 87, 97, 109];
const T34: [usize; 4] = [118, 205, 340, 724];
const T35: [usize; 5] = [17, 80, 118, 124, 203];
const T54: [usize; 4] = [66, 339, 543, 574];
const T55: [usize; 5] = [163, 197, 214, 252, 307];
const T45: [usize; 5] = [17, 49, 70, 118, 265];
const T45B: [usize; 5] = [190, 247, 269, 357, 386];
const T46: [usize; 6] = [37, 99, 135, 154, 189, 206];

variant!(y2e5, __m256i, 2, T25, false);
variant!(y2l5, __m256i, 2, T25, true);
variant!(y2l6, __m256i, 2, T26, true);
variant!(y3e5, __m256i, 3, T35, false);
variant!(y3l5, __m256i, 3, T35, true);
variant!(y3l4, __m256i, 3, T34, true);
variant!(z2e5, __m512i, 2, T25, false);
variant!(z2l5, __m512i, 2, T25, true);
variant!(z2l6, __m512i, 2, T26, true);
variant!(z2l8, __m512i, 2, T28, true);
variant!(z3l5, __m512i, 3, T35, true);
variant!(y2l5p1, __m256i, 2, T25, true, 1024);
variant!(y2l5p4, __m256i, 2, T25, true, 4096);
variant!(y3l5p1, __m256i, 3, T35, true, 1024);
variant!(y3l5p4, __m256i, 3, T35, true, 4096);
variant!(y3l4p1, __m256i, 3, T34, true, 1024);
variant!(z2l5p2, __m512i, 2, T25, true, 2048);
variant!(z2l5p8, __m512i, 2, T25, true, 8192);
variant!(z3l5p2, __m512i, 3, T35, true, 2048);
variant!(y2q5, __m256i, 2, T25, true, 0, pipe);
variant!(y2q6, __m256i, 2, T26, true, 0, pipe);
variant!(y3q5, __m256i, 3, T35, true, 0, pipe);
variant!(y3q4, __m256i, 3, T34, true, 0, pipe);
variant!(z2q5, __m512i, 2, T25, true, 0, pipe);
variant!(z2q6, __m512i, 2, T26, true, 0, pipe);
variant!(z2q8, __m512i, 2, T28, true, 0, pipe);
variant!(z3q5, __m512i, 3, T35, true, 0, pipe);
variant!(y5l4, __m256i, 5, T54, true);
variant!(y5l5, __m256i, 5, T55, true);
variant!(z5l4, __m512i, 5, T54, true);
variant!(z5l5, __m512i, 5, T55, true);
variant!(z2l8p2, __m512i, 2, T28, true, 2048);
variant!(z2l6p2, __m512i, 2, T26, true, 2048);
variant!(z2l8p4, __m512i, 2, T28, true, 4096);
variant!(y5l4p2, __m256i, 5, T54, true, 2048);
variant!(y5l5p2, __m256i, 5, T55, true, 2048);
variant!(z2e8p2, __m512i, 2, T28, false, 2048);
variant!(y5e4p2, __m256i, 5, T54, false, 2048);
variant!(z3l4p2, __m512i, 3, T34, true, 2048);
variant!(z5l4p2, __m512i, 5, T54, true, 2048);
variant!(z5l5p2, __m512i, 5, T55, true, 2048);
variant!(z3e5, __m512i, 3, T35, false);
variant!(z3e4, __m512i, 3, T34, false);
variant!(z5e5, __m512i, 5, T55, false);
variant!(z5e4, __m512i, 5, T54, false);
variant!(z2e6, __m512i, 2, T26, false);
variant!(z2e8, __m512i, 2, T28, false);
variant!(y5e5, __m256i, 5, T55, false);
variant!(y5e4, __m256i, 5, T54, false);
variant!(z4e5, __m512i, 4, T45, false);
variant!(z4e5b, __m512i, 4, T45B, false);
variant!(z4e6, __m512i, 4, T46, false);
variant!(z4e4, __m512i, 4, T54, false);
variant!(y4e5, __m256i, 4, T45, false);
variant!(y4e5b, __m256i, 4, T45B, false);
variant!(y4e6, __m256i, 4, T46, false);
variant!(y4e4, __m256i, 4, T54, false);
variant!(y4l5, __m256i, 4, T45, true);
// Timing only: wrong CRCs.
variant!(e1, __m256i, 2, T25, exp 1);
variant!(e2, __m256i, 2, T25, exp 2);
variant!(e4, __m256i, 2, T25, exp 4);
variant!(e8, __m256i, 2, T25, exp 8);
variant!(e12, __m256i, 2, T25, exp 12);
variant!(xa, __m256i, 2, T25, true, 0, skew 0b11111);
variant!(xm, __m256i, 2, T25, true, 0, skew 0b10101);
variant!(xm2, __m256i, 2, T25, true, 0, skew 0b00110);

pub fn registry() -> Vec<(&'static str, fn(u32, &[u8]) -> u32, usize)> {
    vec![
        ("y2e5", y2e5::safe, 0),
        ("y2l5", y2l5::safe, 0),
        ("y2l6", y2l6::safe, 0),
        ("y3e5", y3e5::safe, 0),
        ("y3l5", y3l5::safe, 0),
        ("y3l4", y3l4::safe, 0),
        ("z2e5", z2e5::safe, 0),
        ("z2l5", z2l5::safe, 0),
        ("z2l6", z2l6::safe, 0),
        ("z2l8", z2l8::safe, 0),
        ("z3l5", z3l5::safe, 0),
        ("y2l5p1", y2l5p1::safe, 0),
        ("y2l5p4", y2l5p4::safe, 0),
        ("y3l5p1", y3l5p1::safe, 0),
        ("y3l5p4", y3l5p4::safe, 0),
        ("y3l4p1", y3l4p1::safe, 0),
        ("z2l5p2", z2l5p2::safe, 0),
        ("z2l5p8", z2l5p8::safe, 0),
        ("z3l5p2", z3l5p2::safe, 0),
        ("y2q5", y2q5::safe, 0),
        ("y2q6", y2q6::safe, 0),
        ("y3q5", y3q5::safe, 0),
        ("y3q4", y3q4::safe, 0),
        ("z2q5", z2q5::safe, 0),
        ("z2q6", z2q6::safe, 0),
        ("z2q8", z2q8::safe, 0),
        ("z3q5", z3q5::safe, 0),
        ("e1", e1::safe, 0),
        ("e2", e2::safe, 0),
        ("e4", e4::safe, 0),
        ("e8", e8::safe, 0),
        ("e12", e12::safe, 0),
        ("y5l4", y5l4::safe, 0),
        ("y5l5", y5l5::safe, 0),
        ("z5l4", z5l4::safe, 0),
        ("z5l5", z5l5::safe, 0),
        ("z2l8p2", z2l8p2::safe, 0),
        ("z2l6p2", z2l6p2::safe, 0),
        ("z2l8p4", z2l8p4::safe, 0),
        ("y5l4p2", y5l4p2::safe, 0),
        ("y5l5p2", y5l5p2::safe, 0),
        ("z2e8p2", z2e8p2::safe, 0),
        ("y5e4p2", y5e4p2::safe, 0),
        ("z3l4p2", z3l4p2::safe, 0),
        ("z5l4p2", z5l4p2::safe, 0),
        ("z5l5p2", z5l5p2::safe, 0),
        ("z3e5", z3e5::safe, 0),
        ("z3e4", z3e4::safe, 0),
        ("z5e5", z5e5::safe, 0),
        ("z5e4", z5e4::safe, 0),
        ("z2e6", z2e6::safe, 0),
        ("z2e8", z2e8::safe, 0),
        ("y5e5", y5e5::safe, 0),
        ("y5e4", y5e4::safe, 0),
        ("z4e5", z4e5::safe, 0),
        ("z4e5b", z4e5b::safe, 0),
        ("z4e6", z4e6::safe, 0),
        ("z4e4", z4e4::safe, 0),
        ("y4e5", y4e5::safe, 0),
        ("y4e5b", y4e5b::safe, 0),
        ("y4e6", y4e6::safe, 0),
        ("y4e4", y4e4::safe, 0),
        ("y4l5", y4l5::safe, 0),
        ("xa", xa::safe, 0),
        ("xm", xm::safe, 0),
        ("xm2", xm2::safe, 0),
    ]
}

pub fn mins() -> Vec<(&'static str, usize)> {
    vec![
        ("y2e5", y2e5::MIN),
        ("y2l5", y2l5::MIN),
        ("y2l6", y2l6::MIN),
        ("y3e5", y3e5::MIN),
        ("y3l5", y3l5::MIN),
        ("y3l4", y3l4::MIN),
        ("z2e5", z2e5::MIN),
        ("z2l5", z2l5::MIN),
        ("z2l6", z2l6::MIN),
        ("z2l8", z2l8::MIN),
        ("z3l5", z3l5::MIN),
        ("y2l5p1", y2l5p1::MIN),
        ("y2l5p4", y2l5p4::MIN),
        ("y3l5p1", y3l5p1::MIN),
        ("y3l5p4", y3l5p4::MIN),
        ("y3l4p1", y3l4p1::MIN),
        ("z2l5p2", z2l5p2::MIN),
        ("z2l5p8", z2l5p8::MIN),
        ("z3l5p2", z3l5p2::MIN),
        ("z3l4p2", z3l4p2::MIN),
        ("z5l4p2", z5l4p2::MIN),
        ("z5l5p2", z5l5p2::MIN),
        ("z2e8p2", z2e8p2::MIN),
        ("y5e4p2", y5e4p2::MIN),
        ("z2l8p2", z2l8p2::MIN),
        ("z2l6p2", z2l6p2::MIN),
        ("z2l8p4", z2l8p4::MIN),
        ("y5l4p2", y5l4p2::MIN),
        ("y5l5p2", y5l5p2::MIN),
        ("y5l4", y5l4::MIN),
        ("y5l5", y5l5::MIN),
        ("z5l4", z5l4::MIN),
        ("z5l5", z5l5::MIN),
        ("y2q5", y2q5::MIN),
        ("y2q6", y2q6::MIN),
        ("y3q5", y3q5::MIN),
        ("y3q4", y3q4::MIN),
        ("z2q5", z2q5::MIN),
        ("z2q6", z2q6::MIN),
        ("z2q8", z2q8::MIN),
        ("z3q5", z3q5::MIN),
        ("z3e5", z3e5::MIN),
        ("z3e4", z3e4::MIN),
        ("z5e5", z5e5::MIN),
        ("z5e4", z5e4::MIN),
        ("z2e6", z2e6::MIN),
        ("z2e8", z2e8::MIN),
        ("y5e5", y5e5::MIN),
        ("y5e4", y5e4::MIN),
        ("z4e5", z4e5::MIN),
        ("z4e5b", z4e5b::MIN),
        ("z4e6", z4e6::MIN),
        ("z4e4", z4e4::MIN),
        ("y4e5", y4e5::MIN),
        ("y4e5b", y4e5b::MIN),
        ("y4e6", y4e6::MIN),
        ("y4e4", y4e4::MIN),
        ("y4l5", y4l5::MIN),
    ]
}

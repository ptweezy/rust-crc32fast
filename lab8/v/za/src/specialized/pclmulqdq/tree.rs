// The kernel below follows the structure of libdeflate's `lib/x86/crc32_pclmul_template.h`, which
// carries this notice:
//
// Copyright 2016 Eric Biggers
//
// Permission is hereby granted, free of charge, to any person
// obtaining a copy of this software and associated documentation
// files (the "Software"), to deal in the Software without
// restriction, including without limitation the rights to use,
// copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the
// Software is furnished to do so, subject to the following
// conditions:
//
// The above copyright notice and this permission notice shall be
// included in all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
// EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
// OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
// HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
// WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
// FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
// OTHER DEALINGS IN THE SOFTWARE.

//! Kernels for builds without `fold`: before Rust 1.87, at opt-level `z`, and for long input at 0.
//!
//! `fold_crc` has the structure of libdeflate's `lib/x86/crc32_pclmul_template.h` by Eric Biggers
//! (MIT licensed; its notice is at the top of this file): a main loop over several vector
//! accumulators, a tree of folds (eight vectors to four, two, one, then down to 128 bits) that
//! consumes the leftover input on the way, a final partial block folded with one overlapping load,
//! and a Barrett reduction to the 32-bit CRC. Unlike libdeflate's, the partial block is folded
//! straight into the Barrett reduction's input, alongside its first multiply rather than before it:
//! see `reduce_128_to_crc`. It's written once, for every vector width.
//!
//! Each `unsafe fn` here is unsafe only because it needs the CPU features in its
//! `#[target_feature]` list, or in its caller's.

use super::arch::{self, __m128i};
#[cfg(stable_vpclmulqdq)]
use super::arch::{__m256i, __m512i};
use super::{BARRETT_G, BARRETT_MU};

/// Multipliers for folding a 128-bit lane forward across `D` bits, as `(low, high)`: the lane's low
/// and high 64-bit halves are multiplied by `x^(D+32) mod G(x)` and `x^(D-32) mod G(x)`
/// respectively, bit-reflected, and the products XORed into the lane `D` bits further on.
type Mults = (i64, i64);

/// A `Mults` pair as `Vector::fold` takes it: in every 128-bit lane, `lo` holds the low multiplier
/// in its high half, and `hi` the high one. The compiler reads a constant whose high halves are
/// used straight from memory, but builds one whose low halves alone are used in a general-purpose
/// register and moves it over, two instructions.
struct Mul<V> {
    lo: V,
    hi: V,
}

/// The multipliers for folding across `bits` bits, computed at compile time by
/// `combine::fold_keys`, as the aarch64 kernel's are.
const fn fold_by(bits: u64) -> Mults {
    let keys = crate::combine::fold_keys(bits);
    (keys[0] as i64, keys[1] as i64)
}

const FOLD_128: Mults = fold_by(128);
/// The low half of `fold_by(192)`, for `reduce_128_to_crc`.
const FOLD_192_LOW: i64 = fold_by(192).0;
const FOLD_256: Mults = fold_by(256);
const FOLD_512: Mults = fold_by(512);
const FOLD_1024: Mults = fold_by(1024);
#[cfg(stable_vpclmulqdq)]
const FOLD_2048: Mults = fold_by(2048);
#[cfg(stable_vpclmulqdq)]
const FOLD_4096: Mults = fold_by(4096);

/// SSE kernel: 128-bit `PCLMULQDQ`.
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(super) unsafe fn calculate(crc: u32, data: &[u8]) -> u32 {
    // Below 16 bytes there isn't even a single full block to load, so use the scalar fallback.
    if data.len() < 16 {
        return crate::baseline::update_short(crc, data);
    }
    // On Windows, `xmm6` to `xmm15` are callee-saved, and the main loop's eight accumulators need
    // them, so a function that holds that loop saves and restores them on every call, however short
    // the input. There the loop gets a function of its own, which shorter inputs don't call.
    #[cfg(windows)]
    if data.len() >= 8 * 16 {
        return calculate_long(crc, data);
    }
    fold_crc::<__m128i>(crc, data)
}

/// `calculate` for inputs of 128 bytes and more, on Windows: see there.
#[cfg(windows)]
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
unsafe fn calculate_long(crc: u32, data: &[u8]) -> u32 {
    fold_crc::<__m128i>(crc, data)
}

/// `AVX2` kernel: 256-bit `VPCLMULQDQ`, folding two 128-bit lanes per instruction.
#[cfg(stable_vpclmulqdq)]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
pub(super) unsafe fn calculate_avx2(crc: u32, data: &[u8]) -> u32 {
    #[cfg(opt_level_0)]
    return {
        // `fold_crc` with as few calls as there can be, as each takes longer than a multiply:
        // patterns give the vectors of the input, and the tables take what's left. The XORs are of
        // floats. Those of integers convert their operands in functions without AVX, which copy 16
        // bytes at a time, and the next load of all 32 waits for both stores.
        use arch::{_mm256_castps_si256 as ints, _mm256_castsi256_ps as floats, _mm256_xor_ps};
        macro_rules! load {
            ($bytes:ident) => {
                floats(arch::_mm256_lddqu_si256(
                    $bytes as *const [u8; 32] as *const __m256i,
                ))
            };
        }
        macro_rules! fold {
            ($v:expr, $next:expr, $m:expr) => {{
                let v = ints($v);
                let low = floats(arch::_mm256_clmulepi64_epi128(v, $m.lo, 0x10));
                let high = floats(arch::_mm256_clmulepi64_epi128(v, $m.hi, 0x11));
                _mm256_xor_ps(_mm256_xor_ps($next, low), high)
            }};
        }
        let (blocks, rest) = data.split_at(data.len() / 128 * 128);
        let [a, b, c, d, vectors @ ..] = blocks.as_chunks::<32>().0 else {
            return crate::baseline::update_fast_16(crc, data);
        };
        let mut vectors = vectors;
        let m = __m256i::splat(__m256i::M4);
        let mut v0 = _mm256_xor_ps(load!(a), floats(__m256i::from_u32(!crc)));
        let (mut v1, mut v2, mut v3) = (load!(b), load!(c), load!(d));
        while let [a, b, c, d, more @ ..] = vectors {
            v0 = fold!(v0, load!(a), m);
            v1 = fold!(v1, load!(b), m);
            v2 = fold!(v2, load!(c), m);
            v3 = fold!(v3, load!(d), m);
            vectors = more;
        }
        let m = __m256i::splat(__m256i::M1);
        let v = fold!(fold!(fold!(v0, v1, m), v2, m), v3, m);
        let crc = reduce_128_to_crc(ints(v).reduce(&mut &[][..]), blocks, 0);
        crate::baseline::update_fast_16(crc, rest)
    };
    #[cfg(not(opt_level_0))]
    {
        if data.len() < 16 {
            return crate::baseline::update_short(crc, data);
        }
        fold_crc::<__m256i>(crc, data)
    }
}

/// `AVX-512` kernel: 512-bit `VPCLMULQDQ`, folding four 128-bit lanes per instruction. `data` is
/// at least 16 bytes long.
#[cfg(stable_vpclmulqdq)]
#[allow(clippy::incompatible_msrv)] // intrinsics are gated to rustc >= 1.89 by build.rs
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl")]
pub(super) unsafe fn calculate_avx512(crc: u32, data: &[u8]) -> u32 {
    fold_crc::<__m512i>(crc, data)
}

/// A vector of one or more 128-bit lanes for `fold_crc`.
///
/// Every method must be inlined into the kernels. `load` and `splat` are `inline(always)`, which
/// opt-level `z` needs and which rules out `target_feature`; the kernels enable what they need. The
/// others enable the features of their width, without which opt-level `z` and rustc 1.87 leave the
/// multiplies as calls.
trait Vector: Copy {
    /// Width in bytes.
    const LEN: usize;
    /// Whether the main loop folds eight accumulators rather than four. Eight 128-bit lanes keep
    /// the multiplier busy where a multiply takes seven cycles, as on Skylake and its derivatives.
    /// Four wider vectors hold as many lanes or more, and with them the leftover input takes one
    /// level less of the tree.
    const EIGHT: bool = Self::LEN == 16;
    /// Multipliers for folding across one, two, four, and eight vectors.
    const M1: Mults;
    const M2: Mults;
    const M4: Mults;
    const M8: Mults;

    /// Loads the `i`-th `LEN` bytes of `a`.
    unsafe fn load(a: &[u8], i: usize) -> Self;
    /// A vector whose low 32 bits are `x` and whose other bits are zero.
    unsafe fn from_u32(x: u32) -> Self;
    /// The low 128 bits.
    unsafe fn low(self) -> __m128i;
    unsafe fn xor(self, other: Self) -> Self;
    /// `m` for `fold`, in every 128-bit lane.
    unsafe fn splat(m: Mults) -> Mul<Self>;
    /// Folds each lane of `self` forward by the distance `m` was computed for, and adds the
    /// result to `dst`.
    unsafe fn fold(self, dst: Self, m: &Mul<Self>) -> Self;
    /// Folds the lanes together into one. `rest` is shorter than `LEN`; any whole 16-byte blocks
    /// in it are folded in on the way, leaving fewer than 16 bytes.
    unsafe fn reduce(self, rest: &mut &[u8]) -> __m128i;
}

// SSE2 is enabled for the whole build (`specialized/mod.rs` only compiles this module when it is),
// so the methods that need nothing more enable nothing.
impl Vector for __m128i {
    const LEN: usize = 16;
    const M1: Mults = FOLD_128;
    const M2: Mults = FOLD_256;
    const M4: Mults = FOLD_512;
    const M8: Mults = FOLD_1024;

    #[inline(always)]
    unsafe fn load(a: &[u8], i: usize) -> Self {
        let a = a.get(i * 16..(i + 1) * 16).unwrap();
        arch::_mm_loadu_si128(a.as_ptr() as *const __m128i)
    }

    #[inline]
    unsafe fn from_u32(x: u32) -> Self {
        arch::_mm_cvtsi32_si128(x as i32)
    }

    #[inline]
    unsafe fn low(self) -> __m128i {
        self
    }

    #[inline]
    unsafe fn xor(self, other: Self) -> Self {
        arch::_mm_xor_si128(self, other)
    }

    #[inline(always)]
    unsafe fn splat(m: Mults) -> Mul<Self> {
        Mul {
            lo: arch::_mm_set_epi64x(m.0, m.1),
            hi: arch::_mm_set_epi64x(m.1, m.0),
        }
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq")]
    unsafe fn fold(self, dst: Self, m: &Mul<Self>) -> Self {
        let lo = arch::_mm_clmulepi64_si128(self, m.lo, 0x10);
        let hi = arch::_mm_clmulepi64_si128(self, m.hi, 0x11);
        arch::_mm_xor_si128(arch::_mm_xor_si128(dst, lo), hi)
    }

    #[inline(always)]
    unsafe fn reduce(self, _rest: &mut &[u8]) -> __m128i {
        self
    }
}

#[cfg(stable_vpclmulqdq)]
#[allow(clippy::incompatible_msrv)] // intrinsics are gated to rustc >= 1.89 by build.rs
impl Vector for __m256i {
    const LEN: usize = 32;
    const M1: Mults = FOLD_256;
    const M2: Mults = FOLD_512;
    const M4: Mults = FOLD_1024;
    const M8: Mults = FOLD_2048;

    #[inline(always)]
    unsafe fn load(a: &[u8], i: usize) -> Self {
        let a = a.get(i * 32..(i + 1) * 32).unwrap();
        arch::_mm256_loadu_si256(a.as_ptr() as *const __m256i)
    }

    #[inline]
    #[target_feature(enable = "avx")]
    unsafe fn from_u32(x: u32) -> Self {
        arch::_mm256_setr_epi32(x as i32, 0, 0, 0, 0, 0, 0, 0)
    }

    #[inline]
    #[target_feature(enable = "avx")]
    unsafe fn low(self) -> __m128i {
        arch::_mm256_castsi256_si128(self)
    }

    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn xor(self, other: Self) -> Self {
        arch::_mm256_xor_si256(self, other)
    }

    #[inline(always)]
    unsafe fn splat(m: Mults) -> Mul<Self> {
        Mul {
            lo: arch::_mm256_set_epi64x(m.0, m.1, m.0, m.1),
            hi: arch::_mm256_set_epi64x(m.1, m.0, m.1, m.0),
        }
    }

    #[inline]
    #[target_feature(enable = "avx2", enable = "vpclmulqdq")]
    unsafe fn fold(self, dst: Self, m: &Mul<Self>) -> Self {
        let lo = arch::_mm256_clmulepi64_epi128(self, m.lo, 0x10);
        let hi = arch::_mm256_clmulepi64_epi128(self, m.hi, 0x11);
        arch::_mm256_xor_si256(arch::_mm256_xor_si256(dst, lo), hi)
    }

    #[inline(always)]
    unsafe fn reduce(self, rest: &mut &[u8]) -> __m128i {
        let m = __m128i::splat(FOLD_128);
        let hi = arch::_mm256_extracti128_si256(self, 1);
        let mut x = self.low().fold(hi, &m);
        if rest.len() >= 16 {
            x = x.fold(__m128i::load(rest, 0), &m);
            *rest = skip(rest, 16);
        }
        x
    }
}

#[cfg(stable_vpclmulqdq)]
#[allow(clippy::incompatible_msrv)] // intrinsics are gated to rustc >= 1.89 by build.rs
impl Vector for __m512i {
    const LEN: usize = 64;
    const M1: Mults = FOLD_512;
    const M2: Mults = FOLD_1024;
    const M4: Mults = FOLD_2048;
    const M8: Mults = FOLD_4096;

    #[inline(always)]
    unsafe fn load(a: &[u8], i: usize) -> Self {
        let a = a.get(i * 64..(i + 1) * 64).unwrap();
        arch::_mm512_loadu_si512(a.as_ptr() as *const _)
    }

    #[inline]
    #[target_feature(enable = "avx512f")]
    unsafe fn from_u32(x: u32) -> Self {
        arch::_mm512_setr_epi32(x as i32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    }

    #[inline]
    #[target_feature(enable = "avx512f")]
    unsafe fn low(self) -> __m128i {
        arch::_mm512_castsi512_si128(self)
    }

    #[inline]
    #[target_feature(enable = "avx512f")]
    unsafe fn xor(self, other: Self) -> Self {
        arch::_mm512_xor_si512(self, other)
    }

    #[inline(always)]
    unsafe fn splat(m: Mults) -> Mul<Self> {
        Mul {
            lo: arch::_mm512_set_epi64(m.0, m.1, m.0, m.1, m.0, m.1, m.0, m.1),
            hi: arch::_mm512_set_epi64(m.1, m.0, m.1, m.0, m.1, m.0, m.1, m.0),
        }
    }

    #[inline]
    #[target_feature(enable = "avx512f", enable = "vpclmulqdq")]
    unsafe fn fold(self, dst: Self, m: &Mul<Self>) -> Self {
        let lo = arch::_mm512_clmulepi64_epi128(self, m.lo, 0x10);
        let hi = arch::_mm512_clmulepi64_epi128(self, m.hi, 0x11);
        arch::_mm512_xor_si512(arch::_mm512_xor_si512(dst, lo), hi)
    }

    #[inline(always)]
    unsafe fn reduce(self, rest: &mut &[u8]) -> __m128i {
        let m = __m256i::splat(FOLD_256);
        let lo = arch::_mm512_castsi512_si256(self);
        let hi = arch::_mm512_extracti64x4_epi64(self, 1);
        let mut y = lo.fold(hi, &m);
        if rest.len() >= 32 {
            y = y.fold(__m256i::load(rest, 0), &m);
            *rest = skip(rest, 32);
        }
        y.reduce(rest)
    }
}

/// Computes the CRC of `data`, which must be at least 16 bytes long, folding it with `V`-wide
/// vectors.
///
/// Long inputs run through a main loop over eight accumulators, or four (see `Vector::EIGHT`).
/// Every shorter input, and the leftover of a longer one, enters the tree of folds at the level its
/// length calls for: each level halves the number of accumulators, then folds in one more group of
/// vectors if that many bytes remain. So the leftover is consumed a group at a time instead of a
/// 16-byte block at a time.
///
/// A level could instead fold its first half straight past the second into the group, so that the
/// two folds run side by side. That is faster when the branch on the length is predicted, but
/// slower when it isn't, as with lengths that vary from call to call: the fold before the branch
/// here is already done when a mispredicted branch resolves, while a fold after it would only
/// start then.
///
/// It is `#[inline(always)]` because it has no target features of its own: it takes those of the
/// kernel it is inlined into, which lets the `Vector` methods be inlined in turn.
#[inline(always)]
unsafe fn fold_crc<V: Vector>(crc: u32, data: &[u8]) -> u32 {
    debug_assert!(data.len() >= 16);
    let len = V::LEN;
    let mut rest = data;
    let init = V::from_u32(!crc);

    let x = if data.len() >= len {
        let first = V::load(rest, 0).xor(init);
        let v = if data.len() >= 2 * len {
            let (mut v0, v1) = if data.len() >= 4 * len {
                let mut v0 = first;
                let mut v1 = V::load(rest, 1);
                let mut v2 = V::load(rest, 2);
                let mut v3 = V::load(rest, 3);
                rest = skip(rest, 4 * len);

                if !V::EIGHT {
                    // The main loop, over four accumulators.
                    let m4 = V::splat(V::M4);
                    while rest.len() >= 4 * len {
                        v0 = v0.fold(V::load(rest, 0), &m4);
                        v1 = v1.fold(V::load(rest, 1), &m4);
                        v2 = v2.fold(V::load(rest, 2), &m4);
                        v3 = v3.fold(V::load(rest, 3), &m4);
                        rest = skip(rest, 4 * len);
                    }
                } else if rest.len() >= 4 * len {
                    // The main loop, over eight accumulators.
                    let mut v4 = V::load(rest, 0);
                    let mut v5 = V::load(rest, 1);
                    let mut v6 = V::load(rest, 2);
                    let mut v7 = V::load(rest, 3);
                    rest = skip(rest, 4 * len);

                    let m8 = V::splat(V::M8);
                    while rest.len() >= 8 * len {
                        v0 = v0.fold(V::load(rest, 0), &m8);
                        v1 = v1.fold(V::load(rest, 1), &m8);
                        v2 = v2.fold(V::load(rest, 2), &m8);
                        v3 = v3.fold(V::load(rest, 3), &m8);
                        v4 = v4.fold(V::load(rest, 4), &m8);
                        v5 = v5.fold(V::load(rest, 5), &m8);
                        v6 = v6.fold(V::load(rest, 6), &m8);
                        v7 = v7.fold(V::load(rest, 7), &m8);
                        rest = skip(rest, 8 * len);
                    }

                    // Eight accumulators to four.
                    let m4 = V::splat(V::M4);
                    v0 = v0.fold(v4, &m4);
                    v1 = v1.fold(v5, &m4);
                    v2 = v2.fold(v6, &m4);
                    v3 = v3.fold(v7, &m4);
                    if rest.len() >= 4 * len {
                        v0 = v0.fold(V::load(rest, 0), &m4);
                        v1 = v1.fold(V::load(rest, 1), &m4);
                        v2 = v2.fold(V::load(rest, 2), &m4);
                        v3 = v3.fold(V::load(rest, 3), &m4);
                        rest = skip(rest, 4 * len);
                    }
                }

                // Four to two.
                let m2 = V::splat(V::M2);
                v0 = v0.fold(v2, &m2);
                v1 = v1.fold(v3, &m2);
                if rest.len() >= 2 * len {
                    v0 = v0.fold(V::load(rest, 0), &m2);
                    v1 = v1.fold(V::load(rest, 1), &m2);
                    rest = skip(rest, 2 * len);
                }
                (v0, v1)
            } else {
                let v1 = V::load(rest, 1);
                rest = skip(rest, 2 * len);
                (first, v1)
            };

            // Two to one.
            let m1 = V::splat(V::M1);
            v0 = v0.fold(v1, &m1);
            if rest.len() >= len {
                v0 = v0.fold(V::load(rest, 0), &m1);
                rest = skip(rest, len);
            }
            v0
        } else {
            rest = skip(rest, len);
            first
        };

        // One vector to 128 bits.
        v.reduce(&mut rest)
    } else {
        // Shorter than one vector (only when `V` is wider than 128 bits): fold 128 bits at a time,
        // which takes no more multiplies.
        let m = __m128i::splat(FOLD_128);
        let mut x = __m128i::load(rest, 0).xor(init.low());
        rest = skip(rest, 16);
        while rest.len() >= 16 {
            x = x.fold(__m128i::load(rest, 0), &m);
            rest = skip(rest, 16);
        }
        x
    };

    reduce_128_to_crc(x, data, rest.len())
}

/// `pshufb` masks for `reduce_128_to_crc`: the 16 bytes from `n` shift a vector left by `16 - n`
/// bytes, and the 16 bytes from `n + 16` shift it right by `n` bytes. A mask byte with its high
/// bit set zeroes its byte. This is libdeflate's `shift_tab` with 0x80 for its 0xff, which `pshufb`
/// and `pblendvb` read the same way.
#[rustfmt::skip]
const SHIFT_MASKS: [u8; 48] = [
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
];

/// Finishes a fold: `x` is `input` folded up to its last `n` (`< 16`) bytes. Folds those in as a
/// partial block, reduces from 128 to 32 bits with a Barrett reduction, and returns the CRC.
/// `input` is at least 16 bytes long.
#[inline(always)]
unsafe fn reduce_128_to_crc(x: __m128i, input: &[u8], n: usize) -> u32 {
    debug_assert!(n < 16);
    let m = __m128i::splat(FOLD_128);

    // Reduce the 128-bit message polynomial to its CRC: multiply by `x^32` and reduce modulo
    // `G(x)`. Fold the low 64 bits (the high-order terms, since the bits are reflected) into the
    // high 64, leaving 96 bits. A Barrett reduction with a 64-bit quotient estimate,
    // `floor(x^95 / G(x))`, takes those to 32 without folding them to 64 first.
    //
    // libdeflate's `crc32_pclmul_template.h` and the Linux kernel's `crc-pclmul-template.S` (with
    // `n=32` and `LSB_CRC=1`) do the same; see there for the math.
    //
    // With a partial block, `y` below is the last 16 bytes of the message, reduced that way, and
    // the `n` bytes before them lie 128 bits ahead: they are folded forward by 128 + 64 bits to
    // meet `y` in the 96-bit form, a multiply that runs alongside the reduction's first one rather
    // than before it. `w` collects what's added to that multiply's product: `y`'s high half,
    // shifted down, and the folded bytes, if any.
    //
    // `w` starts out as it is without a partial block, which replaces it. Made `opaque`, it's
    // computed before the branch, so that the partial block falls through to the code after it.
    // Otherwise the compiler computes it on a path of its own and adds a jump to one of the two.
    let mut y = x;
    let mut w = opaque(arch::_mm_srli_si128(x, 8));

    // Fold a final partial block of `n` (1..=15) bytes. `x` and those bytes are `16 + n` bytes of
    // message: the first `n` are 128 bits ahead of the last 16, as above. The last 16 are
    // the high `16 - n` bytes of `x` followed by the final `n` bytes of the input, which one load
    // ending at the end of `input` reads. That load overlaps bytes already folded in, which the
    // blend drops. `input` is at least 16 bytes long, so it stays in bounds.
    //
    // As `pshufb` masks, `shl` moves the low `n` bytes of `x` to the top and zeroes the rest, and
    // `shr` moves the high `16 - n` bytes of `x` to the bottom. The high bits of `shr` mark the
    // `n` bytes above them, where the blend takes the loaded bytes.
    if n > 0 {
        let n = n & 15; // is `n`, but lets the compiler drop the bounds checks
        let shl = load_16(&SHIFT_MASKS, n);
        let shr = load_16(&SHIFT_MASKS, n + 16);

        let first = arch::_mm_shuffle_epi8(x, shl);
        let tail = load_16(input, input.len() - 16);
        let last = arch::_mm_blendv_epi8(arch::_mm_shuffle_epi8(x, shr), tail, shr);

        // `fold_by(192)`: its low half, and the low half of `FOLD_128`, which is its high half.
        let f = arch::_mm_set_epi64x(FOLD_192_LOW, 0);
        w = arch::_mm_xor_si128(
            arch::_mm_xor_si128(
                arch::_mm_clmulepi64_si128(first, f, 0x10),
                arch::_mm_clmulepi64_si128(first, m.lo, 0x11),
            ),
            arch::_mm_srli_si128(last, 8),
        );
        y = last;
    }
    let x = arch::_mm_xor_si128(w, arch::_mm_clmulepi64_si128(y, m.hi, 0x10));
    // Each Barrett constant in the high half of its vector, for the reason `Mul` gives.
    let t = arch::_mm_clmulepi64_si128(x, arch::_mm_set_epi64x(BARRETT_MU, 0), 0x10);
    let t = arch::_mm_clmulepi64_si128(t, arch::_mm_set_epi64x(BARRETT_G, 0), 0x10);
    !(arch::_mm_extract_epi32(arch::_mm_xor_si128(x, t), 2) as u32)
}

/// Loads the 16 bytes of `a` from byte `at` on. As in `Vector::load` and `skip`, `get` stands in
/// for an index, for which opt-level `z` would call a function.
#[inline(always)]
unsafe fn load_16(a: &[u8], at: usize) -> __m128i {
    arch::_mm_loadu_si128(a.get(at..at + 16).unwrap().as_ptr() as *const __m128i)
}

/// `a` without its first `n` bytes.
#[inline(always)]
fn skip(a: &[u8], n: usize) -> &[u8] {
    a.get(n..).unwrap()
}

/// Returns `x` unchanged, as a value the compiler can't see into, so that it computes it where it
/// is written rather than moving it to where it's used: see `reduce_128_to_crc`. The `asm!`
/// statement is empty and emits no instructions. Miri can't run `asm!`, so there it returns `x`.
#[inline]
#[target_feature(enable = "sse2")]
#[cfg_attr(miri, allow(unused_mut))]
unsafe fn opaque(mut x: __m128i) -> __m128i {
    #[cfg(not(miri))]
    core::arch::asm!("/* {0} */", inout(xmm_reg) x, options(nomem, nostack, preserves_flags));
    x
}

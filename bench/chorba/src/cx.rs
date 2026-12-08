//! Chorba-assisted carry-less-multiply folds for x86-64.
//!
//! The vector kernels are bound by the multiplier: two multiplies per vector of input, at one
//! multiply per cycle (Alder Lake) or per two cycles (Zen 5), while the load ports and XOR units
//! sit half idle. Here every other vector unit `k` (odd `k`) is cancelled instead: it is XORed
//! into the units `k + d` for each `d` in `TAPS`, which leaves the CRC unchanged because
//! `sum_d x^(-U d) = 1 (mod G)` for the unit size `U` (one set works for every power-of-two unit
//! size: squaring is linear in characteristic 2). The taps are odd, so targets are even units,
//! which are never cancelled: a kept unit `t` just XORs in the original input at `t - d` before it
//! is folded. Half the units, half the multiplies; no ring buffer, no stores.
//!
//! The last `D` units can't be cancelled (their targets would be past the end), so the message is
//! split: a main region of 8-unit blocks (4 kept units, 4 accumulators, folded 8 units at a time),
//! then a tail of consecutive units with 4 accumulators, whose even units still take sources from
//! the main region.

use core::arch::x86_64::*;

const POLY: u32 = 0xedb88320;

const fn multiply(a: u32, mut b: u32) -> u32 {
    let mut p = 0u32;
    let mut i = 0;
    while i < 32 {
        p ^= b & ((a >> (31 - i)) & 1).wrapping_neg();
        b = (b >> 1) ^ ((b & 1).wrapping_neg() & POLY);
        i += 1;
    }
    p
}

const fn x8n(len: u64) -> u32 {
    let mut p = 0x8000_0000;
    let mut sq = 0x0080_0000;
    let mut n = len;
    while n != 0 {
        if n & 1 != 0 {
            p = multiply(sq, p);
        }
        sq = multiply(sq, sq);
        n >>= 1;
    }
    p
}

/// Constants that fold a 128-bit lane forward by `bits` bits (crc32fast's `combine::fold_keys`).
pub const fn fold_keys(bits: u64) -> [u64; 2] {
    [
        (x8n((bits + 32) / 8) as u64) << 1,
        (x8n((bits - 32) / 8) as u64) << 1,
    ]
}

pub(crate) const K3K4: [u64; 2] = fold_keys(128);
const F128: [u64; 2] = fold_keys(8 * 128);
const F160: [u64; 2] = fold_keys(8 * 160);
const F192: [u64; 2] = fold_keys(8 * 192);
const F224: [u64; 2] = fold_keys(8 * 224);
const F256: [u64; 2] = fold_keys(8 * 256);
const F320: [u64; 2] = fold_keys(8 * 320);
const F384: [u64; 2] = fold_keys(8 * 384);
const F448: [u64; 2] = fold_keys(8 * 448);
const F512: [u64; 2] = fold_keys(8 * 512);
const BARRETT_MU: i64 = 0xb4e5b025f7011641_u64 as i64;
const BARRETT_G: i64 = 0x1db710641;

#[repr(align(64))]
pub(crate) struct Zero(pub(crate) [u8; 64]);
pub(crate) static ZERO: Zero = Zero([0; 64]);

pub fn upstream(crc: u32, data: &[u8]) -> u32 {
    let mut h = crc32fast::Hasher::new_with_initial(crc);
    h.update(data);
    h.finalize()
}

#[inline(always)]
pub(crate) unsafe fn k128(k: [u64; 2]) -> __m128i {
    _mm_set_epi64x(k[1] as i64, k[0] as i64)
}

#[inline(always)]
pub(crate) unsafe fn fold128(a: __m128i, b: __m128i, k: __m128i) -> __m128i {
    let t1 = _mm_clmulepi64_si128(a, k, 0x00);
    let t2 = _mm_clmulepi64_si128(a, k, 0x11);
    _mm_xor_si128(_mm_xor_si128(b, t1), t2)
}

/// crc32fast's `reduce_128_to_crc`: `x` is `input` folded up to `rest`.
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
pub(crate) unsafe fn reduce_128_to_crc(mut x: __m128i, input: &[u8], mut rest: &[u8]) -> u32 {
    let k3k4 = k128(K3K4);
    while rest.len() >= 16 {
        x = fold128(x, _mm_loadu_si128(rest.as_ptr() as *const __m128i), k3k4);
        rest = &rest[16..];
    }
    let n = rest.len();
    if n > 0 {
        let seq = _mm_setr_epi8(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        let shl = _mm_add_epi8(seq, _mm_set1_epi8(n as i8 - 16));
        let shr = _mm_xor_si128(shl, _mm_set1_epi8(-128));
        let first = _mm_shuffle_epi8(x, shl);
        let tail = _mm_loadu_si128(input[input.len() - 16..].as_ptr() as *const __m128i);
        let last = _mm_blendv_epi8(_mm_shuffle_epi8(x, shr), tail, shr);
        x = fold128(first, last, k3k4);
    }
    let x = _mm_xor_si128(_mm_clmulepi64_si128(x, k3k4, 0x10), _mm_srli_si128(x, 8));
    let barrett = _mm_set_epi64x(BARRETT_G, BARRETT_MU);
    let t = _mm_clmulepi64_si128(x, barrett, 0x00);
    let t = _mm_clmulepi64_si128(t, barrett, 0x10);
    !(_mm_extract_epi32(_mm_xor_si128(x, t), 2) as u32)
}

macro_rules! cx512 {
    ($name:ident, $taps:expr) => {
        pub mod $name {
            use super::*;
            pub const TAPS: [usize; { $taps.len() }] = $taps;
            const D: usize = TAPS[TAPS.len() - 1];
            const _: () = assert!(TAPS[0] >= 8 && TAPS[0] % 2 == 1);
            /// Units in the tail: at least `D`, a multiple of 4.
            const TAIL: usize = (D + 3) / 4 * 4;
            /// Shorter inputs go to crc32fast.
            pub const MIN: usize = 64 * (TAIL + D + 64);

            #[inline(always)]
            unsafe fn ld(p: *const u8) -> __m512i {
                _mm512_loadu_si512(p as *const _)
            }

            #[inline(always)]
            unsafe fn keys(k: [u64; 2]) -> __m512i {
                let (lo, hi) = (k[0] as i64, k[1] as i64);
                _mm512_set_epi64(hi, lo, hi, lo, hi, lo, hi, lo)
            }

            #[inline(always)]
            unsafe fn fold(a: __m512i, b: __m512i, k: __m512i) -> __m512i {
                let t1 = _mm512_clmulepi64_epi128(a, k, 0x00);
                let t2 = _mm512_clmulepi64_epi128(a, k, 0x11);
                _mm512_ternarylogic_epi64(b, t1, t2, 0x96)
            }

            /// Even unit `t` of the main region with its sources; `GUARD`: some may be before 0.
            #[inline(always)]
            unsafe fn kept<const GUARD: bool>(base: *const u8, t: usize) -> __m512i {
                let mut x = ld(base.add(64 * t));
                for d in TAPS {
                    let p = if !GUARD || t >= d { base.add(64 * (t - d)) } else { ZERO.0.as_ptr() };
                    x = _mm512_xor_si512(x, ld(p));
                }
                x
            }

            /// Unit `t` of the tail: an even one takes the sources still in the main region (`< m`).
            #[inline(always)]
            unsafe fn tail(base: *const u8, t: usize, m: usize) -> __m512i {
                let mut x = ld(base.add(64 * t));
                if t % 2 == 0 {
                    for d in TAPS {
                        let p = if t - d < m { base.add(64 * (t - d)) } else { ZERO.0.as_ptr() };
                        x = _mm512_xor_si512(x, ld(p));
                    }
                }
                x
            }

            #[target_feature(enable = "avx512f,avx512vl,vpclmulqdq,pclmulqdq,sse4.1,ssse3,avx2,avx")]
            pub unsafe fn update(crc: u32, data: &[u8]) -> u32 {
                if data.len() < MIN {
                    return upstream(crc, data);
                }
                // Align the units to cache lines, so no load of a unit or a source splits one.
                let head = data.as_ptr().align_offset(64);
                let crc = upstream(crc, &data[..head]);
                let body = &data[head..];
                let base = body.as_ptr();
                let k = body.len() / 64;
                let m = (k - TAIL) / 8 * 8;
                let nb = m / 8;

                // Block 0: no sources yet (the first tap reaches back further than 6 units).
                let init = _mm512_castsi128_si512(_mm_cvtsi32_si128(!crc as i32));
                let mut a0 = _mm512_xor_si512(ld(base), init);
                let mut a1 = ld(base.add(128));
                let mut a2 = ld(base.add(256));
                let mut a3 = ld(base.add(384));

                let km = keys(F512);
                let safe = ((D + 7) / 8).min(nb);
                for b in 1..safe {
                    let t = 8 * b;
                    a0 = fold(a0, kept::<true>(base, t), km);
                    a1 = fold(a1, kept::<true>(base, t + 2), km);
                    a2 = fold(a2, kept::<true>(base, t + 4), km);
                    a3 = fold(a3, kept::<true>(base, t + 6), km);
                }
                for b in safe..nb {
                    let t = 8 * b;
                    a0 = fold(a0, kept::<false>(base, t), km);
                    a1 = fold(a1, kept::<false>(base, t + 2), km);
                    a2 = fold(a2, kept::<false>(base, t + 4), km);
                    a3 = fold(a3, kept::<false>(base, t + 6), km);
                }

                // Into the tail: accumulator i sits at unit m - 8 + 2i, its stream at m + i.
                let mut v0 = fold(a0, tail(base, m, m), keys(F512));
                let mut v1 = fold(a1, tail(base, m + 1, m), keys(F448));
                let mut v2 = fold(a2, tail(base, m + 2, m), keys(F384));
                let mut v3 = fold(a3, tail(base, m + 3, m), keys(F320));
                let nt = (k - m) / 4;
                let kt = keys(F256);
                for c in 1..nt {
                    let t = m + 4 * c;
                    v0 = fold(v0, tail(base, t, m), kt);
                    v1 = fold(v1, tail(base, t + 1, m), kt);
                    v2 = fold(v2, tail(base, t + 2, m), kt);
                    v3 = fold(v3, tail(base, t + 3, m), kt);
                }

                let k3k4 = k128(K3K4);
                let mut x = _mm512_castsi512_si128(v0);
                x = fold128(x, _mm512_extracti32x4_epi32(v0, 1), k3k4);
                x = fold128(x, _mm512_extracti32x4_epi32(v0, 2), k3k4);
                x = fold128(x, _mm512_extracti32x4_epi32(v0, 3), k3k4);
                for v in [v1, v2, v3] {
                    x = fold128(x, _mm512_castsi512_si128(v), k3k4);
                    x = fold128(x, _mm512_extracti32x4_epi32(v, 1), k3k4);
                    x = fold128(x, _mm512_extracti32x4_epi32(v, 2), k3k4);
                    x = fold128(x, _mm512_extracti32x4_epi32(v, 3), k3k4);
                }
                reduce_128_to_crc(x, body, &body[64 * (m + 4 * nt)..])
            }

            pub fn safe(crc: u32, data: &[u8]) -> u32 {
                if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("vpclmulqdq") {
                    unsafe { update(crc, data) }
                } else {
                    upstream(crc, data)
                }
            }
        }
    };
}

macro_rules! cx256 {
    ($name:ident, $taps:expr) => {
        pub mod $name {
            use super::*;
            pub const TAPS: [usize; { $taps.len() }] = $taps;
            const D: usize = TAPS[TAPS.len() - 1];
            const _: () = assert!(TAPS[0] >= 8 && TAPS[0] % 2 == 1);
            const TAIL: usize = (D + 3) / 4 * 4;
            pub const MIN: usize = 32 * (TAIL + D + 64);

            #[inline(always)]
            unsafe fn ld(p: *const u8) -> __m256i {
                _mm256_loadu_si256(p as *const __m256i)
            }

            #[inline(always)]
            unsafe fn keys(k: [u64; 2]) -> __m256i {
                let (lo, hi) = (k[0] as i64, k[1] as i64);
                _mm256_set_epi64x(hi, lo, hi, lo)
            }

            #[inline(always)]
            unsafe fn fold(a: __m256i, b: __m256i, k: __m256i) -> __m256i {
                let t1 = _mm256_clmulepi64_epi128(a, k, 0x00);
                let t2 = _mm256_clmulepi64_epi128(a, k, 0x11);
                _mm256_xor_si256(_mm256_xor_si256(b, t1), t2)
            }

            #[inline(always)]
            unsafe fn kept<const GUARD: bool>(base: *const u8, t: usize) -> __m256i {
                let mut x = ld(base.add(32 * t));
                for d in TAPS {
                    let p = if !GUARD || t >= d { base.add(32 * (t - d)) } else { ZERO.0.as_ptr() };
                    x = _mm256_xor_si256(x, ld(p));
                }
                x
            }

            #[inline(always)]
            unsafe fn tail(base: *const u8, t: usize, m: usize) -> __m256i {
                let mut x = ld(base.add(32 * t));
                if t % 2 == 0 {
                    for d in TAPS {
                        let p = if t - d < m { base.add(32 * (t - d)) } else { ZERO.0.as_ptr() };
                        x = _mm256_xor_si256(x, ld(p));
                    }
                }
                x
            }

            #[target_feature(enable = "avx2,avx,vpclmulqdq,pclmulqdq,sse4.1,ssse3")]
            pub unsafe fn update(crc: u32, data: &[u8]) -> u32 {
                if data.len() < MIN {
                    return upstream(crc, data);
                }
                let head = data.as_ptr().align_offset(32);
                let crc = upstream(crc, &data[..head]);
                let body = &data[head..];
                let base = body.as_ptr();
                let k = body.len() / 32;
                let m = (k - TAIL) / 8 * 8;
                let nb = m / 8;

                let init = _mm256_castsi128_si256(_mm_cvtsi32_si128(!crc as i32));
                let mut a0 = _mm256_xor_si256(ld(base), init);
                let mut a1 = ld(base.add(64));
                let mut a2 = ld(base.add(128));
                let mut a3 = ld(base.add(192));

                let km = keys(F256);
                let safe = ((D + 7) / 8).min(nb);
                for b in 1..safe {
                    let t = 8 * b;
                    a0 = fold(a0, kept::<true>(base, t), km);
                    a1 = fold(a1, kept::<true>(base, t + 2), km);
                    a2 = fold(a2, kept::<true>(base, t + 4), km);
                    a3 = fold(a3, kept::<true>(base, t + 6), km);
                }
                for b in safe..nb {
                    let t = 8 * b;
                    a0 = fold(a0, kept::<false>(base, t), km);
                    a1 = fold(a1, kept::<false>(base, t + 2), km);
                    a2 = fold(a2, kept::<false>(base, t + 4), km);
                    a3 = fold(a3, kept::<false>(base, t + 6), km);
                }

                let mut v0 = fold(a0, tail(base, m, m), keys(F256));
                let mut v1 = fold(a1, tail(base, m + 1, m), keys(F224));
                let mut v2 = fold(a2, tail(base, m + 2, m), keys(F192));
                let mut v3 = fold(a3, tail(base, m + 3, m), keys(F160));
                let nt = (k - m) / 4;
                let kt = keys(F128);
                for c in 1..nt {
                    let t = m + 4 * c;
                    v0 = fold(v0, tail(base, t, m), kt);
                    v1 = fold(v1, tail(base, t + 1, m), kt);
                    v2 = fold(v2, tail(base, t + 2, m), kt);
                    v3 = fold(v3, tail(base, t + 3, m), kt);
                }

                let k3k4 = k128(K3K4);
                let mut x = _mm256_castsi256_si128(v0);
                x = fold128(x, _mm256_extracti128_si256(v0, 1), k3k4);
                for v in [v1, v2, v3] {
                    x = fold128(x, _mm256_castsi256_si128(v), k3k4);
                    x = fold128(x, _mm256_extracti128_si256(v, 1), k3k4);
                }
                reduce_128_to_crc(x, body, &body[32 * (m + 4 * nt)..])
            }

            pub fn safe(crc: u32, data: &[u8]) -> u32 {
                if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("vpclmulqdq") {
                    unsafe { update(crc, data) }
                } else {
                    upstream(crc, data)
                }
            }
        }
    };
}

const T5: [usize; 5] = [31, 177, 295, 327, 363];
const T6: [usize; 6] = [15, 101, 131, 207, 235, 261];
const T8: [usize; 8] = [31, 35, 41, 43, 63, 87, 97, 109];

cx512!(z5, T5);
cx512!(z6, T6);
cx512!(z8, T8);
cx256!(y5, T5);
cx256!(y6, T6);
cx256!(y8, T8);

pub fn registry() -> Vec<(&'static str, fn(u32, &[u8]) -> u32, usize)> {
    vec![
        ("up", upstream, 0),
        ("z5", z5::safe, 0),
        ("z6", z6::safe, 0),
        ("z8", z8::safe, 0),
        ("y5", y5::safe, 0),
        ("y6", y6::safe, 0),
        ("y8", y8::safe, 0),
    ]
}

#[test]
fn keys_match_crc32fast() {
    assert_eq!(fold_keys(128), [0x1751997d0, 0x0ccaa009e]);
    assert_eq!(fold_keys(512), [0x154442bd4, 0x1c6e41596]);
    assert_eq!(fold_keys(2048), [0x11542778a, 0x1322d1430]);
}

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

//! Specialized checksum code for the x86 CPU architecture, based on the efficient algorithm described
//! in the following whitepaper:
//!
//! Gopal, V., Ozturk, E., Guilford, J., Wolrich, G., Feghali, W., Dixon, M., & Karakoyunlu, D. (2009).
//! _Fast CRC computation for generic polynomials using PCLMULQDQ instruction_. Intel.
//! (Mirror link: <https://fossies.org/linux/zlib-ng/doc/crc-pclmulqdq.pdf>, accessed 2024-05-20)
//!
//! Two sets of kernels follow it, and `State::update` picks from them by length:
//!
//! - Those in the module `fold`, in safe code. Each takes a range of lengths with the same work for
//!   all of them, so that the CPU has few branches to guess wrong when lengths vary. `build.rs`
//!   leaves them out before Rust 1.87 and at opt-level `z`.
//! - `fold_crc` in this file, for long input on CPUs that multiply 128 bits at a time, and for every
//!   length in builds without `fold`.
//!
//! `fold_crc` has the structure of libdeflate's `lib/x86/crc32_pclmul_template.h` by Eric Biggers
//! (MIT licensed; its notice is at the top of this file): a main loop over several vector
//! accumulators, a tree of folds (eight vectors to four, two, one, then down to 128 bits) that
//! consumes the leftover input on the way, a final partial block folded with one overlapping load,
//! and a Barrett reduction to the 32-bit CRC. Unlike libdeflate's, the partial block is folded
//! straight into the Barrett reduction's input, alongside its first multiply rather than before it:
//! see `reduce_128_to_crc`. It's written once, for every vector width.
//!
//! On top of 128-bit `PCLMULQDQ`, wider kernels use `VPCLMULQDQ` to fold several independent 128-bit
//! streams per instruction, over 256-bit (`AVX2`) and 512-bit (`AVX-512`) registers. They rely on
//! intrinsics stabilized in Rust 1.89 and are only compiled when the `stable_vpclmulqdq` cfg is set
//! by `build.rs`, leaving the crate MSRV unchanged otherwise. `Kind` says which widths the running
//! CPU gets.
//!
//! Each `unsafe fn` here is unsafe only because it needs the CPU features in its
//! `#[target_feature]` list, or in its caller's. None of them has a memory-safety
//! precondition: every load is bounds-checked.

#[cfg(target_arch = "x86")]
use core::arch::x86 as arch;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64 as arch;
use core::sync::atomic::{AtomicU8, Ordering};

use arch::__m128i;
#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
use arch::{__m256i, __m512i};

use super::Sum;

/// The kernels in safe code: from a CRC to a CRC, and into an accumulator.
#[cfg(safe_arch_intrinsics)]
mod fold;

/// Input that a kernel has folded into 128 bits and not reduced to a CRC. Only `State::update`
/// makes one, and takes it back to fold more input into or to reduce.
#[cfg(safe_arch_intrinsics)]
#[derive(Clone, Copy)]
pub struct Acc(fold::Passed);

/// Without the fold kernels, nothing makes an accumulator.
#[cfg(not(safe_arch_intrinsics))]
#[derive(Clone, Copy)]
pub enum Acc {}

/// The vector widths to use, chosen once from the CPU's features, vendor and model.
///
/// The values are the codes of `CACHE`, which keeps 0 for "not detected yet" and 1 for no kind, so
/// decoding one is a range check. In this order, `xmm` is one compare. The kernels are picked by
/// `xmm`, `zmm` and the length rather than by a match on every kind, which the compiler might turn
/// into a jump table: that is slower, above all after other work.
#[derive(Clone, Copy)]
#[cfg_attr(test, derive(Debug, PartialEq))]
#[repr(u8)]
enum Kind {
    /// 128-bit `PCLMULQDQ`.
    Sse = 2,
    /// `Sse` with AVX, which takes fewer instructions for the same multiplies.
    #[cfg(safe_arch_intrinsics)]
    Avx = 3,
    /// As `Avx512`, with 128-bit vectors instead of 256-bit ones, for Intel's Ice Lake family.
    #[cfg(stable_vpclmulqdq)]
    Avx512IceLake = 4,
    /// 256-bit `VPCLMULQDQ`, and 512-bit with `AVX-512` for longer input.
    #[cfg(stable_vpclmulqdq)]
    Avx512 = 5,
    /// As `Avx512`, with 512-bit vectors for shorter inputs, for AMD CPUs.
    #[cfg(stable_vpclmulqdq)]
    Avx512Amd = 6,
    /// 256-bit `VPCLMULQDQ`.
    #[cfg(stable_vpclmulqdq)]
    Avx2 = 7,
}

impl Kind {
    /// Encodes `kind` for `CACHE`, which reserves 0 for "not detected yet".
    #[inline]
    fn encode(kind: Option<Kind>) -> u8 {
        kind.map_or(1, |kind| kind as u8)
    }

    /// Decodes what `encode` returned.
    #[inline]
    fn decode(code: u8) -> Option<Kind> {
        match code {
            2 => Some(Kind::Sse),
            #[cfg(safe_arch_intrinsics)]
            3 => Some(Kind::Avx),
            #[cfg(stable_vpclmulqdq)]
            4 => Some(Kind::Avx512IceLake),
            #[cfg(stable_vpclmulqdq)]
            5 => Some(Kind::Avx512),
            #[cfg(stable_vpclmulqdq)]
            6 => Some(Kind::Avx512Amd),
            #[cfg(stable_vpclmulqdq)]
            7 => Some(Kind::Avx2),
            _ => {
                debug_assert_eq!(code, 1, "code from `encode` has no `decode` arm");
                None
            }
        }
    }

    /// Whether this kind's vectors narrower than 512 bits are 128-bit.
    #[inline]
    fn xmm(self) -> bool {
        #[cfg(stable_vpclmulqdq)]
        return self as u8 <= Kind::Avx512IceLake as u8;
        #[cfg(not(stable_vpclmulqdq))]
        true
    }

    /// The least input that takes 512-bit vectors; `usize::MAX` for kinds without them.
    #[cfg(stable_vpclmulqdq)]
    #[inline]
    fn min_zmm_bytes(self) -> usize {
        match self {
            Kind::Avx512 | Kind::Avx512IceLake => MIN_ZMM_BYTES,
            Kind::Avx512Amd => MIN_ZMM_BYTES_AMD,
            _ => usize::MAX,
        }
    }

    /// Picks the vector widths for this CPU's vendor and model, which take CPUID to tell apart:
    /// replaces the widest kind its features allow (`State::features`) by the one `policy` names.
    #[cfg(stable_vpclmulqdq)]
    #[inline]
    fn refine(self) -> Self {
        if !CPUID_USABLE || matches!(self, Kind::Sse) {
            return self;
        }
        let vendor = vendor();
        let signature = if vendor == INTEL { signature() } else { 0 };
        self.policy(vendor, signature)
    }

    /// The kind `refine` picks for a CPU whose features allow `self`, whose vendor is `vendor`
    /// (see `AMD` and `INTEL`), and whose family and model are in `signature`, the `EAX` of CPUID
    /// leaf 1 (only read for Intel CPUs).
    #[cfg(stable_vpclmulqdq)]
    fn policy(self, vendor: [u32; 3], signature: u32) -> Self {
        let ice_lake = vendor == INTEL && is_ice_lake_model(signature);
        match self {
            Kind::Avx512 if vendor == AMD => Kind::Avx512Amd,
            Kind::Avx512 if ice_lake => Kind::Avx512IceLake,
            // The Ice Lake family without `AVX-512`, or where it is hidden: 256-bit vectors would be
            // the slow choice at every length, as for `Avx512IceLake` below 2 KiB, and 512-bit ones
            // aren't available.
            #[cfg(safe_arch_intrinsics)]
            Kind::Avx2 if ice_lake => Kind::Avx,
            #[cfg(not(safe_arch_intrinsics))]
            Kind::Avx2 if ice_lake => Kind::Sse,
            other => other,
        }
    }
}

/// Whether this build can run CPUID, which `Kind::refine` needs to tell CPU vendors and models
/// apart. Inside an SGX enclave the instruction faults (and `__cpuid` panics), and Miri can't run
/// it; there the widest kernel the features allow is used as is.
const CPUID_USABLE: bool = !cfg!(any(target_env = "sgx", miri));

/// Whether `State::detect` caches its answer. Without `std` the features are known at compile time,
/// so the answer is a constant unless it takes CPUID: unless they allow a kernel that
/// `Kind::refine` may replace.
const CACHED: bool = cfg!(feature = "std")
    || CPUID_USABLE
        && cfg!(all(
            stable_vpclmulqdq,
            target_feature = "avx2",
            target_feature = "vpclmulqdq"
        ));

/// The CPU's vendor, as CPUID leaf 0 reports it in `EBX`, `EDX` and `ECX`.
#[cfg(stable_vpclmulqdq)]
#[allow(unused_unsafe)] // `__cpuid` is a safe function on newer toolchains
fn vendor() -> [u32; 3] {
    // SAFETY: Only called when `CPUID_USABLE`, for CPUs with AVX2, which all have the CPUID
    // instruction.
    let leaf = unsafe { arch::__cpuid(0) };
    [leaf.ebx, leaf.edx, leaf.ecx]
}

/// The CPU's family, model and stepping: the `EAX` of CPUID leaf 1.
#[cfg(stable_vpclmulqdq)]
#[allow(unused_unsafe)] // `__cpuid` is a safe function on newer toolchains
fn signature() -> u32 {
    // SAFETY: As for `vendor`.
    unsafe { arch::__cpuid(1) }.eax
}

// The values of `vendor` that `Kind::policy` tells apart.
#[cfg(stable_vpclmulqdq)]
const AMD: [u32; 3] = [le(*b"Auth"), le(*b"enti"), le(*b"cAMD")];
#[cfg(stable_vpclmulqdq)]
const INTEL: [u32; 3] = [le(*b"Genu"), le(*b"ineI"), le(*b"ntel")];

/// Four bytes of a vendor string, as CPUID returns them in a register.
#[cfg(stable_vpclmulqdq)]
const fn le(bytes: [u8; 4]) -> u32 {
    u32::from_le_bytes(bytes)
}

/// Whether `signature` (see `signature`) names an Intel Ice Lake or one of its derivatives, Tiger
/// Lake and Rocket Lake. There a 256-bit carry-less multiply takes three micro-ops and runs at half
/// the rate of a 128-bit one, so 256-bit vectors fold no more bytes per cycle and cost more per
/// call. On Ice Lake, 128-bit vectors are faster than 256-bit ones at every length below 2 KiB, and
/// three times as fast for a 1 KiB CRC that follows a millisecond of other work.
///
/// On Emerald Rapids and Granite Rapids, where that multiply is one micro-op, 256-bit vectors are
/// up to twice as fast as 128-bit ones.
///
/// A virtual machine reports the model its host chooses to show, which need not be the host's own:
/// a guest shown an Ice Lake model on a newer host gets the Ice Lake kernel, and one shown a newer
/// model on an Ice Lake host doesn't.
#[cfg(stable_vpclmulqdq)]
fn is_ice_lake_model(signature: u32) -> bool {
    let family = (signature >> 8) & 0xf;
    let model = ((signature >> 4) & 0xf) | ((signature >> 12) & 0xf0);
    // Ice Lake (106, 108, 125, 126, 157), Tiger Lake (140, 141) and Rocket Lake (167), and 134,
    // which QEMU's `Icelake-Server` CPU model reports up to its version 3 (the unversioned name's
    // default). The CPUs that report model 134 themselves, Snow Ridge, have neither AVX2 nor
    // AVX-512, so they never get here.
    family == 6 && matches!(model, 106 | 108 | 125 | 126 | 134 | 140 | 141 | 157 | 167)
}

/// Whether the CPU has `feature`: detected at run time with `std`, known at compile time without.
macro_rules! has {
    ($feature:tt) => {{
        #[cfg(feature = "std")]
        let has = is_x86_feature_detected!($feature);
        #[cfg(not(feature = "std"))]
        let has = cfg!(target_feature = $feature);
        has
    }};
}

#[derive(Clone, Copy)]
pub struct State {
    kind: Kind,
}

/// What `State::detect` found: 0 = not detected yet, else `Kind::encode` of the result. Racing
/// threads store the same value, so relaxed ordering is enough.
static CACHE: AtomicU8 = AtomicU8::new(0);

impl State {
    /// The least input that counts as long: one vector. A `Hasher` folds shorter input only where
    /// that takes less time. Without the fold kernels, it folds none.
    pub const MIN_FOLD_BYTES: usize = if cfg!(safe_arch_intrinsics) {
        16
    } else {
        usize::MAX
    };

    /// The kernel for this CPU, if any. Finding it takes up to nine feature checks, each a load
    /// and a branch, and CPUID on CPUs with `AVX2` and `VPCLMULQDQ`, which is slow in a virtual
    /// machine. Every new CRC asks, so the answer is cached (see `CACHED`): after the first call,
    /// this is one load.
    #[inline]
    fn detect() -> Option<Kind> {
        if !CACHED {
            return Self::features();
        }
        let code = match CACHE.load(Ordering::Relaxed) {
            0 => {
                let code = Kind::encode(Self::detect_uncached());
                CACHE.store(code, Ordering::Relaxed);
                code
            }
            code => code,
        };
        Kind::decode(code)
    }

    #[cold]
    fn detect_uncached() -> Option<Kind> {
        let kind = Self::features();
        #[cfg(stable_vpclmulqdq)]
        let kind = kind.map(Kind::refine);
        kind
    }

    /// The widest kind the CPU's features allow, before `Kind::refine`.
    #[inline]
    fn features() -> Option<Kind> {
        if has!("pclmulqdq") && has!("sse2") && has!("sse4.1") && has!("ssse3") {
            #[cfg(stable_vpclmulqdq)]
            if has!("avx2") && has!("vpclmulqdq") {
                // `AVX-512VL` comes with every CPU that has `AVX-512F` and `VPCLMULQDQ`, and lets
                // the kernel use `AVX-512` instructions on 256-bit vectors.
                if has!("avx512f") && has!("avx512vl") {
                    return Some(Kind::Avx512);
                }
                return Some(Kind::Avx2);
            }
            #[cfg(safe_arch_intrinsics)]
            if has!("avx") {
                return Some(Kind::Avx);
            }
            return Some(Kind::Sse);
        }

        None
    }

    #[inline]
    pub fn new() -> Option<Self> {
        // SAFETY: `detect` only returns a `Kind` whose instructions the CPU supports.
        Self::detect().map(|kind| Self { kind })
    }

    /// What `new` returns, if this process has detected it before, without stopping to detect:
    /// that takes a call, and code that makes a call saves registers for it on every path.
    #[inline]
    pub fn peek() -> Option<Option<Self>> {
        if !CACHED {
            return Some(Self::new());
        }
        match CACHE.load(Ordering::Relaxed) {
            0 => None,
            code => Some(Kind::decode(code).map(|kind| Self { kind })),
        }
    }

    /// Calls `f` with a `State` for every kind the CPU supports, the narrower ones included, so
    /// that tests and the fuzz target run each of them.
    pub fn for_each_supported(mut f: impl FnMut(Self)) {
        // SAFETY: Every kind passed on uses a subset of the features of the widest kind that
        // `features` found.
        let widest = match Self::features() {
            Some(kind) => kind,
            None => return,
        };
        f(Self { kind: Kind::Sse });
        #[cfg(safe_arch_intrinsics)]
        if !matches!(widest, Kind::Sse) {
            f(Self { kind: Kind::Avx });
        }
        #[cfg(stable_vpclmulqdq)]
        if !widest.xmm() {
            f(Self { kind: Kind::Avx2 });
        }
        #[cfg(stable_vpclmulqdq)]
        if matches!(widest, Kind::Avx512) {
            for kind in [Kind::Avx512, Kind::Avx512Amd, Kind::Avx512IceLake] {
                f(Self { kind });
            }
        }
        let _ = widest;
    }

    /// Takes `buf` after the input that `sum` holds, and returns what holds both: a CRC, or with
    /// `fold` an accumulator, which leaves out the reduction that the next input would wait for.
    /// The first input goes into an accumulator only where that takes no multiply.
    ///
    /// The accumulator goes in and out by value: a pointer into a `Hasher` would keep the whole
    /// `Hasher` in memory, and a `fold::Passed` goes in registers.
    ///
    /// This is always inline, so that what the caller knows of `sum`, `fold` and the length picks
    /// the path when it compiles.
    #[inline(always)]
    pub fn update(&self, sum: Sum, buf: &[u8], fold: bool) -> Sum {
        // Unless `detect` caches, it only reads compile-time target features, so it returns the
        // same constant that `new` stored. Testing the constant lets the compiler drop the
        // kernels that can never be selected.
        let kind = if CACHED {
            self.kind
        } else {
            Self::features().unwrap_or(self.kind)
        };

        // SAFETY: The kernels are only unsafe because the CPU might lack their target features.
        // For each feature listed on the kernel for `kind`, `detect` checked it or one that implies
        // it, and `self.kind` can't be changed after `new`. What's called without a test of `kind`
        // needs only what every `Kind` has.
        unsafe {
            #[cfg(safe_arch_intrinsics)]
            {
                #[allow(clippy::incompatible_msrv)] // gated to rustc >= 1.87 by build.rs
                let folding = match sum {
                    Sum::Acc(acc) if fold => Some((acc.0, buf)),
                    Sum::Crc(state) if fold => match buf.split_first_chunk::<16>() {
                        Some((first, rest)) => Some((fold::pass(fold::start(state, first)), rest)),
                        None => return Sum::Acc(Acc(fold::start_tiny(state, buf))),
                    },
                    _ => None,
                };
                if let Some((x, data)) = folding {
                    // Shorter input than any 512-bit vectors take gets by with one test of the
                    // kind, which in a loop of updates the compiler moves out.
                    #[cfg(stable_vpclmulqdq)]
                    if data.len() >= MIN_ZMM_BYTES_AMD {
                        crate::unlikely();
                        if data.len() >= kind.min_zmm_bytes() {
                            return Sum::Acc(Acc(fold::fold_into_avx512(x, data)));
                        }
                    }
                    #[cfg(stable_vpclmulqdq)]
                    if !kind.xmm() {
                        return Sum::Acc(Acc(fold::fold_into_avx2(x, data)));
                    }
                    return Sum::Acc(Acc(fold::fold_into(x, data)));
                }
            }
            #[cfg(not(safe_arch_intrinsics))]
            let _ = fold;
            // Up to 64 bytes take one function for their length. `sum` is a constant wherever this
            // is inlined, so a test of it is free.
            #[cfg(safe_arch_intrinsics)]
            match sum {
                Sum::Crc(state) if buf.len() <= 16 => {
                    if let Ok(buf) = <&[u8; 16]>::try_from(buf) {
                        crate::unlikely();
                        return Sum::Crc(fold::next_vector(state, buf));
                    }
                    return Sum::Crc(fold::next_15(state, buf));
                }
                Sum::Crc(state) if buf.len() <= 64 => {
                    #[cfg(stable_vpclmulqdq)]
                    if !kind.xmm() {
                        return Sum::Crc(fold::next_64_avx2(state, buf));
                    }
                    return Sum::Crc(fold::next_64(state, buf));
                }
                Sum::New if buf.len() < 16 => {
                    crate::unlikely();
                    if buf.len() < 4 {
                        crate::unlikely();
                        return Sum::Crc(fold::new_3(buf));
                    }
                    // Whole words take no shuffle, and none of their work waits for the length.
                    if let Ok(buf) = <&[u8; 4]>::try_from(buf) {
                        crate::unlikely();
                        return Sum::Crc(fold::new_4(buf));
                    }
                    if let Ok(buf) = <&[u8; 8]>::try_from(buf) {
                        crate::unlikely();
                        return Sum::Crc(fold::new_8(buf));
                    }
                    if fold {
                        return Sum::Acc(Acc(fold::pass_halves(fold::start_new(buf))));
                    }
                    return Sum::Crc(fold::new_16(buf));
                }
                Sum::New if buf.len() <= 64 => {
                    if let Ok(buf) = <&[u8; 16]>::try_from(buf) {
                        crate::unlikely();
                        return Sum::Crc(fold::new_vector(buf));
                    }
                    #[cfg(stable_vpclmulqdq)]
                    if !kind.xmm() {
                        return Sum::Crc(fold::new_64_avx2(buf));
                    }
                    return Sum::Crc(fold::new_64(buf));
                }
                _ => {}
            }
            let state = match sum {
                Sum::New => 0,
                Sum::Crc(state) => state,
                #[cfg(safe_arch_intrinsics)]
                Sum::Acc(acc) => {
                    let state = fold::reduce(acc.0);
                    if buf.is_empty() {
                        return Sum::Crc(state);
                    }
                    state
                }
                #[cfg(not(safe_arch_intrinsics))]
                Sum::Acc(acc) => match acc {},
            };
            // Longer input takes one function for each range of lengths.
            #[cfg(safe_arch_intrinsics)]
            let crc = match buf.len() {
                // 128 bytes are whole rounds of 128-bit vectors, which take fewer instructions below.
                len if kind.xmm() && len < fold::NEXT_MAX => match sum {
                    Sum::New => fold::new_128(buf),
                    _ => fold::next_128(state, buf),
                },
                #[cfg(stable_vpclmulqdq)]
                len if !kind.xmm() && len <= fold::NEXT_MAX => match sum {
                    Sum::New => fold::new_128_avx2(buf),
                    _ => fold::next_128_avx2(state, buf),
                },
                #[cfg(stable_vpclmulqdq)]
                len if len >= kind.min_zmm_bytes() => fold::crc_long_avx512(state, buf),
                #[cfg(stable_vpclmulqdq)]
                len if !kind.xmm() => match len {
                    0..=256 => fold::crc_near_avx2(state, buf),
                    _ if len < fold::MID_MAX => fold::crc_mid_avx2(state, buf),
                    _ if len < fold::NEAR_MAX => fold::crc_streams_avx2(state, buf),
                    _ => fold::crc_long_avx2(state, buf),
                },
                len if matches!(kind, Kind::Sse) || len >= fold::NEAR_MAX => calculate(state, buf),
                len if len % 64 == 0 => fold::crc_whole(state, buf),
                0..=256 => fold::crc_near(state, buf),
                _ => fold::crc_streams(state, buf),
            };
            #[cfg(not(safe_arch_intrinsics))]
            let crc = match kind {
                Kind::Sse => calculate(state, buf),
                #[cfg(stable_vpclmulqdq)]
                Kind::Avx2 => calculate_avx2(state, buf),
                #[cfg(stable_vpclmulqdq)]
                Kind::Avx512 => calculate_avx512(state, buf),
                #[cfg(stable_vpclmulqdq)]
                Kind::Avx512Amd => calculate_avx512_amd(state, buf),
                #[cfg(stable_vpclmulqdq)]
                Kind::Avx512IceLake => calculate_avx512_ice_lake(state, buf),
            };
            Sum::Crc(crc)
        }
    }

    /// `update` from a CRC to a CRC.
    #[inline(always)]
    pub fn eager(&self, state: u32, buf: &[u8]) -> u32 {
        self.update(Sum::Crc(state), buf, false).crc()
    }
}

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
#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
const FOLD_4096: Mults = fold_by(4096);

/// Barrett reduction constants: `floor(x^95 / G(x))` and `G(x)`, bit-reflected.
const BARRETT_MU: i64 = 0xb4e5b025f7011641_u64 as i64;
const BARRETT_G: i64 = 0x1db710641;

/// Inputs of this many bytes and up use 512-bit vectors in the `AVX-512` kernel; shorter ones use
/// narrower vectors. AMD CPUs use `MIN_ZMM_BYTES_AMD` instead.
#[cfg(stable_vpclmulqdq)]
const MIN_ZMM_BYTES: usize = 2 * 1024;

/// As `MIN_ZMM_BYTES`, on AMD CPUs.
///
/// A benchmark that calls the CRC back to back finds 512-bit vectors faster from 256 to 320 bytes
/// up on Intel CPUs, and from 128 bytes up on AMD ones. But on Intel CPUs they have costs that such
/// a benchmark can't see, which show when the calls alternate with other work:
///
/// - Ice Lake lowers its clock speed after even a short CRC with them: the code that runs from
///   about 0.1 to 1 ms after it takes 1.9 to 2.3% longer, and up to 2.9% longer while CRCs keep
///   coming.
/// - On Emerald Rapids and Granite Rapids, they're slow to start after a pause: a 1 KiB CRC that
///   follows 45 microseconds of other work takes 60 to 67% longer with 512-bit vectors than with
///   256-bit ones. On some Emerald Rapids hosts, the code in the 5 microseconds after such a CRC
///   also takes 9 to 23% longer.
///
/// On AMD's Zen 4 and Zen 5, neither happens: the code after the CRC runs at full speed. On a
/// Zen 5, after a microsecond of other work, 512 bytes take 28.2 ns with 512-bit vectors against
/// 31.3 ns with 256-bit ones, and 256 bytes 25.6 against 26.8 ns. Below this cutover the AMD kernel
/// folds with 256-bit vectors, as the others do.
#[cfg(stable_vpclmulqdq)]
const MIN_ZMM_BYTES_AMD: usize = 256;

/// SSE kernel: 128-bit `PCLMULQDQ`.
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
unsafe fn calculate(crc: u32, data: &[u8]) -> u32 {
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
///
/// It uses 256-bit vectors from 32 bytes, as the `AVX-512` kernels do below their 512-bit cutover.
/// That costs nothing for a short CRC that follows other work: on an Alder Lake, after a
/// microsecond of other work, 32 bytes take 19.6 ns with 256-bit vectors and with 128-bit ones, and
/// 64 bytes 21.7 against 23.2 ns (on a Zen 5, 32 bytes: 20.4 against 21.2 ns). Folding inputs below
/// 128 bytes with 128-bit vectors would cost more where calls come back to back with lengths that
/// vary, since a choice of width by length adds a branch that can't be predicted: with lengths from
/// 16 to 256 bytes, a CRC takes 15.2 ns on that Alder Lake as it is, 16.3 ns with that change, and
/// 16.1 ns with 128-bit vectors throughout.
#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
unsafe fn calculate_avx2(crc: u32, data: &[u8]) -> u32 {
    if data.len() < 16 {
        return crate::baseline::update_short(crc, data);
    }
    fold_crc::<__m256i>(crc, data)
}

/// `AVX-512` kernel: 512-bit vectors from `MIN_ZMM_BYTES`, 256-bit ones below.
#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl")]
unsafe fn calculate_avx512(crc: u32, data: &[u8]) -> u32 {
    avx512::<__m256i, MIN_ZMM_BYTES>(crc, data)
}

/// `AVX-512` kernel for AMD CPUs: 512-bit vectors from `MIN_ZMM_BYTES_AMD`, 256-bit ones below.
#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl")]
unsafe fn calculate_avx512_amd(crc: u32, data: &[u8]) -> u32 {
    avx512::<__m256i, MIN_ZMM_BYTES_AMD>(crc, data)
}

/// `AVX-512` kernel for Intel's Ice Lake family: 512-bit vectors from `MIN_ZMM_BYTES`, 128-bit
/// ones below (see `is_ice_lake_model`).
#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
#[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl")]
unsafe fn calculate_avx512_ice_lake(crc: u32, data: &[u8]) -> u32 {
    avx512::<__m128i, MIN_ZMM_BYTES>(crc, data)
}

/// The body of the `AVX-512` kernels: 512-bit `VPCLMULQDQ` (four 128-bit lanes per instruction)
/// for inputs of `MIN_ZMM` bytes or more, and vectors of type `N` for shorter ones. Either way,
/// `AVX-512VL` lets the compiler merge each fold's two XORs into one `vpternlogq` and use 32 vector
/// registers.
///
/// The kernels that call this aren't generic, so it is compiled once, in this crate. A generic
/// kernel called from `State::update`, which is `#[inline]`, would be compiled again in every
/// crate that calls `Hasher::update`, with that crate's optimization settings.
#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
#[allow(clippy::incompatible_msrv)] // intrinsics are gated to rustc >= 1.89 by build.rs
#[inline(always)]
unsafe fn avx512<N: Vector, const MIN_ZMM: usize>(crc: u32, data: &[u8]) -> u32 {
    if data.len() < 16 {
        return crate::baseline::update_short(crc, data);
    }
    if data.len() < MIN_ZMM {
        fold_crc::<N>(crc, data)
    } else {
        fold_crc::<__m512i>(crc, data)
    }
}

/// A vector of one or more 128-bit lanes for `fold_crc`. Every method is `#[inline]` and enables
/// the target features of its width: optimized builds inline them into the kernels, which enable
/// those features and more, and unoptimized ones call them, which keeps the kernels' stack frames
/// small.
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

    /// Loads the `i`-th `LEN` bytes of `a`. Taking `i` rather than a slice that starts there keeps
    /// the bounds check in here, out of the callers, which matters to builds that don't inline.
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

    #[inline]
    unsafe fn load(a: &[u8], i: usize) -> Self {
        arch::_mm_loadu_si128(a[i * 16..(i + 1) * 16].as_ptr() as *const __m128i)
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

    #[inline]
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

#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
#[allow(clippy::incompatible_msrv)] // intrinsics are gated to rustc >= 1.89 by build.rs
impl Vector for __m256i {
    const LEN: usize = 32;
    const M1: Mults = FOLD_256;
    const M2: Mults = FOLD_512;
    const M4: Mults = FOLD_1024;
    const M8: Mults = FOLD_2048;

    #[inline]
    #[target_feature(enable = "avx")]
    unsafe fn load(a: &[u8], i: usize) -> Self {
        arch::_mm256_loadu_si256(a[i * 32..(i + 1) * 32].as_ptr() as *const __m256i)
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

    #[inline]
    #[target_feature(enable = "avx")]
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
            *rest = &rest[16..];
        }
        x
    }
}

#[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
#[allow(clippy::incompatible_msrv)] // intrinsics are gated to rustc >= 1.89 by build.rs
impl Vector for __m512i {
    const LEN: usize = 64;
    const M1: Mults = FOLD_512;
    const M2: Mults = FOLD_1024;
    const M4: Mults = FOLD_2048;
    const M8: Mults = FOLD_4096;

    #[inline]
    #[target_feature(enable = "avx512f")]
    unsafe fn load(a: &[u8], i: usize) -> Self {
        arch::_mm512_loadu_si512(a[i * 64..(i + 1) * 64].as_ptr() as *const _)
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

    #[inline]
    #[target_feature(enable = "avx512f")]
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
            *rest = &rest[32..];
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
                rest = &rest[4 * len..];

                if !V::EIGHT {
                    // The main loop, over four accumulators.
                    let m4 = V::splat(V::M4);
                    while rest.len() >= 4 * len {
                        v0 = v0.fold(V::load(rest, 0), &m4);
                        v1 = v1.fold(V::load(rest, 1), &m4);
                        v2 = v2.fold(V::load(rest, 2), &m4);
                        v3 = v3.fold(V::load(rest, 3), &m4);
                        rest = &rest[4 * len..];
                    }
                } else if rest.len() >= 4 * len {
                    // The main loop, over eight accumulators.
                    let mut v4 = V::load(rest, 0);
                    let mut v5 = V::load(rest, 1);
                    let mut v6 = V::load(rest, 2);
                    let mut v7 = V::load(rest, 3);
                    rest = &rest[4 * len..];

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
                        rest = &rest[8 * len..];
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
                        rest = &rest[4 * len..];
                    }
                }

                // Four to two.
                let m2 = V::splat(V::M2);
                v0 = v0.fold(v2, &m2);
                v1 = v1.fold(v3, &m2);
                if rest.len() >= 2 * len {
                    v0 = v0.fold(V::load(rest, 0), &m2);
                    v1 = v1.fold(V::load(rest, 1), &m2);
                    rest = &rest[2 * len..];
                }
                (v0, v1)
            } else {
                let v1 = V::load(rest, 1);
                rest = &rest[2 * len..];
                (first, v1)
            };

            // Two to one.
            let m1 = V::splat(V::M1);
            v0 = v0.fold(v1, &m1);
            if rest.len() >= len {
                v0 = v0.fold(V::load(rest, 0), &m1);
                rest = &rest[len..];
            }
            v0
        } else {
            rest = &rest[len..];
            first
        };

        // One vector to 128 bits.
        v.reduce(&mut rest)
    } else {
        // Shorter than one vector (only when `V` is wider than 128 bits): fold 128 bits at a time,
        // which takes no more multiplies.
        let m = __m128i::splat(FOLD_128);
        let mut x = __m128i::load(rest, 0).xor(init.low());
        rest = &rest[16..];
        while rest.len() >= 16 {
            x = x.fold(__m128i::load(rest, 0), &m);
            rest = &rest[16..];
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

/// Loads the 16 bytes of `a` from byte `at` on.
#[inline(always)]
unsafe fn load_16(a: &[u8], at: usize) -> __m128i {
    arch::_mm_loadu_si128(a[at..at + 16].as_ptr() as *const __m128i)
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

#[cfg(test)]
mod test {
    use super::{Kind, State};

    /// Every kernel the running CPU supports, so the narrower ones get tested on wider CPUs too.
    fn supported() -> Vec<State> {
        let mut kernels = Vec::new();
        State::for_each_supported(|spec| kernels.push(spec));
        assert!(!kernels.is_empty(), "not supported");
        kernels
    }

    /// Each fold kernel this CPU supports gives, for input in three pieces after a CRC, the CRC
    /// of the whole.
    #[test]
    #[cfg(safe_arch_intrinsics)]
    fn check_each_fold_against_baseline() {
        use super::Sum;
        let kernels = supported();
        let data: Vec<u8> = (0..9000u32)
            .map(|i| ((i * i) >> 5) as u8 ^ i as u8)
            .collect();
        let firsts = (0..56).chain([127, 128, 255, 256, 300, 2048, 2200]);
        for first in firsts {
            let seconds = (0..300)
                .chain((300..600).step_by(7))
                .chain([1000, 2047, 2048, 2049, 2063, 2304, 3500]);
            for second in seconds {
                for third in [0, 1, 5, 15, 16, 33, 280] {
                    let crc = 0x1234_5678 ^ (first as u32).wrapping_mul(0x0101_0101);
                    let whole = &data[first % 5..][..first + second + third];
                    let (a, rest) = whole.split_at(first);
                    let (b, c) = rest.split_at(second);
                    let want = crate::baseline::update_slow(crc, whole);
                    for state in &kernels {
                        let sum = state.update(Sum::Crc(crc), a, true);
                        let sum = state.update(state.update(sum, b, true), c, true);
                        let got = state.update(sum, &[], false).crc();
                        assert_eq!(got, want, "{} then {} then {} bytes", first, second, third);
                    }
                }
            }
        }
    }

    /// Each kernel this CPU supports gives the CRC of new input and of input after a CRC, at each
    /// length that the `new` and `next` functions take and a few past them, wherever it starts.
    #[test]
    #[cfg(safe_arch_intrinsics)]
    fn check_new_and_next_against_baseline() {
        use super::Sum;
        let kernels = supported();
        let data: Vec<u8> = (0..200u32)
            .map(|i| ((i * i) >> 3) as u8 ^ i as u8)
            .collect();
        for len in 0..super::fold::NEXT_MAX + 20 {
            for offset in 0..33 {
                let input = &data[offset..offset + len];
                for init in [None, Some(0), Some(0x1234_5678), Some(!0)] {
                    let want = crate::baseline::update_slow(init.unwrap_or(0), input);
                    let sum = init.map_or(Sum::New, Sum::Crc);
                    for state in &kernels {
                        let got = state.update(sum, input, false).crc();
                        assert_eq!(got, want, "{} bytes from {} after {:?}", len, offset, init);
                        let folded = state.update(sum, input, true);
                        let got = state.update(folded, &[], false).crc();
                        assert_eq!(got, want, "{} bytes from {} onto {:?}", len, offset, init);
                    }
                }
            }
        }
    }

    quickcheck::quickcheck! {
        fn check_against_baseline(init: u32, chunks: Vec<(Vec<u8>, usize)>) -> bool {
            supported().iter().all(|spec| {
                let mut baseline = init;
                let mut specialized = init;
                for (chunk, offset) in &chunks {
                    // simulate random alignments by offsetting the slice by up to 15 bytes
                    let chunk = &chunk[(offset & 0xF).min(chunk.len())..];
                    baseline = crate::baseline::update_fast_16(baseline, chunk);
                    specialized = spec.eager(specialized, chunk);
                }
                specialized == baseline
            })
        }
    }

    /// A CRC that goes on from another is right at every length `crc_near` and `crc_streams`
    /// take, where each length has its own keys, and past their limit.
    #[test]
    #[cfg(safe_arch_intrinsics)]
    fn check_every_length_after_a_crc() {
        use super::Sum;
        let kernels = supported();
        let data: Vec<u8> = (0..4400u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
            .collect();
        for len in 0..super::fold::NEAR_MAX + 257 {
            for offset in [0, 1] {
                let input = &data[offset..offset + len];
                for init in [0, 1, 0x1234_5678, !0] {
                    let want = crate::baseline::update_fast_16(init, input);
                    for state in &kernels {
                        let got = state.update(Sum::Crc(init), input, false).crc();
                        assert_eq!(got, want, "{} bytes from {} after {:x}", len, offset, init);
                    }
                }
            }
        }
    }

    // Exercises every kernel across the sizes and alignments where the strategy switches: every
    // length below 768 bytes, which takes each vector width through each way the tree of folds can
    // end, with and without a pass of the main loop, lengths near larger sizes where the vector
    // width changes, and random lengths up to 10 KB.
    #[test]
    fn check_large_inputs_against_baseline() {
        let mut data = vec![0u8; 10_016];
        let mut s: u32 = 0x1234_5678;
        for b in data.iter_mut() {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *b = (s >> 24) as u8;
        }

        let mut lens: Vec<usize> = (0..768).collect();
        for edge in [1024, 1536, 2048, 3072, 4096, 6144, 8192] {
            lens.extend(edge - 17..=edge + 17);
        }
        for _ in 0..300 {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            lens.push(768 + (s >> 8) as usize % (10_000 - 768));
        }
        let kernels = supported();
        let kinds: Vec<_> = kernels.iter().map(|k| k.kind).collect();
        eprintln!("kernels tested: {kinds:?}");
        for &len in &lens {
            for &offset in &[0usize, 1, 3, 7, 8, 15] {
                let slice = &data[offset..offset + len];
                for &init in &[0u32, 0xDEAD_BEEF] {
                    let baseline = crate::baseline::update_fast_16(init, slice);
                    for spec in &kernels {
                        assert_eq!(
                            spec.eager(init, slice),
                            baseline,
                            "mismatch for kind={:?} len={len} offset={offset} init={init:#x}",
                            spec.kind,
                        );
                    }
                }
            }
        }
    }

    /// Every kind, and `None`, encodes to a code that decodes back to it and is never 0 ("not
    /// detected yet").
    #[test]
    fn detection_cache_round_trips_every_kind() {
        let kinds = [
            Kind::Sse,
            #[cfg(safe_arch_intrinsics)]
            Kind::Avx,
            #[cfg(stable_vpclmulqdq)]
            Kind::Avx2,
            #[cfg(stable_vpclmulqdq)]
            Kind::Avx512,
            #[cfg(stable_vpclmulqdq)]
            Kind::Avx512Amd,
            #[cfg(stable_vpclmulqdq)]
            Kind::Avx512IceLake,
        ];
        for kind in kinds.map(Some).into_iter().chain([None]) {
            let code = Kind::encode(kind);
            assert_ne!(code, 0);
            assert_eq!(Kind::decode(code), kind);
        }
    }

    /// The kind `Kind::policy` picks on known CPUs, by the `EAX` of their CPUID leaf 1: stepping,
    /// model, family and extended model in bits 0-19, as the CPUs report them.
    #[cfg(stable_vpclmulqdq)]
    #[test]
    fn vendor_and_model_policy() {
        use super::{le, AMD, INTEL};
        const HYGON: [u32; 3] = [le(*b"Hygo"), le(*b"nGen"), le(*b"uine")];
        let ice_lake = [
            0x0006_06A6, // Xeon 8370C (Ice Lake-SP, model 106)
            0x0006_06C1, // Ice Lake-D (108)
            0x0007_06E5, // Core i7-1065G7 (Ice Lake client, 126)
            0x0007_06D0, // Ice Lake (125)
            0x0009_06D0, // Ice Lake NNPI (157)
            0x0008_06C1, // Core i7-1185G7 (Tiger Lake, 140)
            0x0008_06D1, // Tiger Lake H (141)
            0x000A_0671, // Core i9-11900K (Rocket Lake, 167)
            0x0008_0660, // QEMU's `Icelake-Server` (134)
        ];
        let others = [
            0x0005_0654, // Skylake-SP (85)
            0x0008_06F8, // Sapphire Rapids (143)
            0x000C_06F2, // Emerald Rapids (207)
            0x000A_06D1, // Granite Rapids (173)
            0x0009_0672, // Core i5-12400T (Alder Lake, 151)
            0x000B_0671, // Raptor Lake (183)
            0x0000_0F29, // Pentium 4 (family 15, model 2)
            0x00A1_0F11, // AMD Zen 4 (family 0x19)
        ];
        #[cfg(safe_arch_intrinsics)]
        const XMM: Kind = Kind::Avx;
        #[cfg(not(safe_arch_intrinsics))]
        const XMM: Kind = Kind::Sse;
        // What an Intel CPU gets when its features allow `AVX-512`, and when they allow `AVX2`.
        let intel = |eax| [Kind::Avx512, Kind::Avx2].map(|kind| kind.policy(INTEL, eax));
        for eax in ice_lake {
            assert_eq!(intel(eax), [Kind::Avx512IceLake, XMM], "{eax:#010x}");
        }
        for eax in others {
            assert_eq!(intel(eax), [Kind::Avx512, Kind::Avx2], "{eax:#010x}");
        }
        // Other vendors' signatures aren't read: one that looks like Ice Lake changes nothing.
        for eax in ice_lake.into_iter().chain(others) {
            assert_eq!(Kind::Avx512.policy(AMD, eax), Kind::Avx512Amd);
            assert_eq!(Kind::Avx2.policy(AMD, eax), Kind::Avx2);
            assert_eq!(Kind::Avx512.policy(HYGON, eax), Kind::Avx512);
            assert_eq!(Kind::Sse.policy(INTEL, eax), Kind::Sse);
        }
    }
}

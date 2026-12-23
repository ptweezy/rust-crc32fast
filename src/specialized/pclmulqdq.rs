//! Specialized checksum code for the x86 CPU architecture, based on the efficient algorithm described
//! in the following whitepaper:
//!
//! Gopal, V., Ozturk, E., Guilford, J., Wolrich, G., Feghali, W., Dixon, M., & Karakoyunlu, D. (2009).
//! _Fast CRC computation for generic polynomials using PCLMULQDQ instruction_. Intel.
//! (Mirror link: <https://fossies.org/linux/zlib-ng/doc/crc-pclmulqdq.pdf>, accessed 2024-05-20)
//!
//! Two sets of kernels follow it, and each build has one of them, from which `State::dispatch`
//! picks by length:
//!
//! - `fold`, in safe code, with few branches that the CPU can guess wrong when lengths vary.
//! - `tree`, before Rust 1.87 and at opt-levels 0 and `z`, where `build.rs` leaves `fold` out.
//!
//! On top of 128-bit `PCLMULQDQ`, wider kernels use `VPCLMULQDQ` to fold several independent
//! 128-bit streams per instruction, over 256-bit (`AVX2`) and 512-bit (`AVX-512`) registers. They
//! rely on intrinsics stabilized in Rust 1.89 and are only compiled when the `stable_vpclmulqdq`
//! cfg is set by `build.rs`, leaving the crate MSRV unchanged otherwise. `Kind` says which widths
//! the running CPU gets.
//!
//! The kernels are unsafe to call only because each needs the CPU features in its
//! `#[target_feature]` list. None of them has a memory-safety precondition: every load is
//! bounds-checked.

#[cfg(target_arch = "x86")]
use core::arch::x86 as arch;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64 as arch;
use core::sync::atomic::{AtomicU32, Ordering};

use super::Sum;

/// The kernels in safe code: from a CRC to a CRC, and into an accumulator.
#[cfg(fold_kernels)]
mod fold;
/// The kernels for builds without `fold`.
#[cfg(not(fold_kernels))]
mod tree;

/// Input that a kernel has folded into 128 bits and not reduced to a CRC. Only a `State` makes one,
/// and takes it back to fold more input into or to reduce.
#[cfg(fold_kernels)]
#[derive(Clone, Copy)]
pub struct Acc(fold::Passed);

#[cfg(not(any(fold_kernels, opt_level_0)))]
pub use super::NoAcc as Acc;

/// The vector widths to use, chosen once from the CPU's features, vendor and model.
///
/// The values are what `CACHE` holds, and the places in `NEXT` and `FOLD`. In this order, `ymm` is
/// one compare.
#[derive(Clone, Copy, PartialEq)]
#[cfg_attr(test, derive(Debug))]
#[repr(u8)]
pub enum Kind {
    /// Nothing has looked it up yet.
    Unknown = 0,
    /// The CPU has no kernel.
    Portable = 1,
    /// 128-bit `PCLMULQDQ`.
    Sse = 2,
    /// `Sse` with AVX, which takes fewer instructions for the same multiplies.
    #[cfg(fold_kernels)]
    Avx = 3,
    /// As `Avx512`, with 128-bit vectors instead of 256-bit ones, for Intel's Ice Lake family.
    #[cfg(stable_vpclmulqdq)]
    Avx512IceLake = 4,
    /// 512-bit `VPCLMULQDQ`, for AMD CPUs.
    #[cfg(stable_vpclmulqdq)]
    Avx512Amd = 5,
    /// 256-bit `VPCLMULQDQ`, and 512-bit with `AVX-512` for longer input.
    #[cfg(stable_vpclmulqdq)]
    Avx512 = 6,
    /// 256-bit `VPCLMULQDQ`.
    #[cfg(stable_vpclmulqdq)]
    Avx2 = 7,
}

impl Kind {
    /// Decodes what `CACHE` holds. The compiler makes one instruction of this, as each value of
    /// three bits is a kind.
    #[inline]
    fn decode(code: u32) -> Kind {
        match code as u8 % 8 {
            1 => Kind::Portable,
            2 => Kind::Sse,
            #[cfg(fold_kernels)]
            3 => Kind::Avx,
            #[cfg(stable_vpclmulqdq)]
            4 => Kind::Avx512IceLake,
            #[cfg(stable_vpclmulqdq)]
            5 => Kind::Avx512Amd,
            #[cfg(stable_vpclmulqdq)]
            6 => Kind::Avx512,
            #[cfg(stable_vpclmulqdq)]
            7 => Kind::Avx2,
            _ => Kind::Unknown,
        }
    }

    /// Whether this kind uses vectors of more than 128 bits for input of less than `MIN_ZMM_BYTES`.
    #[cfg(stable_vpclmulqdq)]
    #[inline]
    fn ymm(self) -> bool {
        self as u8 > Kind::Avx512IceLake as u8
    }

    /// The least input that takes 512-bit vectors; `usize::MAX` for kinds without them.
    #[cfg(all(stable_vpclmulqdq, not(fold_kernels)))]
    #[inline]
    fn min_zmm_bytes(self) -> usize {
        match self {
            Kind::Avx512 | Kind::Avx512IceLake => MIN_ZMM_BYTES,
            Kind::Avx512Amd => 256,
            _ => usize::MAX,
        }
    }

    /// Picks the vector widths for this CPU's vendor and model, which take CPUID to tell apart:
    /// replaces the widest kind its features allow (`State::features`) by the one `policy` names.
    #[cfg(stable_vpclmulqdq)]
    #[inline]
    fn refine(self) -> Self {
        if !CPUID_USABLE || !self.ymm() {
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
            // The Ice Lake family without `AVX-512`, or where it's hidden.
            #[cfg(fold_kernels)]
            Kind::Avx2 if ice_lake => Kind::Avx,
            #[cfg(not(fold_kernels))]
            Kind::Avx2 if ice_lake => Kind::Sse,
            other => other,
        }
    }
}

/// Whether this build can run CPUID, which `Kind::refine` needs. Inside an SGX enclave, the
/// instruction faults, and Miri can't run it. There, the features alone decide.
const CPUID_USABLE: bool = !cfg!(any(target_env = "sgx", miri));

/// Whether `State::detect` caches its answer. Without `std`, the features are known at compile
/// time, so the answer is a constant unless they allow a kernel that `Kind::refine` may replace.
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
/// Lake and Rocket Lake. There, a 256-bit carry-less multiply takes three micro-ops and runs at
/// half the rate of a 128-bit one. On Ice Lake, 128-bit vectors are faster at every length below 2
/// KiB, and three times as fast for a 1 KiB CRC that follows a millisecond of other work. On
/// Emerald Rapids and Granite Rapids, where that multiply is one micro-op, 256-bit vectors are up
/// to twice as fast.
///
/// A virtual machine reports the model that its host chooses to show, which decides here.
#[cfg(stable_vpclmulqdq)]
fn is_ice_lake_model(signature: u32) -> bool {
    let family = (signature >> 8) & 0xf;
    let model = ((signature >> 4) & 0xf) | ((signature >> 12) & 0xf0);
    // Ice Lake (106, 108, 125, 126, 157), Tiger Lake (140, 141), Rocket Lake (167), and 134, which
    // QEMU's `Icelake-Server` reports up to its version 3. Snow Ridge reports it too, but has
    // neither AVX2 nor AVX-512.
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

/// The `Kind` that `State::detect` found. Racing threads store the same value, so relaxed ordering
/// is enough.
static CACHE: AtomicU32 = AtomicU32::new(0);

/// `next` or `fold` for the vectors of one or more kinds.
#[cfg(fold_kernels)]
type Next = unsafe fn(u32, &[u8], State) -> u32;
#[cfg(all(fold_kernels, stable_vpclmulqdq))]
type Fold = unsafe fn(Acc, &[u8], State) -> Acc;

/// `next` for more than 16 bytes, by `Kind`. No `State` has the first two kinds.
#[cfg(all(fold_kernels, stable_vpclmulqdq))]
static NEXT: [Next; 8] = [
    State::next_xmm,
    State::next_xmm,
    State::next_xmm,
    State::next_xmm,
    State::next_xmm,
    State::next_zmm,
    State::next_ymm,
    State::next_ymm,
];

/// `fold`, by `Kind`.
///
/// With an entry that can be missing, the compiler loads the function before it calls it. Zen 5
/// takes 2 to 5 cycles more for a call straight from memory.
#[cfg(all(fold_kernels, stable_vpclmulqdq))]
static FOLD: [Option<Fold>; 8] = [
    None,
    None,
    Some(State::fold_xmm),
    Some(State::fold_xmm),
    Some(State::fold_xmm),
    Some(State::fold_zmm),
    Some(State::fold_ymm),
    Some(State::fold_ymm),
];

/// Who calls `State::dispatch`.
#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)] // in builds without the fold kernels
enum Far {
    /// A caller of this crate.
    No,
    /// `next_xmm` or `fold_xmm`, for longer input than they hold a kernel for.
    Xmm,
    /// `next_ymm` or `fold_ymm`.
    #[cfg(stable_vpclmulqdq)]
    Ymm,
}

impl State {
    /// Whether a `Hasher` can fold its input into an accumulator.
    pub const FOLDS: bool = cfg!(fold_kernels);

    /// The kernel for this CPU, if any. Finding it takes up to nine feature checks, and CPUID,
    /// which is slow in a virtual machine. Every new CRC asks, so the answer is cached (see
    /// `CACHED`).
    #[inline]
    fn detect() -> Option<Kind> {
        if !CACHED {
            return Self::features();
        }
        let code = match CACHE.load(Ordering::Relaxed) {
            0 => {
                let kind = Self::detect_uncached().unwrap_or(Kind::Portable);
                CACHE.store(kind as u32, Ordering::Relaxed);
                kind as u32
            }
            code => code,
        };
        Some(Kind::decode(code)).filter(|kind| *kind as u8 > Kind::Portable as u8)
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
            #[cfg(fold_kernels)]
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

    /// What `new` returns, if that kernel multiplies 256 bits at a time or more.
    #[cfg(all(opt_level_0, stable_vpclmulqdq))]
    pub fn new_wide() -> Option<Self> {
        Self::new().filter(|spec| !matches!(spec.kind, Kind::Sse))
    }

    /// What `new` returns, if this process has detected it before, without stopping to detect:
    /// that takes a call, and code that makes a call saves registers for it on every path.
    #[inline]
    pub(super) fn peek() -> Kind {
        match CACHED {
            true => Kind::decode(CACHE.load(Ordering::Relaxed)),
            false => Self::features().unwrap_or(Kind::Portable),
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
        #[cfg(fold_kernels)]
        if !matches!(widest, Kind::Sse) {
            f(Self { kind: Kind::Avx });
        }
        #[cfg(stable_vpclmulqdq)]
        if widest.ymm() {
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

    /// Whether this kernel can fold input into an accumulator.
    #[inline(always)]
    pub fn folds(self) -> bool {
        Self::FOLDS
    }

    /// `sum` with `buf` added, as an accumulator with `fold`, else as a CRC.
    #[inline(always)]
    pub fn take(self, sum: Sum, buf: &[u8], fold: bool) -> Sum {
        self.dispatch(sum, buf, fold, Far::No)
    }

    /// `start`, in a function that every caller shares. In these functions, the `State` goes last:
    /// the kernels take the other arguments where they are.
    #[cfg(fold_kernels)]
    #[allow(clippy::incompatible_msrv)] // `build.rs` sets `fold_kernels` from rustc 1.87 on
    #[inline(never)]
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
    fn start_any(crc: u32, buf: &[u8], spec: Self) -> Acc {
        if let 4..=15 = buf.len() {
            return Acc(fold::start_tiny(crc, buf));
        }
        let Some((first, rest)) = buf.split_first_chunk::<16>() else {
            return Acc(fold::fold_16(fold::begin(crc), buf));
        };
        if rest.is_empty() {
            return Acc(fold::start(crc, first));
        }
        // Whole, longer input takes whole rounds.
        if buf.len() >= 256 {
            return spec.fold(Acc(fold::begin(crc)), buf);
        }
        spec.fold(Acc(fold::start(crc, first)), rest)
    }

    /// `next` for more than 16 bytes, with 128-bit vectors for input of up to 256.
    #[cfg(fold_kernels)]
    #[inline(never)]
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
    fn next_xmm(crc: u32, buf: &[u8], spec: Self) -> u32 {
        match buf.len() {
            17..=64 => fold::up_to_64(crc, buf),
            65..=128 => fold::up_to_128(crc, buf),
            _ => spec.dispatch(Sum::Crc(crc), buf, false, Far::Xmm).crc(),
        }
    }

    /// `next_xmm` with 256-bit vectors.
    #[cfg(all(fold_kernels, stable_vpclmulqdq))]
    #[inline(never)]
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
    fn next_ymm(crc: u32, buf: &[u8], spec: Self) -> u32 {
        match buf.len() {
            17..=64 => fold::up_to_64_avx2(crc, buf),
            65..=128 => fold::up_to_128_avx2(crc, buf),
            129..=256 => fold::crc_near_avx2(crc, buf),
            _ => spec.dispatch(Sum::Crc(crc), buf, false, Far::Ymm).crc(),
        }
    }

    /// `next_ymm` with 512-bit vectors.
    #[cfg(all(fold_kernels, stable_vpclmulqdq))]
    #[inline(never)]
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl")]
    fn next_zmm(crc: u32, buf: &[u8], _: Self) -> u32 {
        match buf.len() {
            17..=64 => fold::up_to_64_avx512(crc, buf),
            65..=128 => fold::up_to_128_avx512(crc, buf),
            129..fold::NEAR_MAX => fold::crc_pairs_avx512(crc, buf, false),
            _ => fold::crc_turns_avx512(crc, buf, false),
        }
    }

    /// `fold` with 128-bit vectors for input of up to 256 bytes.
    #[cfg(fold_kernels)]
    #[inline(never)]
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3")]
    fn fold_xmm(acc: Acc, buf: &[u8], spec: Self) -> Acc {
        match buf.len() {
            0..=16 => Acc(fold::fold_16(acc.0, buf)),
            17..=64 => Acc(fold::fold_short(acc.0, buf)),
            65..=256 => Acc(fold::fold_many(acc.0, buf)),
            _ => spec.dispatch(Sum::Acc(acc), buf, true, Far::Xmm).acc(),
        }
    }

    /// `fold_xmm` with 256-bit vectors.
    #[cfg(all(fold_kernels, stable_vpclmulqdq))]
    #[inline(never)]
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq")]
    fn fold_ymm(acc: Acc, buf: &[u8], spec: Self) -> Acc {
        match buf.len() {
            0..=16 => Acc(fold::fold_16(acc.0, buf)),
            17..=64 => Acc(fold::fold_short_avx2(acc.0, buf)),
            65..=256 => Acc(fold::fold_many_avx2(acc.0, buf)),
            _ => spec.dispatch(Sum::Acc(acc), buf, true, Far::Ymm).acc(),
        }
    }

    /// `fold_ymm` with 512-bit vectors.
    #[cfg(all(fold_kernels, stable_vpclmulqdq))]
    #[inline(never)]
    #[target_feature(enable = "pclmulqdq,sse2,sse4.1,ssse3,avx,avx2,vpclmulqdq,avx512f,avx512vl")]
    fn fold_zmm(acc: Acc, buf: &[u8], _: Self) -> Acc {
        Acc(match buf.len() {
            0..=16 => fold::fold_16(acc.0, buf),
            17..=64 => fold::fold_short_avx512(acc.0, buf),
            65..=128 => fold::fold_many_avx512(acc.0, buf),
            129..fold::NEAR_MAX => fold::fold_pairs_avx512(acc.0, buf, false),
            _ => fold::fold_turns_avx512(acc.0, buf, false),
        })
    }

    /// `take`: calls the function for this length and, from one of those functions, the kernel for
    /// longer input. `fold` and `far` are known wherever this is inlined, so tests of them are
    /// free.
    #[inline(always)]
    fn dispatch(self, sum: Sum, buf: &[u8], fold: bool, far: Far) -> Sum {
        // Unless `detect` caches, it only reads compile-time target features, so it returns the
        // same constant that `new` stored. Testing the constant lets the compiler drop the
        // kernels that can never be selected.
        let kind = if CACHED {
            self.kind
        } else {
            Self::features().unwrap_or(self.kind)
        };
        let len = buf.len();

        // SAFETY: The kernels are only unsafe because the CPU might lack their target features. For
        // each feature listed on the kernel for `kind`, `detect` checked it or one that implies it,
        // and `self.kind` can't be changed after `new`. `NEXT` and `FOLD` have a function for each
        // kind that needs only what that kind has. What's called without a test of `kind` needs
        // only what every kind has. Only `next_ymm` and `fold_ymm` pass `Far::Ymm`, and those
        // tables have them only for kinds with 256-bit vectors.
        unsafe {
            #[cfg(fold_kernels)]
            let state = match sum {
                Sum::Acc(acc) if fold && far == Far::No => {
                    #[cfg(stable_vpclmulqdq)]
                    let fold = FOLD[kind as usize].unwrap_or_else(|| {
                        crate::unlikely();
                        Self::fold_xmm
                    });
                    #[cfg(not(stable_vpclmulqdq))]
                    let fold = Self::fold_xmm;
                    return Sum::Acc(fold(acc, buf, self));
                }
                Sum::Acc(acc) if fold => {
                    let x = acc.0;
                    return Sum::Acc(Acc(match kind {
                        #[cfg(stable_vpclmulqdq)]
                        _ if far == Far::Ymm => match kind {
                            Kind::Avx2 => fold::fold_streams_avx2(x, buf),
                            _ if len < MIN_ZMM_BYTES => fold::fold_streams_vl256(x, buf),
                            _ => fold::fold_turns_avx512(x, buf, false),
                        },
                        Kind::Avx => fold::fold_streams_avx(x, buf),
                        #[cfg(stable_vpclmulqdq)]
                        Kind::Avx512IceLake if len < MIN_ZMM_BYTES => {
                            fold::fold_streams_vl128(x, buf)
                        }
                        #[cfg(stable_vpclmulqdq)]
                        Kind::Avx512IceLake => fold::fold_turns_avx512(x, buf, true),
                        _ => fold::fold_streams(x, buf),
                    }));
                }
                Sum::Acc(acc) => return Sum::Crc(fold::reduce(acc.0)),
                Sum::Crc(crc) if fold => {
                    return Sum::Acc(Self::start_any(crc, buf, self));
                }
                Sum::New if fold => return Sum::Acc(Acc(fold::nothing())),
                Sum::Crc(_) | Sum::New if far == Far::No => {
                    let (crc, mut next): (u32, Next) = match sum {
                        Sum::Crc(crc) => (crc, fold::next_16),
                        _ => (0, fold::new_16),
                    };
                    if len > 16 {
                        // Updates are mostly short, so those take no jump. In `hash`, the two jumps
                        // that longer input would then take cost more than that saves.
                        if let Sum::Crc(_) = sum {
                            crate::unlikely();
                        }
                        #[cfg(stable_vpclmulqdq)]
                        {
                            next = NEXT[kind as usize];
                        }
                        #[cfg(not(stable_vpclmulqdq))]
                        {
                            next = Self::next_xmm;
                        }
                    }
                    return Sum::Crc(next(crc, buf, self));
                }
                Sum::Crc(crc) => crc,
                Sum::New => 0,
            };
            #[cfg(not(fold_kernels))]
            let state = match sum {
                Sum::Crc(state) => state,
                Sum::New => 0,
                Sum::Acc(acc) => match acc {},
            };
            #[cfg(not(fold_kernels))]
            let _ = (kind, fold, far);
            // The order of these tests and the hints keep the way to each kernel short, above all
            // with 128-bit vectors: many CPUs that use those spend a cycle or more on each jump. A
            // match on every kind might become a jump table, which is slower after other work.
            #[cfg(fold_kernels)]
            let crc = if far == Far::Xmm {
                if matches!(kind, Kind::Sse) {
                    crate::unlikely();
                    return Sum::Crc(fold::crc_streams(state, buf));
                }
                if len <= 256 {
                    return Sum::Crc(if len % 64 == 0 {
                        crate::unlikely();
                        fold::crc_whole(state, buf)
                    } else {
                        fold::crc_near(state, buf)
                    });
                }
                #[cfg(stable_vpclmulqdq)]
                if let Kind::Avx512IceLake = kind {
                    crate::unlikely();
                    return Sum::Crc(if len < MIN_ZMM_BYTES {
                        fold::crc_streams_vl128(state, buf)
                    } else {
                        fold::crc_turns_avx512(state, buf, true)
                    });
                }
                match len {
                    320 | 384 | 448 | 512 => fold::crc_whole(state, buf),
                    _ if len <= fold::MID_MAX => fold::crc_mid(state, buf),
                    _ => fold::crc_streams_avx(state, buf),
                }
            } else {
                #[cfg(not(stable_vpclmulqdq))]
                unreachable!("only `VPCLMULQDQ` multiplies wider vectors");
                #[cfg(stable_vpclmulqdq)]
                match kind {
                    Kind::Avx2 => fold::crc_streams_avx2(state, buf),
                    _ if len < MIN_ZMM_BYTES => fold::crc_streams_vl256(state, buf),
                    _ => fold::crc_turns_avx512(state, buf, false),
                }
            };
            #[cfg(not(fold_kernels))]
            let crc = match len {
                #[cfg(stable_vpclmulqdq)]
                len if len >= kind.min_zmm_bytes() && !cfg!(opt_level_0) => {
                    tree::calculate_avx512(state, buf)
                }
                #[cfg(stable_vpclmulqdq)]
                _ if kind.ymm() || cfg!(opt_level_0) => tree::calculate_avx2(state, buf),
                _ => tree::calculate(state, buf),
            };
            Sum::Crc(crc)
        }
    }
}

/// Barrett reduction constants: `floor(x^95 / G(x))` and `G(x)`, bit-reflected.
const BARRETT_MU: i64 = 0xb4e5b025f7011641_u64 as i64;
const BARRETT_G: i64 = 0x1db710641;

/// Inputs of this many bytes and up use 512-bit vectors on CPUs with `AVX-512`; shorter ones use
/// narrower vectors. On AMD CPUs, those of more than 16 bytes do, or in builds without `fold`,
/// those of 256 bytes and up.
///
/// Back to back, 512-bit vectors are faster from 256 to 320 bytes up on Intel CPUs, and from 17
/// bytes up on AMD ones. But on Intel CPUs they have costs that show when CRCs alternate with other
/// work:
///
/// - Ice Lake lowers its clock speed after even a short CRC with them: the code that runs from
///   about 0.1 to 1 ms after it takes 1.9 to 2.3% longer, and up to 2.9% longer while CRCs keep
///   coming.
/// - On Emerald Rapids and Granite Rapids, they're slow to start after a pause: a 1 KiB CRC that
///   follows 45 microseconds of other work takes 60 to 67% longer than with 256-bit ones. On some
///   Emerald Rapids hosts, the code in the 5 microseconds after such a CRC takes 9 to 23% longer.
///
/// On AMD's Zen 4 and Zen 5, neither happens.
#[cfg(stable_vpclmulqdq)]
const MIN_ZMM_BYTES: usize = 2 * 1024;

#[cfg(test)]
mod test {
    use super::Kind;

    /// Every kind decodes from its own value.
    #[test]
    fn detection_cache_round_trips_every_kind() {
        let kinds = [
            Kind::Unknown,
            Kind::Portable,
            Kind::Sse,
            #[cfg(fold_kernels)]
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
        for kind in kinds {
            assert_eq!(Kind::decode(kind as u32), kind);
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
        #[cfg(fold_kernels)]
        const XMM: Kind = Kind::Avx;
        #[cfg(not(fold_kernels))]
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

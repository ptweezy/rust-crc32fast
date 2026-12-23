//! Specialized checksum code for the x86 CPU architecture, based on the efficient algorithm described
//! in the following whitepaper:
//!
//! Gopal, V., Ozturk, E., Guilford, J., Wolrich, G., Feghali, W., Dixon, M., & Karakoyunlu, D. (2009).
//! _Fast CRC computation for generic polynomials using PCLMULQDQ instruction_. Intel.
//! (Mirror link: <https://fossies.org/linux/zlib-ng/doc/crc-pclmulqdq.pdf>, accessed 2024-05-20)
//!
//! Two sets of kernels follow it, and each build has one of them, from which `State::update` picks
//! by length:
//!
//! - `fold`, in safe code. Each kernel takes a range of lengths with the same work for all of them,
//!   so that the CPU has few branches to guess wrong when lengths vary.
//! - `tree`, before Rust 1.87 and at opt-levels 0 and `z`, where `build.rs` leaves `fold` out.
//!
//! On top of 128-bit `PCLMULQDQ`, wider kernels use `VPCLMULQDQ` to fold several independent 128-bit
//! streams per instruction, over 256-bit (`AVX2`) and 512-bit (`AVX-512`) registers. They rely on
//! intrinsics stabilized in Rust 1.89 and are only compiled when the `stable_vpclmulqdq` cfg is set
//! by `build.rs`, leaving the crate MSRV unchanged otherwise. `Kind` says which widths the running
//! CPU gets.
//!
//! The kernels are unsafe to call only because each needs the CPU features in its
//! `#[target_feature]` list. None of them has a memory-safety precondition: every load is
//! bounds-checked.

#[cfg(target_arch = "x86")]
use core::arch::x86 as arch;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64 as arch;
use core::sync::atomic::{AtomicU8, Ordering};

use super::Sum;

/// The kernels in safe code: from a CRC to a CRC, and into an accumulator.
#[cfg(safe_arch_intrinsics)]
mod fold;
/// The kernels for builds without `fold`.
#[cfg(not(safe_arch_intrinsics))]
mod tree;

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
/// decoding one is a range check. In this order, `xmm` is one compare. `State::update` tests the
/// length between the kinds: the compiler might turn a match on every kind into a jump table, which
/// is slower, above all after other work.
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
    #[cfg(safe_arch_intrinsics)]
    #[inline]
    fn xmm(self) -> bool {
        #[cfg(stable_vpclmulqdq)]
        return !self.ymm();
        #[cfg(not(stable_vpclmulqdq))]
        true
    }

    /// Whether they are 256-bit. Test for this, not for `!xmm()`: the compiler then puts the call
    /// of the 256-bit kernel right after the test. With the call behind a jump, two short updates
    /// can take 2 to 3 times as long on Zen 3, depending on where the linker puts the caller.
    #[cfg(stable_vpclmulqdq)]
    #[inline]
    fn ymm(self) -> bool {
        self as u8 > Kind::Avx512IceLake as u8
    }

    /// The least input that takes 512-bit vectors; `usize::MAX` for kinds without them.
    #[cfg(all(stable_vpclmulqdq, not(safe_arch_intrinsics)))]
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

    /// What `new` returns, if that kernel multiplies 512 bits at a time.
    #[cfg(all(opt_level_0, stable_vpclmulqdq))]
    pub fn new_avx512() -> Option<Self> {
        Self::new().filter(|spec| spec.kind.min_zmm_bytes() != usize::MAX)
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

    /// Takes `buf` after the input that `sum` holds, and returns what holds both: a CRC, or with
    /// `fold` an accumulator, which leaves out the reduction that the next input would wait for.
    /// The first input goes into an accumulator only where that takes no multiply. With `fold`, an
    /// accumulator stays one.
    ///
    /// The accumulator goes in and out by value: a pointer into a `Hasher` would keep the whole
    /// `Hasher` in memory, and a `fold::Passed` goes in registers.
    ///
    /// This is always inline, so that what the caller knows of `sum`, `fold` and the length picks
    /// the path when it compiles.
    #[inline(always)]
    pub fn update(&self, sum: Sum, buf: &[u8], fold: bool) -> Sum {
        self.dispatch(sum, buf, fold, false, &mut 0)
    }

    /// `update` from a CRC to a CRC for up to 15 bytes, of which 1, 4 and 8 are likely.
    #[cfg(safe_arch_intrinsics)]
    #[inline(always)]
    pub fn update_word(&self, state: u32, buf: &[u8]) -> u32 {
        unsafe { fold::next_word(state, buf) }
    }

    /// `update` of an accumulator, with `fold`. `stale` is a CRC that is out of date: this
    /// overwrites it, so that the compiler doesn't keep it through the call. It would do that in
    /// memory, and a loop of 1-byte updates would wait for it each time around. Each kernel writes
    /// its own value: with equal ones, a loop of updates would take one more jump.
    #[inline(always)]
    pub fn fold_more(&self, acc: Sum, buf: &[u8], stale: &mut u32) -> Sum {
        self.dispatch(acc, buf, true, false, stale)
    }

    // Every caller of `update` shares the next two functions. With the tests that pick a kernel for
    // long input inline, each call would take twice as much code. The `State` goes last: the
    // kernels take the other arguments where they are.

    /// `update` from a CRC to a CRC, for more than `fold::NEXT_MAX` bytes.
    #[cfg(safe_arch_intrinsics)]
    #[inline(never)]
    fn long(state: u32, buf: &[u8], spec: Self) -> u32 {
        spec.dispatch(Sum::Crc(state), buf, false, true, &mut 0)
            .crc()
    }

    /// `update` of an accumulator, for 256 bytes or more.
    #[cfg(safe_arch_intrinsics)]
    #[inline(never)]
    fn fold_long(acc: Acc, buf: &[u8], spec: Self) -> Acc {
        match spec.dispatch(Sum::Acc(acc), buf, true, true, &mut 0) {
            Sum::Acc(acc) => acc,
            _ => unreachable!("an accumulator stays one"),
        }
    }

    /// `update` and `fold_more`, which leave long input to `long` and `fold_long`. With `long`,
    /// what those do.
    #[inline(always)]
    fn dispatch(&self, sum: Sum, buf: &[u8], fold: bool, long: bool, stale: &mut u32) -> Sum {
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
                    let len = data.len();
                    if !long {
                        if len >= 256 {
                            crate::unlikely();
                            *stale = 2;
                            return Sum::Acc(Self::fold_long(Acc(x), data, *self));
                        }
                        // One test of the kind, which the compiler moves out of a loop of updates.
                        #[cfg(stable_vpclmulqdq)]
                        if kind.ymm() {
                            *stale = 1;
                            return Sum::Acc(Acc(fold::fold_into_avx2(x, data)));
                        }
                        *stale = 0;
                        return Sum::Acc(Acc(fold::fold_into(x, data)));
                    }
                    // `x` may hold the first 16 bytes of an update.
                    #[cfg(stable_vpclmulqdq)]
                    let zmm = len >= MIN_ZMM_BYTES - 16;
                    #[cfg(stable_vpclmulqdq)]
                    if kind.ymm() {
                        return Sum::Acc(Acc(match kind {
                            Kind::Avx512Amd => fold::fold_streams_avx512(x, data),
                            _ if len <= 256 => {
                                crate::unlikely();
                                fold::fold_into_avx2(x, data)
                            }
                            Kind::Avx2 => fold::fold_streams_avx2(x, data),
                            _ if zmm => fold::fold_streams_avx512(x, data),
                            _ => fold::fold_streams_vl256(x, data),
                        }));
                    }
                    return Sum::Acc(Acc(match kind {
                        _ if len <= 256 => {
                            crate::unlikely();
                            fold::fold_into(x, data)
                        }
                        Kind::Avx => fold::fold_streams_avx(x, data),
                        #[cfg(stable_vpclmulqdq)]
                        Kind::Avx512IceLake if zmm => fold::fold_streams_avx512(x, data),
                        #[cfg(stable_vpclmulqdq)]
                        Kind::Avx512IceLake => fold::fold_streams_vl128(x, data),
                        _ => fold::fold_streams(x, data),
                    }));
                }
            }
            #[cfg(not(safe_arch_intrinsics))]
            let _ = (fold, kind, long, stale);
            // Up to 128 bytes take one function for their length. `sum` is a constant wherever this
            // is inlined, so a test of it is free.
            #[cfg(safe_arch_intrinsics)]
            match sum {
                _ if long => {}
                Sum::Crc(state) if buf.len() <= 16 => {
                    if let Ok(buf) = <&[u8; 16]>::try_from(buf) {
                        crate::unlikely();
                        return Sum::Crc(fold::next_vector(state, buf));
                    }
                    return Sum::Crc(fold::next_15(state, buf));
                }
                Sum::Crc(state) if buf.len() <= 64 => {
                    #[cfg(stable_vpclmulqdq)]
                    if kind.ymm() {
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
                    if kind.ymm() {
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
            #[cfg(safe_arch_intrinsics)]
            if !long {
                if buf.len() > fold::NEXT_MAX {
                    crate::unlikely();
                    return Sum::Crc(Self::long(state, buf, *self));
                }
                #[cfg(stable_vpclmulqdq)]
                if !kind.xmm() {
                    return Sum::Crc(match sum {
                        Sum::New => fold::new_128_avx2(buf),
                        _ => fold::next_128_avx2(state, buf),
                    });
                }
                return Sum::Crc(match sum {
                    Sum::New => fold::new_128(buf),
                    _ => fold::next_128(state, buf),
                });
            }
            // Longer input takes one function for each range of lengths. The order of these tests and
            // the hints keep the way to each function short, above all with 128-bit vectors: many
            // CPUs that use those spend a cycle or more on each jump.
            #[cfg(safe_arch_intrinsics)]
            let len = buf.len();
            #[cfg(safe_arch_intrinsics)]
            let crc = if kind.xmm() {
                if matches!(kind, Kind::Sse) {
                    crate::unlikely();
                    return Sum::Crc(fold::crc_streams(state, buf));
                }
                if len % 64 == 0 {
                    crate::unlikely();
                    if len <= 512 {
                        return Sum::Crc(fold::crc_whole(state, buf));
                    }
                }
                match kind {
                    _ if len <= 256 => fold::crc_near(state, buf),
                    #[cfg(stable_vpclmulqdq)]
                    Kind::Avx512IceLake => {
                        crate::unlikely();
                        if len < MIN_ZMM_BYTES {
                            fold::crc_streams_vl128(state, buf)
                        } else {
                            fold::crc_streams_avx512(state, buf)
                        }
                    }
                    _ if len <= fold::MID_MAX => fold::crc_mid(state, buf),
                    _ => fold::crc_streams_avx(state, buf),
                }
            } else {
                #[cfg(not(stable_vpclmulqdq))]
                unreachable!("only `VPCLMULQDQ` multiplies wider vectors");
                #[cfg(stable_vpclmulqdq)]
                match kind {
                    Kind::Avx512Amd if len < MIN_ZMM_BYTES_AMD => fold::crc_near_avx2(state, buf),
                    Kind::Avx512Amd => fold::crc_streams_avx512(state, buf),
                    _ if len <= 256 => fold::crc_near_avx2(state, buf),
                    Kind::Avx2 => fold::crc_streams_avx2(state, buf),
                    _ if len < MIN_ZMM_BYTES => fold::crc_streams_vl256(state, buf),
                    _ => fold::crc_streams_avx512(state, buf),
                }
            };
            #[cfg(not(safe_arch_intrinsics))]
            let crc = match buf.len() {
                #[cfg(stable_vpclmulqdq)]
                len if len >= kind.min_zmm_bytes() => tree::calculate_avx512(state, buf),
                #[cfg(stable_vpclmulqdq)]
                _ if kind.ymm() => tree::calculate_avx2(state, buf),
                _ => tree::calculate(state, buf),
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

/// Barrett reduction constants: `floor(x^95 / G(x))` and `G(x)`, bit-reflected.
const BARRETT_MU: i64 = 0xb4e5b025f7011641_u64 as i64;
const BARRETT_G: i64 = 0x1db710641;

/// Inputs of this many bytes and up use 512-bit vectors on CPUs with `AVX-512`; shorter ones use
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
/// 31.3 ns with 256-bit ones, and 256 bytes 25.6 against 26.8 ns.
#[cfg(stable_vpclmulqdq)]
const MIN_ZMM_BYTES_AMD: usize = 256;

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
            // Up to 512-bit vectors that have had a turn in each of the four streams.
            let seconds = (0..580).chain([1000, 2047, 2048, 2049, 2063, 2304, 3500]);
            for second in seconds {
                for third in [0, 1, 5, 15, 16, 33, 280] {
                    let crc = 0x1234_5678 ^ (first as u32).wrapping_mul(0x0101_0101);
                    let whole = &data[first % 5..][..first + second + third];
                    let (a, rest) = whole.split_at(first);
                    let (b, c) = rest.split_at(second);
                    let want = crate::baseline::update_slow(crc, whole);
                    for state in &kernels {
                        let mut sum = state.update(Sum::Crc(crc), a, true);
                        for piece in [b, c] {
                            let held = matches!(sum, Sum::Acc(_));
                            sum = state.update(sum, piece, true);
                            assert!(!held || matches!(sum, Sum::Acc(_)), "{:?}", state.kind);
                        }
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

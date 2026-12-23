/// Repeats a block for each index, written out. A `for` depends on the optimization level: LLVM
/// unrolls the longer ones at 3 only, and none at `s` or `z`. The vectors that they index then
/// stay in memory, which takes up to five times as long.
#[allow(unused_macros)] // builds without a kernel that folds
macro_rules! each {
    ($i:ident in 0..2 $b:block) => { each!($i in [0 1] $b) };
    ($i:ident in 0..3 $b:block) => { each!($i in [0 1 2] $b) };
    ($i:ident in 0..4 $b:block) => { each!($i in [0 1 2 3] $b) };
    ($i:ident in 0..8 $b:block) => { each!($i in [0 1 2 3 4 5 6 7] $b) };
    ($i:ident in 0..16 $b:block) => {
        each!($i in [0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] $b)
    };
    ($i:ident in [$($n:literal)*] $b:block) => {
        $({
            let $i = $n;
            $b
        })*
    };
}

// The SIMD backends are the only modules allowed to use `unsafe`.
//
// Without `std` there is no runtime feature detection, so a backend can only ever be selected if
// the target features it needs are enabled at compile time. Otherwise it is left out and `State` is
// uninhabited, so `Hasher::update` can't reach (and doesn't link) code that could never run.
cfg_if::cfg_if! {
    if #[cfg(all(
        target_feature = "sse2",
        any(target_arch = "x86", target_arch = "x86_64"),
        any(
            feature = "std",
            all(target_feature = "pclmulqdq", target_feature = "sse4.1", target_feature = "ssse3")
        ),
        // Unoptimized, the tables are faster (but see `update_unoptimized`).
        not(opt_level_0)
    ))] {
        #[allow(unsafe_code)]
        mod pclmulqdq;
        pub use self::pclmulqdq::{Acc, State};
    } else if #[cfg(all(
        stable_arm_crc32_intrinsics,
        target_arch = "aarch64",
        any(feature = "std", target_feature = "crc")
    ))] {
        #[allow(unsafe_code)]
        mod aarch64;
        pub use self::aarch64::{Acc, State};
    } else {
        #[derive(Clone, Copy)]
        pub enum Acc {}

        #[derive(Clone, Copy)]
        pub enum State {}
        impl State {
            pub const MIN_FOLD_BYTES: usize = usize::MAX;

            pub fn new() -> Option<Self> {
                None
            }

            pub fn peek() -> Option<Option<Self>> {
                Some(None)
            }

            pub fn update(self, _sum: Sum, _buf: &[u8], _fold: bool) -> Sum {
                match self {}
            }

            pub fn fold_more(self, _acc: Acc, _buf: &[u8], _stale: &mut u32) -> Acc {
                match self {}
            }

            pub fn eager(self, _state: u32, _buf: &[u8]) -> u32 {
                match self {}
            }

            pub fn for_each_supported(_f: impl FnMut(Self)) {}
        }
    }
}

/// The x86 kernels in builds at opt-level 0, for `update_unoptimized` alone.
#[cfg(all(
    opt_level_0,
    stable_vpclmulqdq,
    feature = "std",
    any(target_arch = "x86", target_arch = "x86_64")
))]
#[allow(dead_code, unsafe_code)]
mod pclmulqdq;

/// The CRC after `crc` of `buf` in a build at opt-level 0, where a kernel takes less time than the
/// tables on some CPUs, and little more on the others: from 2 KiB, with 512-bit vectors.
#[inline]
pub fn update_unoptimized(crc: u32, buf: &[u8]) -> Option<u32> {
    #[cfg(all(
        opt_level_0,
        stable_vpclmulqdq,
        feature = "std",
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    if buf.len() >= 2048 {
        return pclmulqdq::State::new_avx512().map(|spec| spec.eager(crc, buf));
    }
    let _ = (crc, buf);
    None
}

/// What a `Hasher` keeps of its input so far.
#[derive(Clone, Copy)]
pub enum Sum {
    /// Its CRC.
    Crc(u32),
    /// 128 bits that a hardware kernel folded it into, and that nothing has reduced to a CRC.
    Acc(Acc),
    /// Nothing: no input yet, from a state of 0. Nothing waits for the CRC of what comes first,
    /// so `update` computes it with the least work, not the least time from state to state.
    New,
}

impl Sum {
    /// The CRC, of a `Sum` from an `update` that wasn't told to fold.
    #[inline]
    pub fn crc(self) -> u32 {
        match self {
            Sum::Crc(crc) => crc,
            Sum::New => 0,
            Sum::Acc(_) => unreachable!("`update` only folds when told to"),
        }
    }
}

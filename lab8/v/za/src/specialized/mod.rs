/// Repeats a block for each index, written out. A `for` depends on the optimization level: LLVM
/// unrolls the longer ones at 3 only, and none at `s` or `z`. The vectors that they index then
/// stay in memory, which takes up to five times as long.
#[allow(unused_macros)] // in builds without a kernel that folds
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
        pub use self::pclmulqdq::{Acc, Kind, State};
        pub const NONE: bool = false;
    } else if #[cfg(all(
        stable_arm_crc32_intrinsics,
        target_arch = "aarch64",
        any(feature = "std", target_feature = "crc")
    ))] {
        #[allow(unsafe_code)]
        mod aarch64;
        pub use self::aarch64::{Acc, Kind, State};
        pub const NONE: bool = false;
    } else {
        /// Whether this build has no kernel, so that callers go straight to the portable code.
        pub const NONE: bool = true;

        #[derive(Clone, Copy)]
        pub enum Acc {}

        #[derive(Clone, Copy, PartialEq)]
        pub enum Kind {
            Unknown,
            Portable,
        }

        #[derive(Clone, Copy)]
        pub enum State {}
        impl State {
            pub const FOLDS: bool = false;

            pub fn new() -> Option<Self> {
                None
            }

            pub fn peek() -> Kind {
                Kind::Portable
            }

            pub fn from_kind(_kind: Kind) -> Option<Self> {
                None
            }

            pub fn kind(self) -> Kind {
                match self {}
            }

            pub fn nothing(self) -> Option<Acc> {
                match self {}
            }

            pub fn next(self, _crc: u32, _buf: &[u8]) -> u32 {
                match self {}
            }

            pub fn first(self, _buf: &[u8]) -> u32 {
                match self {}
            }

            pub fn start(self, _crc: u32, _buf: &[u8]) -> Acc {
                match self {}
            }

            pub fn fold(self, _acc: Acc, _buf: &[u8]) -> Acc {
                match self {}
            }

            pub fn reduce(self, _acc: Acc) -> u32 {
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
/// tables: from 512 bytes, with 256-bit vectors.
#[inline]
pub fn update_unoptimized(crc: u32, buf: &[u8]) -> Option<u32> {
    #[cfg(all(
        opt_level_0,
        stable_vpclmulqdq,
        feature = "std",
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    if buf.len() >= 512 {
        return pclmulqdq::State::new_wide().map(|spec| spec.next(crc, buf));
    }
    let _ = (crc, buf);
    None
}

/// The input before some more, as a kernel takes and returns it. So each backend has one function
/// that calls its kernels, whatever a caller has and wants.
#[derive(Clone, Copy)]
#[allow(dead_code)] // in builds without a kernel
pub enum Sum {
    /// The CRC of it.
    Crc(u32),
    /// 128 bits that a hardware kernel folded it into, and that nothing has reduced to a CRC.
    Acc(Acc),
    /// Nothing: no input yet, from a state of 0.
    New,
}

#[allow(dead_code)] // in builds without a kernel
impl Sum {
    /// The CRC, from a call that wasn't told to fold.
    #[inline]
    pub fn crc(self) -> u32 {
        match self {
            Sum::Crc(crc) => crc,
            _ => unreachable!("only a call that is told to fold does"),
        }
    }

    /// The accumulator, from a call that was told to fold.
    #[inline]
    pub fn acc(self) -> Acc {
        match self {
            Sum::Acc(acc) => acc,
            _ => unreachable!("an accumulator stays one"),
        }
    }
}

/// The code that takes the input of a `Hasher`: a kernel, or the portable code. A byte with the
/// values of `State`'s cache, so that making a `Hasher` only copies it.
#[derive(Clone, Copy)]
pub struct Pick(Kind);

impl Pick {
    pub const PORTABLE: Self = Self(Kind::Portable);

    /// The code for this CPU, if it has been looked up.
    #[inline]
    pub fn peek() -> Self {
        Self(State::peek())
    }

    /// Always goes to `spec`.
    #[inline]
    pub fn only(spec: State) -> Self {
        Self(spec.kind())
    }

    /// The kernel, if there is one and it has been looked up.
    #[inline]
    pub fn kernel(self) -> Option<State> {
        State::from_kind(self.0)
    }
}

/// The CRC of `buf`, with the kernel for this CPU.
#[inline(always)]
pub fn hash(buf: &[u8]) -> u32 {
    if NONE {
        return crate::baseline::update_fast_16(0, buf);
    }
    let pick = Pick::peek();
    match pick.kernel() {
        Some(spec) => spec.first(buf),
        None => without_kernel(0, buf, pick).0,
    }
}

/// The CRC after `crc` of `buf` where the CPU has no kernel, or for the first input of a process,
/// where nothing has looked it up yet. Returns what `pick` is from then on, too.
#[cold]
#[inline(never)]
pub fn without_kernel(crc: u32, buf: &[u8], pick: Pick) -> (u32, Pick) {
    if pick.0 == Kind::Unknown {
        if let Some(spec) = State::new() {
            return (spec.next(crc, buf), Pick::only(spec));
        }
    }
    (crate::baseline::update_fast_16(crc, buf), Pick::PORTABLE)
}

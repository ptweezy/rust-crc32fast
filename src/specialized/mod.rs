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

/// An array of `$len` zeros with entry `$i` set to `$entry` from `$from` on, at compile time.
#[allow(unused_macros)] // in builds without a kernel that folds
macro_rules! table {
    ($len:expr, $i:ident from $from:literal => $entry:expr) => {{
        let (mut t, mut $i) = ([0; $len], $from);
        while $i < $len {
            t[$i] = $entry;
            $i += 1;
        }
        t
    }};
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

        pub use self::NoAcc as Acc;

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

            pub fn folds(self) -> bool {
                match self {}
            }

            pub fn take(self, _sum: Sum, _buf: &[u8], _fold: bool) -> Sum {
                match self {}
            }

            pub fn for_each_supported(_f: impl FnMut(Self)) {}
        }
    }
}

/// The accumulator of a build without the kernels that make one.
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum NoAcc {}

/// What callers do with a kernel. Always inline: `take` only picks between functions that every
/// caller shares, and an accumulator passes in registers. A pointer to it would keep the whole
/// `Hasher` in memory.
impl State {
    /// The CRC after `crc` of `buf`.
    #[inline(always)]
    pub fn next(self, crc: u32, buf: &[u8]) -> u32 {
        self.take(Sum::Crc(crc), buf, false).crc()
    }

    /// `next` from 0. Nothing waits for the CRC of what comes first, so this takes the least work,
    /// not the least time from one CRC to the next.
    #[inline(always)]
    pub fn first(self, buf: &[u8]) -> u32 {
        self.take(Sum::New, buf, false).crc()
    }

    /// An accumulator that holds nothing, to put one in the place of. `None` if this doesn't fold.
    #[inline(always)]
    pub fn nothing(self) -> Option<Acc> {
        if !self.folds() {
            return None;
        }
        Some(self.take(Sum::New, &[], true).acc())
    }

    /// Starts an accumulator from the CRC `crc`, and adds `buf`. Only if this folds.
    #[inline(always)]
    pub fn start(self, crc: u32, buf: &[u8]) -> Acc {
        self.take(Sum::Crc(crc), buf, true).acc()
    }

    /// The accumulator `acc` with `buf` added.
    #[inline(always)]
    pub fn fold(self, acc: Acc, buf: &[u8]) -> Acc {
        self.take(Sum::Acc(acc), buf, true).acc()
    }

    /// The CRC of what `acc` holds.
    #[inline(always)]
    pub fn reduce(self, acc: Acc) -> u32 {
        self.take(Sum::Acc(acc), &[], false).crc()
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
        return pclmulqdq::State::new_wide().map(|spec| spec.take(Sum::Crc(crc), buf, false).crc());
    }
    let _ = (crc, buf);
    None
}

/// A table that starts a cache line, which holds 64 bytes on x86 and 128 on Apple's CPUs. So where
/// the linker puts the table doesn't decide which loads from it straddle two lines or two memory
/// pages, which takes longer.
#[allow(dead_code)] // in builds without a kernel that folds
#[repr(align(128))]
struct Lines<T>(T);

impl<T> core::ops::Deref for Lines<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

/// `LATE[q]` is x^(128 q - 97) modulo p(x), reflected: times the CRC state, it is what the state
/// adds to the last of the `q` vectors of 128 bits after it. So a call that waits for the CRC of
/// the one before doesn't wait for every fold.
#[allow(dead_code)] // in builds without a kernel that folds
static LATE: [u32; 256] = {
    let mut t = [0; 256];
    // x^31, then times x^128 for each next `q`.
    let mut k: u32 = 1;
    let mut q = 1;
    while q < t.len() {
        t[q] = k;
        k = crate::combine::append(k, 128);
        q += 1;
    }
    t
};

/// Entry `n` is for fewer than 16 bytes at the top of a vector: which bytes of what `bytes_at_top`
/// loads go there, with an index that gives zero for the rest, then the keys that fold a vector
/// over `n` bytes. It loads the first 8 to `first`, 0 or 8, and the others to the other half.
#[allow(dead_code)] // in builds without a kernel that folds
const fn gather(first: usize) -> [[[u8; 16]; 2]; 16] {
    let mut rows = [[[0x80; 16], [0; 16]]; 16];
    let mut n = 1;
    while n < 16 {
        let mut i = 0;
        while i < n {
            let from = if i + 4 >= n && (n >= 4 || i + 1 == n) || n >= 8 && i >= n - 8 {
                // The last 4 bytes and those before them, or the last one.
                16 + i - n
            } else if n < 4 {
                // The first one, and the middle one.
                7 * i
            } else if n < 8 {
                8 + i
            } else {
                i
            };
            rows[n][0][16 - n + i] = ((from + first) % 16) as u8;
            i += 1;
        }
        rows[n][1] = crate::combine::pair(crate::combine::fold_keys(8 * n as u64)).to_le_bytes();
        n += 1;
    }
    rows
}

/// Never called: rather than a panic, which would make every call of a kernel save registers.
#[allow(dead_code)] // in builds without a kernel that folds
#[cold]
#[inline(never)]
fn by_bytes(crc: u32, data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(crc, data)
}

/// `by_bytes` for a new CRC, with the parameter of the functions that jump here: they move nothing
/// before their check of the length.
#[allow(dead_code)] // in builds without a kernel that folds
#[cold]
#[inline(never)]
fn new_by_bytes(data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(0, data)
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

#[cfg(test)]
#[allow(unreachable_code, unused_variables)] // in builds that can't make an `Acc`
mod test {
    use super::State;
    use crate::baseline::update_fast_16;

    /// Every kernel that the running CPU supports, so that the narrower ones get tested on wider
    /// CPUs too, and input for them.
    fn kernels_and_input() -> (Vec<State>, Vec<u8>) {
        let mut kernels = Vec::new();
        State::for_each_supported(|spec| kernels.push(spec));
        assert!(super::NONE || !kernels.is_empty(), "not supported");
        let byte = |i: u32| (i.wrapping_mul(2_654_435_761) >> 24) as u8;
        (kernels, (0..14_000).map(byte).collect())
    }

    /// Short input, new or after a CRC, wherever it starts: at once, and by way of an accumulator.
    #[test]
    fn check_short_input_against_baseline() {
        let (kernels, data) = kernels_and_input();
        for len in 0..150 {
            for offset in 0..33 {
                let input = &data[offset..offset + len];
                for init in [0, 0x1234_5678, !0] {
                    let want = update_fast_16(init, input);
                    for spec in &kernels {
                        let at = (len, offset, init);
                        assert_eq!(spec.next(init, input), want, "{at:?}");
                        if init == 0 {
                            assert_eq!(spec.first(input), want, "{at:?}");
                        }
                        if spec.nothing().is_some() {
                            let acc = spec.start(init, input);
                            assert_eq!(spec.reduce(acc), want, "{at:?}");
                        }
                    }
                }
            }
        }
    }

    quickcheck::quickcheck! {
        fn check_against_baseline(init: u32, chunks: Vec<(Vec<u8>, usize)>) -> bool {
            kernels_and_input().0.iter().all(|spec| {
                let (mut want, mut crc) = (init, init);
                for (chunk, offset) in &chunks {
                    // Input wherever it starts.
                    let chunk = &chunk[(offset % 16).min(chunk.len())..];
                    want = update_fast_16(want, chunk);
                    crc = spec.next(crc, chunk);
                }
                crc == want
            })
        }
    }

    /// Every length that has keys of its own, and some past those, after a CRC.
    #[test]
    fn check_every_length_against_baseline() {
        let (kernels, data) = kernels_and_input();
        for len in (0..4353).chain((4353..data.len()).step_by(97)) {
            for offset in [0, 1] {
                let input = &data[offset..offset + len];
                for init in [0, 1, 0x1234_5678, !0] {
                    let want = update_fast_16(init, input);
                    for spec in &kernels {
                        assert_eq!(spec.next(init, input), want, "{:?}", (len, offset, init));
                    }
                }
            }
        }
    }

    /// Input in three pieces after a CRC, by way of an accumulator.
    #[test]
    fn check_pieces_against_baseline() {
        let (mut kernels, data) = kernels_and_input();
        kernels.retain(|spec| spec.nothing().is_some());
        if kernels.is_empty() {
            return;
        }
        let long = [
            1000, 2047, 2048, 2049, 2063, 2304, 3500, 4095, 4096, 4097, 4111,
        ];
        for first in (0..56).chain([127, 128, 255, 256, 300, 2048, 2200, 4096, 4300]) {
            // Up to 512-bit vectors that have had a turn in each of the four streams.
            for second in (0..580).chain(long).chain([4223, 4224, 4351, 4352, 5000]) {
                for third in [0, 1, 5, 15, 16, 17, 33, 280] {
                    let init = 0x1234_5678 ^ (first as u32).wrapping_mul(0x0101_0101);
                    let whole = &data[first % 5..][..first + second + third];
                    let (a, rest) = whole.split_at(first);
                    let (b, c) = rest.split_at(second);
                    let want = update_fast_16(init, whole);
                    for spec in &kernels {
                        let acc = spec.fold(spec.fold(spec.start(init, a), b), c);
                        assert_eq!(spec.reduce(acc), want, "{:?}", (first, second, third));
                    }
                }
            }
        }
    }
}

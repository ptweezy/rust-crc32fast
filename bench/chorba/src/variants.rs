//! Prototype folds. Everything here is safe Rust that builds on 1.63 and uses only `core`.
//!
//! Conventions, as in `baseline.rs`: `update(prev, buf)` takes and returns the CRC as the crate
//! stores it (already inverted), and `tables(prev, buf)` is slicing-by-16.

use crate::master::update_fast_16 as tables;

#[inline(always)]
fn word(bytes: &[u8], i: usize) -> u64 {
    u64::from_ne_bytes(bytes[i..i + 8].try_into().unwrap())
}

/// The PR's mirror ring, with the taps, lap and next stage as parameters.
///
/// `$next` finishes the `LAP` bytes the fold leaves: the tables, or a smaller fold.
macro_rules! mirror {
    ($name:ident, $taps:expr, $lap:expr, $next:path) => {
        pub mod $name {
            use super::word;
            const TAPS: [usize; { $taps.len() }] = $taps;
            pub const LAP: usize = $lap;

            #[inline(never)]
            fn fold(t: &mut [u8; 2 * LAP], msg: &[u8], mut at: usize, mirror: bool) {
                for step in msg.chunks_exact(32) {
                    if at > LAP - 32 {
                        at = 0;
                    }
                    let t = &mut t[at..][..LAP + 32];
                    for i in [0, 8, 16, 24] {
                        let mut x = word(step, i);
                        for tap in TAPS {
                            x ^= word(t, LAP + i - tap);
                        }
                        if mirror {
                            t[LAP + i..LAP + i + 8].copy_from_slice(&x.to_ne_bytes());
                        }
                        t[i..i + 8].copy_from_slice(&x.to_ne_bytes());
                    }
                    at += 32;
                }
            }

            #[repr(align(64))]
            struct Ring([u8; 2 * LAP]);

            #[inline(never)]
            pub fn update(prev: u32, buf: &[u8]) -> u32 {
                let (buf, tail) = buf.split_at(buf.len() & !31);
                let (folded, rest) = buf.split_at(buf.len().saturating_sub(LAP));
                let t = &mut Ring([0; 2 * LAP]).0;
                let at = (LAP - folded.len() % LAP) % LAP;
                let last = TAPS[TAPS.len() - 1];
                t[LAP + at - last..][..4].copy_from_slice(&(!prev).to_le_bytes());
                fold(t, folded, at, true);
                t[LAP..].fill(0);
                fold(t, rest, 0, false);
                let crc = $next(!0, &t[..LAP]);
                super::tables(crc, tail)
            }
        }
    };
}

/// A straight buffer of `W` bytes: each value is stored once, and when the buffer is full its
/// last `LAP` bytes are moved back to the front.
macro_rules! slide {
    ($name:ident, $taps:expr, $lap:expr, $w:expr, $next:path) => {
        pub mod $name {
            use super::word;
            const TAPS: [usize; { $taps.len() }] = $taps;
            pub const LAP: usize = $lap;
            pub const W: usize = $w;
            const _: () = assert!(W >= 3 * LAP && W % 32 == 0 && LAP % 32 == 0);

            /// Folds `msg` into `t[LAP + SKIP..]`, each byte from the ones `TAPS` before
            /// `t[LAP..]`. With `SKIP = LAP` and `t[LAP..2 * LAP]` zero, nothing written is read
            /// again: the last lap.
            #[inline(always)]
            fn fold<const SKIP: usize>(t: &mut [u8; W], msg: &[u8]) {
                for (step, n) in msg.chunks_exact(32).zip(0..(W - LAP - SKIP) / 32) {
                    let t = &mut t[n * 32..][..LAP + SKIP + 32];
                    let mut x = [0; 4];
                    for i in 0..4 {
                        x[i] = word(step, 8 * i);
                        for tap in TAPS {
                            x[i] ^= word(t, LAP + 8 * i - tap);
                        }
                    }
                    for i in 0..4 {
                        t[LAP + SKIP + 8 * i..][..8].copy_from_slice(&x[i].to_ne_bytes());
                    }
                }
            }

            #[repr(align(64))]
            struct Buf([u8; W]);

            #[inline(never)]
            pub fn update(prev: u32, buf: &[u8]) -> u32 {
                let (buf, tail) = buf.split_at(buf.len() & !31);
                let (folded, rest) = buf.split_at(buf.len().saturating_sub(LAP));
                let t = &mut Buf([0; W]).0;
                let last = TAPS[TAPS.len() - 1];
                t[LAP - last..][..4].copy_from_slice(&(!prev).to_le_bytes());
                let mut end = LAP;
                for chunk in folded.chunks(W - LAP) {
                    t.copy_within(end - LAP..end, 0);
                    fold::<0>(t, chunk);
                    end = LAP + chunk.len();
                }
                t.copy_within(end - LAP..end, 0);
                t[LAP..2 * LAP].fill(0);
                fold::<LAP>(t, rest);
                let crc = $next(!0, &t[2 * LAP..][..rest.len()]);
                super::tables(crc, tail)
            }
        }
    };
}

const T4: [usize; 4] = [145, 183, 211, 300];
const T4B: [usize; 4] = [281, 285, 344, 515];
const T4C: [usize; 4] = [535, 744, 796, 852];
const T4X8: [usize; 4] = [1160, 1464, 1688, 2400];
const T3: [usize; 3] = [140, 791, 3006];
const T3B: [usize; 3] = [1927, 2181, 4018];

// Four taps, the PR's shape and the straight buffer.
mirror!(mirror4, super::T4, 320, super::tables);
slide!(slide4_1k, super::T4, 320, 1024, super::tables);
slide!(slide4_2k, super::T4, 320, 2048, super::tables);
slide!(slide4_4k, super::T4, 320, 4096, super::tables);

// Four taps with a wider shortest distance.
mirror!(mirror4b, super::T4B, 544, super::tables);
slide!(slide4b_2k, super::T4B, 544, 2048, super::tables);

// Three taps; what they leave goes to a four-tap fold.
mirror!(mirror3, super::T3, 3008, super::mirror4::update);
mirror!(mirror3b, super::T3B, 4032, super::mirror4::update);
slide!(slide3_16k, super::T3, 3008, 16384, super::mirror4::update);
slide!(slide3b_16k, super::T3B, 4032, 16384, super::mirror4::update);
slide!(slide3b_8k, super::T3B, 4032, 12288, super::mirror4::update);
mirror!(mirror4c, super::T4C, 864, super::tables);
mirror!(mirror4x8, super::T4X8, 2400, super::mirror4::update);

/// A ring of `R` bytes in which each value is stored once. A lap is cut where a tap stops
/// reading the lap before and starts reading this one, so within a piece every tap is a fixed
/// distance from the write position. The 32 bytes after the ring repeat its first 32, for the
/// step that straddles such a cut.
macro_rules! seg {
    ($name:ident, $taps:expr, $r:expr, $next:path) => {
        pub mod $name {
            use super::word;
            const K: usize = $taps.len();
            const TAPS: [usize; K] = $taps;
            pub const R: usize = $r;
            const S: usize = R + 32;
            const _: () = assert!(R % 32 == 0 && R >= TAPS[K - 1] && TAPS[0] >= 32);

            /// Folds `msg` into `t[at..]`. Tap `k` reads from `src[k]` on, and moves `inc[k]`
            /// bytes a step: 32, or 0 to stay on a block of zeros.
            #[inline(never)]
            fn run(t: &mut [u8; S], msg: &[u8], mut at: usize, mut src: [usize; K], inc: [usize; K]) {
                for step in msg.chunks_exact(32) {
                    let mut x = [0; 4];
                    for i in 0..4 {
                        x[i] = word(step, 8 * i);
                    }
                    for k in 0..K {
                        // One comparison a tap; without it the slice costs two.
                        assert!(src[k] <= S - 32);
                        let s = &t[src[k]..src[k] + 32];
                        for i in 0..4 {
                            x[i] ^= word(s, 8 * i);
                        }
                        src[k] += inc[k];
                    }
                    assert!(at <= S - 32);
                    let d = &mut t[at..at + 32];
                    for i in 0..4 {
                        d[8 * i..][..8].copy_from_slice(&x[i].to_ne_bytes());
                    }
                    at += 32;
                }
            }

            /// One lap's worth of `msg` at most, from `at` on, piece by piece. With `last`,
            /// what's written isn't read again: a tap past its cut reads zeros instead.
            #[inline(always)]
            fn lap<'a>(t: &mut [u8; S], mut msg: &'a [u8], mut at: usize, last: bool) -> &'a [u8] {
                while at < R && !msg.is_empty() {
                    let mut end = if at == 0 { 32 } else { R };
                    let (mut src, mut inc) = ([R; K], [0; K]);
                    for k in 0..K {
                        if at < TAPS[k] {
                            src[k] = at + R - TAPS[k];
                            inc[k] = 32;
                            end = end.min((TAPS[k] + 31) & !31);
                        } else if !last {
                            src[k] = at - TAPS[k];
                            inc[k] = 32;
                        }
                    }
                    let (piece, more) = msg.split_at((end - at).min(msg.len()));
                    run(t, piece, at, src, inc);
                    if at == 0 && !last {
                        t.copy_within(..32, R);
                    }
                    at += piece.len();
                    msg = more;
                }
                msg
            }

            #[repr(align(64))]
            struct Ring([u8; S]);

            #[inline(never)]
            pub fn update(prev: u32, buf: &[u8]) -> u32 {
                let (buf, tail) = buf.split_at(buf.len() & !31);
                let (mut folded, rest) = buf.split_at(buf.len().saturating_sub(R));
                let t = &mut Ring([0; S]).0;
                // Start partway around, so that the fold ends where the ring does.
                let mut at = (R - folded.len() % R) % R;
                let first = (at + R - TAPS[K - 1]) % R;
                t[first..][..4].copy_from_slice(&(!prev).to_le_bytes());
                if first < 32 {
                    t.copy_within(..32, R);
                }
                while !folded.is_empty() {
                    folded = lap(t, folded, at, false);
                    at = 0;
                }
                t[R..].fill(0);
                lap(t, rest, 0, true);
                let crc = $next(!0, &t[..rest.len()]);
                super::tables(crc, tail)
            }
        }
    };
}

seg!(seg3, super::T3, 3008, super::mirror4::update);
seg!(seg3b, super::T3B, 4032, super::mirror4::update);
seg!(seg4, super::T4, 320, super::tables);

/// Shifts and XORs on 64-bit words: the same multiple at bit scale, so a word goes 145, 183,
/// 211 and 300 bits ahead, and 5 words are left for the tables.
pub mod bit {
    #[inline(always)]
    fn le(c: &[u8]) -> u64 {
        u64::from_le_bytes(c.try_into().unwrap())
    }

    /// What the five words before a word carry into it; `w[4]` is the nearest.
    #[inline(always)]
    fn carry(w: &[u64; 5]) -> u64 {
        (w[3] << 17) ^ (w[3] << 55)
            ^ (w[2] >> 47) ^ (w[2] >> 9) ^ (w[2] << 19)
            ^ (w[1] >> 45) ^ (w[1] << 44)
            ^ (w[0] >> 20)
    }

    /// `buf` is whole words, at least five of them. Returns the CRC of `buf` from `prev`.
    #[inline(never)]
    pub fn update(prev: u32, buf: &[u8]) -> u32 {
        let (buf, tail) = buf.split_at(buf.len() & !7);
        let (head, last) = buf.split_at(buf.len().saturating_sub(40));
        let mut w = [0; 5];
        let mut state = u64::from(!prev);
        for c in head.chunks_exact(8) {
            let x = le(c) ^ state ^ carry(&w);
            state = 0;
            w = [w[1], w[2], w[3], w[4], x];
        }
        let mut out = [0; 40];
        for (c, o) in last.chunks_exact(8).zip(out.chunks_exact_mut(8)) {
            o.copy_from_slice(&(le(c) ^ state ^ carry(&w)).to_le_bytes());
            state = 0;
            w = [w[1], w[2], w[3], w[4], 0];
        }
        let crc = super::tables(!0, &out[..last.len()]);
        super::tables(crc, tail)
    }

    /// Two words a step: a word doesn't depend on the one before it.
    #[inline(never)]
    pub fn update2(prev: u32, buf: &[u8]) -> u32 {
        let (buf, tail) = buf.split_at(buf.len() & !7);
        let (head, last) = buf.split_at(buf.len().saturating_sub(40) & !15);
        let mut w = [0; 5];
        let mut state = u64::from(!prev);
        for c in head.chunks_exact(16) {
            let x = le(&c[..8]) ^ state ^ carry(&w);
            let y = le(&c[8..]) ^ carry(&[w[1], w[2], w[3], w[4], 0]);
            state = 0;
            w = [w[2], w[3], w[4], x, y];
        }
        let mut out = [0; 48];
        for (c, o) in last.chunks_exact(8).zip(out.chunks_exact_mut(8)) {
            o.copy_from_slice(&(le(c) ^ state ^ carry(&w)).to_le_bytes());
            state = 0;
            w = [w[1], w[2], w[3], w[4], 0];
        }
        let crc = super::tables(!0, &out[..last.len()]);
        super::tables(crc, tail)
    }
}

/// The tables on two halves of the buffer at once; a 4 KB table moves the first half's CRC
/// past the second.
pub mod two {
    const fn shift_table() -> [[u32; 256]; 4] {
        let mut t = [[0u32; 256]; 4];
        let mut j = 0;
        while j < 4 {
            let mut b = 0;
            while b < 256 {
                let mut c = (b as u32) << (8 * j);
                let mut bits = 0;
                while bits < 160 * 8 {
                    c = (c >> 1) ^ if c & 1 == 1 { 0xEDB8_8320 } else { 0 };
                    bits += 1;
                }
                t[j][b] = c;
                b += 1;
            }
            j += 1;
        }
        t
    }
    static SHIFT: [[u32; 256]; 4] = shift_table();

    /// `buf` is 320 bytes.
    #[inline(never)]
    pub fn update(prev: u32, buf: &[u8]) -> u32 {
        let (a, b) = buf.split_at(160);
        let (mut ca, mut cb) = (!prev, 0);
        for (x, y) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
            ca = crate::master::fold_16(ca, x);
            cb = crate::master::fold_16(cb, y);
        }
        let c = ca.to_le_bytes();
        !(SHIFT[0][c[0] as usize] ^ SHIFT[1][c[1] as usize] ^ SHIFT[2][c[2] as usize] ^ SHIFT[3][c[3] as usize] ^ cb)
    }
}

mirror!(mirror4_bit, super::T4, 320, super::bit::update);
mirror!(mirror4_bit2, super::T4, 320, super::bit::update2);
mirror!(mirror4_two, super::T4, 320, super::two::update);

/// The tables below 256 bytes, the bit-scale fold alone up to 768, and from there the PR's ring
/// with the bit-scale fold in place of the tables for what the ring leaves.
pub mod tier {
    pub const BIT_MIN: usize = 256;
    pub const FOLD_MIN: usize = 768;

    #[inline(never)]
    pub fn update(prev: u32, buf: &[u8]) -> u32 {
        if buf.len() >= FOLD_MIN {
            super::mirror4_bit::update(prev, buf)
        } else if buf.len() >= BIT_MIN {
            super::bit::update(prev, buf)
        } else {
            super::tables(prev, buf)
        }
    }
}

/// Six taps in two runs of neighbouring words: 1593, 1601, 1609 and 1625, and 1818 and 1842. A
/// step loads four new words from each run and keeps the four before them from the last step,
/// so a word costs two loads from the buffer where four separate taps cost four.
pub mod runs6 {
    use super::word;
    const P: usize = 1593;
    const Q: usize = 1818;
    pub const LAP: usize = 1888;
    pub const W: usize = 16384;

    #[inline(always)]
    fn fold<const SKIP: usize>(t: &mut [u8; W], msg: &[u8]) {
        // The words of each run just below the first step.
        let mut p = [0; 8];
        let mut q = [0; 8];
        for i in 0..4 {
            p[i + 4] = word(&t[..], LAP - 32 + 8 * i - P);
            q[i + 4] = word(&t[..], LAP - 32 + 8 * i - Q);
        }
        for (step, n) in msg.chunks_exact(32).zip(0..(W - LAP - SKIP) / 32) {
            let t = &mut t[n * 32..][..LAP + SKIP + 32];
            for i in 0..4 {
                p[i] = p[i + 4];
                q[i] = q[i + 4];
                p[i + 4] = word(t, LAP + 8 * i - P);
                q[i + 4] = word(t, LAP + 8 * i - Q);
            }
            let mut x = [0; 4];
            for i in 0..4 {
                // Tap `P + 8j` of word `i` is word `i - j` of the run: `p[4 + i - j]`.
                x[i] = word(step, 8 * i) ^ p[4 + i] ^ p[3 + i] ^ p[2 + i] ^ p[i] ^ q[4 + i] ^ q[1 + i];
            }
            for i in 0..4 {
                t[LAP + SKIP + 8 * i..][..8].copy_from_slice(&x[i].to_ne_bytes());
            }
        }
    }

    #[repr(align(64))]
    struct Buf([u8; W]);

    #[inline(never)]
    pub fn update(prev: u32, buf: &[u8]) -> u32 {
        let (buf, tail) = buf.split_at(buf.len() & !31);
        let (folded, rest) = buf.split_at(buf.len().saturating_sub(LAP));
        let t = &mut Buf([0; W]).0;
        t[LAP - (Q + 24)..][..4].copy_from_slice(&(!prev).to_le_bytes());
        let mut end = LAP;
        for chunk in folded.chunks(W - LAP) {
            t.copy_within(end - LAP..end, 0);
            fold::<0>(t, chunk);
            end = LAP + chunk.len();
        }
        t.copy_within(end - LAP..end, 0);
        t[LAP..2 * LAP].fill(0);
        fold::<LAP>(t, rest);
        let crc = super::mirror4::update(!0, &t[2 * LAP..][..rest.len()]);
        super::tables(crc, tail)
    }
}

/// Variants added later register here.
#[cfg(not(target_arch = "wasm32"))]
pub fn extra() -> Vec<(&'static str, fn(u32, &[u8]) -> u32, usize)> {
    vec![
        ("slide3b_16k", slide3b_16k::update, 352),
        ("slide3b_12k", slide3b_8k::update, 352),
        ("mirror4c", mirror4c::update, 864),
        ("mirror4x8", mirror4x8::update, 2400),
        ("tier", tier::update, 0),
        ("runs6", runs6::update, 1920),
        ("seg3", seg3::update, 3040),
        ("seg3b", seg3b::update, 4064),
        ("seg4", seg4::update, 352),
        ("bit", bit::update, 40),
        ("bit2", bit::update2, 48),
        ("mirror4_bit", mirror4_bit::update, 320),
        ("mirror4_bit2", mirror4_bit2::update, 320),
        ("mirror4_two", mirror4_two::update, 320),
    ]
}

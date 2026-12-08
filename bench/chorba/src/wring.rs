//! A ring of 64-bit words whose taps are a whole number of words back: the same multiple of
//! the polynomial at word scale (64 times the bit scale). The ring is an array of `u64`, so its
//! loads and stores are aligned whatever the target; only the message is read unaligned.
//!
//! Safe Rust, `core` only, builds on 1.63.

use crate::master::update_fast_16 as tables;
use crate::variants::bit;

/// How many words back each tap reads.
const TAPS: [usize; 4] = [145, 183, 211, 300];
/// Words in a lap: a multiple of the 4-word step, and at least 4 more than the furthest tap so
/// the last lap never reads a word it has already replaced.
pub const LAP: usize = 304;

#[inline(always)]
fn word(c: &[u8]) -> u64 {
    u64::from_ne_bytes(c.try_into().unwrap())
}

#[inline(never)]
fn fold(t: &mut [u64; 2 * LAP], msg: &[u8], mut at: usize, mirror: bool) {
    for step in msg.chunks_exact(32) {
        if at > LAP - 4 {
            at = 0;
        }
        let t = &mut t[at..][..LAP + 4];
        for i in 0..4 {
            let mut x = word(&step[8 * i..][..8]);
            for tap in TAPS {
                x ^= t[LAP + i - tap];
            }
            if mirror {
                t[LAP + i] = x;
            }
            t[i] = x;
        }
        at += 4;
    }
}

/// `buf` is at least `8 * LAP` bytes.
#[inline(never)]
pub fn update(prev: u32, buf: &[u8]) -> u32 {
    let (buf, tail) = buf.split_at(buf.len() & !31);
    let (folded, rest) = buf.split_at(buf.len().saturating_sub(8 * LAP));
    let mut t = [0u64; 2 * LAP];
    let at = (LAP - folded.len() / 8 % LAP) % LAP;
    let p = (!prev).to_le_bytes();
    t[LAP + at - TAPS[3]] = u64::from_ne_bytes([p[0], p[1], p[2], p[3], 0, 0, 0, 0]);
    fold(&mut t, folded, at, true);
    for x in t[LAP..].iter_mut() {
        *x = 0;
    }
    fold(&mut t, rest, 0, false);
    let mut out = [0u8; 8 * LAP];
    for (o, x) in out.chunks_exact_mut(8).zip(t.iter()) {
        o.copy_from_slice(&x.to_ne_bytes());
    }
    let crc = bit::update(!0, &out[..rest.len()]);
    tables(crc, tail)
}

/// The bit-scale fold over a copy of the message in an aligned block, so that a target without
/// unaligned loads reads whole words instead of putting each one together from bytes.
pub mod bounce {
    use super::tables;

    const BLOCK: usize = 256;

    #[repr(align(8))]
    struct Block([u8; BLOCK]);

    #[inline(always)]
    fn carry(w: &[u64; 5]) -> u64 {
        (w[3] << 17) ^ (w[3] << 55)
            ^ (w[2] >> 47) ^ (w[2] >> 9) ^ (w[2] << 19)
            ^ (w[1] >> 45) ^ (w[1] << 44)
            ^ (w[0] >> 20)
    }

    #[inline(never)]
    pub fn update(prev: u32, buf: &[u8]) -> u32 {
        let (buf, tail) = buf.split_at(buf.len() & !7);
        let (head, last) = buf.split_at(buf.len().saturating_sub(40));
        let mut w = [0; 5];
        let mut state = u64::from(!prev);
        let mut block = Block([0; BLOCK]);
        for chunk in head.chunks(BLOCK) {
            let b = &mut block.0;
            b[..chunk.len()].copy_from_slice(chunk);
            for i in 0..chunk.len() / 8 {
                let x = u64::from_le_bytes(b[8 * i..8 * i + 8].try_into().unwrap()) ^ state ^ carry(&w);
                state = 0;
                w = [w[1], w[2], w[3], w[4], x];
            }
        }
        let mut out = [0; 40];
        for (c, o) in last.chunks_exact(8).zip(out.chunks_exact_mut(8)) {
            let x = u64::from_le_bytes(c.try_into().unwrap()) ^ state ^ carry(&w);
            o.copy_from_slice(&x.to_le_bytes());
            state = 0;
            w = [w[1], w[2], w[3], w[4], 0];
        }
        let crc = tables(!0, &out[..last.len()]);
        tables(crc, tail)
    }
}

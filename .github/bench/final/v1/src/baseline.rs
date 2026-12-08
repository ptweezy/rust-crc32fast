use crate::table::CRC32_TABLE;

/// Folds the first 16 bytes of `block` into `crc`.
///
/// `block` must be at least 16 bytes long. The decode is explicitly
/// little-endian, so the result is identical on big-endian targets.
#[inline(always)]
fn fold_16(crc: u32, block: &[u8]) -> u32 {
    let w0 = u32::from_le_bytes([block[0], block[1], block[2], block[3]]) ^ crc;
    CRC32_TABLE[0x0][block[0xf] as usize]
        ^ CRC32_TABLE[0x1][block[0xe] as usize]
        ^ CRC32_TABLE[0x2][block[0xd] as usize]
        ^ CRC32_TABLE[0x3][block[0xc] as usize]
        ^ CRC32_TABLE[0x4][block[0xb] as usize]
        ^ CRC32_TABLE[0x5][block[0xa] as usize]
        ^ CRC32_TABLE[0x6][block[0x9] as usize]
        ^ CRC32_TABLE[0x7][block[0x8] as usize]
        ^ CRC32_TABLE[0x8][block[0x7] as usize]
        ^ CRC32_TABLE[0x9][block[0x6] as usize]
        ^ CRC32_TABLE[0xa][block[0x5] as usize]
        ^ CRC32_TABLE[0xb][block[0x4] as usize]
        ^ CRC32_TABLE[0xc][(w0 >> 24) as usize]
        ^ CRC32_TABLE[0xd][((w0 >> 16) & 0xFF) as usize]
        ^ CRC32_TABLE[0xe][((w0 >> 8) & 0xFF) as usize]
        ^ CRC32_TABLE[0xf][(w0 & 0xFF) as usize]
}

/// Folds the first 8 bytes of `block` into `crc` (slicing-by-8).
#[inline(always)]
fn fold_8(crc: u32, block: &[u8]) -> u32 {
    let w0 = u32::from_le_bytes([block[0], block[1], block[2], block[3]]) ^ crc;
    CRC32_TABLE[0x0][block[7] as usize]
        ^ CRC32_TABLE[0x1][block[6] as usize]
        ^ CRC32_TABLE[0x2][block[5] as usize]
        ^ CRC32_TABLE[0x3][block[4] as usize]
        ^ CRC32_TABLE[0x4][(w0 >> 24) as usize]
        ^ CRC32_TABLE[0x5][((w0 >> 16) & 0xFF) as usize]
        ^ CRC32_TABLE[0x6][((w0 >> 8) & 0xFF) as usize]
        ^ CRC32_TABLE[0x7][(w0 & 0xFF) as usize]
}

/// Folds the first 4 bytes of `block` into `crc` (slicing-by-4).
#[inline(always)]
fn fold_4(crc: u32, block: &[u8]) -> u32 {
    let w0 = u32::from_le_bytes([block[0], block[1], block[2], block[3]]) ^ crc;
    CRC32_TABLE[0x0][(w0 >> 24) as usize]
        ^ CRC32_TABLE[0x1][((w0 >> 16) & 0xFF) as usize]
        ^ CRC32_TABLE[0x2][((w0 >> 8) & 0xFF) as usize]
        ^ CRC32_TABLE[0x3][(w0 & 0xFF) as usize]
}

// Folding without tables
// ----------------------
//
// A CRC is the remainder of the message, read as a polynomial over GF(2), modulo the CRC
// polynomial, so adding a multiple of the CRC polynomial to the message doesn't change it.
// `x^300 + x^155 + x^117 + x^89 + 1` is a multiple with only five terms. So is its eighth power,
// `x^2400 + x^1240 + x^936 + x^712 + 1`, because squaring over GF(2) just doubles the exponents.
// Add that one to the message with its top term on some byte: the byte is XORed with itself,
// which leaves zero, and into the bytes 145, 183, 211 and 300 places after it, where the other
// four terms land.
//
// Doing this to every byte in turn, front to back, clears all of the message but its end with
// nothing but XORs. If `t[i]` is what byte `i` holds when its turn comes, then
//
//     t[i] = message[i] ^ t[i - 145] ^ t[i - 183] ^ t[i - 211] ^ t[i - 300]
//
// which takes the last 300 values of `t` and no more. No value depends on one less than 145 bytes
// back, so this can run a word, or a vector of them, at a time.
//
// The idea of folding a CRC along a sparse multiple of its polynomial is from Sam Russell,
// "Chorba: A novel CRC32 implementation" (<https://arxiv.org/abs/2412.16398>).

/// How far ahead, in bytes, a folded byte goes.
const TAPS: [usize; 4] = [145, 183, 211, 300];

/// The values of `t` are kept in a ring this many bytes around. That's the furthest tap, plus a
/// word so that the oldest value still needed isn't the one being replaced, rounded up so the
/// ring is filled in whole 16-byte vectors.
const LAP: usize = 320;

/// The ring, followed by a copy of its first word, so that a word can be read from any position
/// in the ring without wrapping.
const RING: usize = LAP + 8;

/// What's left of a folded message: the reach of the furthest tap, rounded up to whole words.
const UNFOLDED: usize = 304;

/// The shortest input that's folded. The tables still have to finish `UNFOLDED` bytes, and the
/// first and last laps cost about as much as another full one, so below two laps' worth the
/// tables are faster on their own.
const FOLD_MIN: usize = 2 * LAP;

/// Reads the 8 bytes at `i`. Folding only XORs bytes with bytes, so their order doesn't matter.
#[inline(always)]
fn word(bytes: &[u8], i: usize) -> u64 {
    u64::from_ne_bytes(bytes[i..i + 8].try_into().unwrap())
}

/// Computes words `lo..hi` of a lap, skipping those before `from`.
///
/// Word `w` of a lap belongs at `ring[8 * w..]`. A tap that reaches back past the start of the lap
/// finds its value where the previous lap left it, further along the ring; the callers split a lap
/// where that changes for one of the taps, so that here every source is a fixed distance from the
/// destination, and `lo` and `hi` are constants, so that the loop can be unrolled and vectorized.
///
/// In the `last` lap the message isn't folded any further: the taps that reach into this lap are
/// left out, which leaves each word holding only what earlier laps owe it.
#[inline(always)]
fn fold_words(ring: &mut [u8; RING], msg: &[u8], lo: usize, hi: usize, from: usize, last: bool) {
    let msg = &msg[..8 * hi];
    for w in lo.max(from)..hi {
        let mut t = word(msg, 8 * w);
        for &tap in &TAPS {
            let from_previous_lap = 8 * lo < tap;
            if from_previous_lap || !last {
                t ^= word(ring, (8 * lo + LAP - tap) % LAP + 8 * (w - lo));
            }
        }
        ring[8 * w..8 * w + 8].copy_from_slice(&t.to_ne_bytes());
    }
}

/// Folds the `LAP` bytes of `msg` (`UNFOLDED` bytes for the `last` lap) into `ring`.
#[inline(always)]
fn fold_lap(ring: &mut [u8; RING], msg: &[u8], from: usize, last: bool) {
    // The first word a tap reads entirely from this lap.
    let turn = TAPS.map(|tap| (tap + 7) / 8);

    fold_words(ring, msg, 0, 1, from, last);
    // A word that starts less than 8 bytes before the end of the ring continues at its start.
    // Keep that after the end: this lap's first word, or for the last lap nothing at all.
    if last {
        ring[LAP..].fill(0);
    } else {
        ring.copy_within(..8, LAP);
    }
    fold_words(ring, msg, 1, turn[0], from, last);
    fold_words(ring, msg, turn[0], turn[1], from, last);
    fold_words(ring, msg, turn[1], turn[2], from, last);
    fold_words(ring, msg, turn[2], turn[3], from, last);
    if !last {
        fold_words(ring, msg, turn[3], LAP / 8, from, last);
    }
}

/// Folds all of `buf` but its last `UNFOLDED` bytes, or up to 3 more, into those, then finishes
/// with the tables. `buf` must be at least `FOLD_MIN` bytes long.
///
/// Kept out of line so that shorter inputs don't pay for its stack frame, which holds the ring.
#[inline(never)]
fn update_fold(prev: u32, buf: &[u8]) -> u32 {
    // Fold a multiple of 4 bytes, so that the state fits in the first of them, in whole laps
    // after a first one that makes up the difference.
    let (folded, rest) = buf.split_at((buf.len() - UNFOLDED) & !3);
    let (first, laps) = folded.split_at((folded.len() - 1) % LAP + 1);

    // Start the first lap late rather than end it early: zeros fold to zeros, so the part of it
    // that's skipped is as if the message began with that many zero bytes, which a CRC without
    // its initial state ignores. The state is XORed into the first four bytes that are there.
    let mut ring = [0; RING];
    let mut lap = [0; LAP];
    let skipped = LAP - first.len();
    lap[skipped..].copy_from_slice(first);
    for (byte, state) in lap[skipped..].iter_mut().zip((!prev).to_le_bytes()) {
        *byte ^= state;
    }
    fold_lap(&mut ring, &lap, skipped / 8, false);
    for lap in laps.chunks_exact(LAP) {
        fold_lap(&mut ring, lap, 0, false);
    }
    fold_lap(&mut ring, rest, 0, true);

    // The ring now starts with a message that has the same CRC from a zero state as everything up
    // to here has from `prev`.
    let crc = update_fast_16(!0, &ring[..UNFOLDED]);
    update_fast_16(crc, &rest[UNFOLDED..])
}

/// Updates the CRC `prev` with `buf`, by whichever of the methods here is fastest for its length.
#[allow(dead_code)]
pub(crate) fn update(prev: u32, buf: &[u8]) -> u32 {
    if buf.len() < FOLD_MIN {
        update_fast_16(prev, buf)
    } else {
        update_fold(prev, buf)
    }
}

pub(crate) fn update_fast_16(prev: u32, mut buf: &[u8]) -> u32 {
    const UNROLL: usize = 4;
    const BYTES_AT_ONCE: usize = 16 * UNROLL;

    if buf.len() >= FOLD_MIN {
        return update_fold(prev, buf);
    }

    let mut crc = !prev;

    while buf.len() >= BYTES_AT_ONCE {
        for _ in 0..UNROLL {
            crc = fold_16(crc, buf);
            buf = &buf[16..];
        }
    }

    // Fold whatever whole 16-byte blocks remain rather than handing them to the
    // byte-at-a-time loop.
    while buf.len() >= 16 {
        crc = fold_16(crc, buf);
        buf = &buf[16..];
    }

    update_short(!crc, buf)
}

/// Like `update_fast_16`, but without the 16-byte loops, for buffers shorter than 16 bytes.
///
/// Up to 3 bytes go straight to the byte loop. Longer buffers are folded out of line, so a caller
/// that inlines this doesn't need the extra registers the slicing code uses.
#[inline]
pub(crate) fn update_short(prev: u32, buf: &[u8]) -> u32 {
    if buf.len() < 4 {
        update_slow(prev, buf)
    } else {
        update_4_to_15(prev, buf)
    }
}

#[inline(never)]
fn update_4_to_15(prev: u32, mut buf: &[u8]) -> u32 {
    let mut crc = !prev;

    if buf.len() >= 8 {
        crc = fold_8(crc, buf);
        buf = &buf[8..];
    }
    if buf.len() >= 4 {
        crc = fold_4(crc, buf);
        buf = &buf[4..];
    }

    update_slow(!crc, buf)
}

pub(crate) fn update_slow(prev: u32, buf: &[u8]) -> u32 {
    let mut crc = !prev;

    for &byte in buf.iter() {
        crc = CRC32_TABLE[0][((crc as u8) ^ byte) as usize] ^ (crc >> 8);
    }

    !crc
}

#[cfg(test)]
mod test {
    #[test]
    fn slow() {
        assert_eq!(super::update_slow(0, b""), 0);

        // test vectors from the iPXE project (input and output are bitwise negated)
        assert_eq!(super::update_slow(!0x12345678, b""), !0x12345678);
        assert_eq!(super::update_slow(!0xffffffff, b"hello world"), !0xf2b5ee7a);
        assert_eq!(super::update_slow(!0xffffffff, b"hello"), !0xc9ef5979);
        assert_eq!(super::update_slow(!0xc9ef5979, b" world"), !0xf2b5ee7a);

        // Some vectors found on Rosetta code
        assert_eq!(super::update_slow(0, b"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00"), 0x190A55AD);
        assert_eq!(super::update_slow(0, b"\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF"), 0xFF6CAB0B);
        assert_eq!(super::update_slow(0, b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0A\x0B\x0C\x0D\x0E\x0F\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1A\x1B\x1C\x1D\x1E\x1F"), 0x91267E8A);
    }

    quickcheck::quickcheck! {
        fn fast_16_is_the_same_as_slow(crc: u32, bytes: Vec<u8>) -> bool {
            super::update_fast_16(crc, &bytes) == super::update_slow(crc, &bytes)
        }
    }

    // Every length from just below where folding starts to a few laps past it, so that the first
    // lap starts at each of its words and at each position within one.
    #[test]
    fn fold_is_the_same_as_slow() {
        let mut data = vec![0u8; super::FOLD_MIN + 4 * super::LAP + 16];
        let mut s: u32 = 0x1234_5678;
        for byte in data.iter_mut() {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *byte = (s >> 24) as u8;
        }

        for len in super::FOLD_MIN - 2..data.len() - 7 {
            let offset = len % 8;
            let crc = (len as u32).wrapping_mul(0x9E37_79B9);
            let slice = &data[offset..offset + len];
            assert_eq!(
                super::update(crc, slice),
                super::update_slow(crc, slice),
                "mismatch for len={len} offset={offset} crc={crc:#010x}",
            );
        }
    }

    // Long enough for the ring to go around many times, and inputs that leave it all zeros or
    // all ones.
    #[test]
    fn fold_of_long_and_uniform_inputs() {
        let mut data = vec![0u8; 70_001];
        for (i, byte) in data.iter_mut().enumerate() {
            *byte = (i as u32).wrapping_mul(0x9E37_79B9).to_le_bytes()[3];
        }
        for &crc in &[0, 0xFFFF_FFFF, 0xDEAD_BEEF] {
            for &len in &[4096, 65536, 70_001] {
                for bytes in [&data[..len], &vec![0u8; len][..], &vec![0xFFu8; len][..]] {
                    assert_eq!(super::update(crc, bytes), super::update_slow(crc, bytes));
                }
            }
        }
    }

    // The multiple of the CRC polynomial that the fold relies on, checked a byte at a time: one
    // byte has the same CRC, from a zero state, as the four bytes it's folded into.
    #[test]
    fn taps_cancel_a_byte() {
        let far = super::TAPS[3];
        let mut one = vec![0u8; far + 1];
        one[0] = 0xA5;
        let mut folded = vec![0u8; far + 1];
        for &tap in &super::TAPS {
            folded[tap] = 0xA5;
        }
        assert_eq!(
            super::update_slow(!0, &one),
            super::update_slow(!0, &folded)
        );
    }
}

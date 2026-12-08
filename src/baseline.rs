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
//
// A CRC is the message's remainder modulo the CRC polynomial, over GF(2), so adding a multiple of
// that polynomial to the message doesn't change it. `x^300 + x^155 + x^117 + x^89 + 1` is such a
// multiple, and so is its eighth power, `x^2400 + x^1240 + x^936 + x^712 + 1`: squaring over GF(2)
// only doubles the exponents. Added with its top term on a byte, that one clears the byte and XORs
// it into the bytes 145, 183, 211 and 300 places after it. Doing so to every byte in turn leaves
//
//     t[i] = message[i] ^ t[i - 145] ^ t[i - 183] ^ t[i - 211] ^ t[i - 300]
//
// in place of byte `i`, and only the last 300 of those are left for the tables. No value depends
// on one less than 145 bytes back, so whole words are done at a time. The idea is from Sam
// Russell, "Chorba: A novel CRC32 implementation" (<https://arxiv.org/abs/2412.16398>).

/// How far ahead, in bytes, a folded byte goes.
const TAPS: [usize; 4] = [145, 183, 211, 300];
/// The length of the ring that holds the last values of `t`: the furthest tap, in whole steps.
const LAP: usize = 320;
/// The shortest input that's folded. Below it the tables, which still finish `LAP` bytes, win.
const FOLD_MIN: usize = 768;

/// Folds `msg` into the ring `t` from position `at` on, 32 bytes a step.
///
/// With `mirror`, each value is stored twice, `LAP` bytes apart. The value a tap reads is then at
/// `LAP + at - tap`, in the first copy if it's from the previous lap and in the second if it's
/// from this one, and the loop needs no other case. The four words of a step don't depend on
/// each other, so the compiler makes vectors of them where it can.
#[inline(never)]
fn fold(t: &mut [u8; 2 * LAP], msg: &[u8], mut at: usize, mirror: bool) {
    let word = |bytes: &[u8], i: usize| u64::from_ne_bytes(bytes[i..i + 8].try_into().unwrap());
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
            // The second copy first: in that order the loop is about 10% faster on Apple's cores.
            if mirror {
                t[LAP + i..LAP + i + 8].copy_from_slice(&x.to_ne_bytes());
            }
            t[i..i + 8].copy_from_slice(&x.to_ne_bytes());
        }
        at += 32;
    }
}

/// The ring, aligned so that no store to it is split between two cache lines or pages. Where the
/// stack puts it across two pages, the fold is otherwise up to 30% slower.
#[repr(align(64))]
struct Ring([u8; 2 * LAP]);

/// Folds the whole 32-byte steps of `buf`, all but the last `LAP` bytes of them, into those, and
/// finishes with the tables. Out of line, so that shorter inputs don't pay for the ring on the
/// stack.
#[inline(never)]
fn update_fold(prev: u32, buf: &[u8]) -> u32 {
    let (buf, tail) = buf.split_at(buf.len() & !31);
    let (folded, rest) = buf.split_at(buf.len().saturating_sub(LAP));
    // Start partway around the ring, so that the fold ends where the ring does. The state belongs
    // in the first four bytes of the message; put where their furthest tap reads, it's XORed
    // into them on the first step.
    let t = &mut Ring([0; 2 * LAP]).0;
    let at = (LAP - folded.len() % LAP) % LAP;
    t[LAP + at - TAPS[3]..][..4].copy_from_slice(&(!prev).to_le_bytes());
    fold(t, folded, at, true);
    // What the last lap carries into `rest` is one more lap, in which nothing is folded further:
    // the taps that would read this lap's values have to read zeros. They read the second copy,
    // so clear it and don't write it.
    t[LAP..].fill(0);
    fold(t, rest, 0, false);
    // The ring is now a message with the same CRC, from a zero state, as `buf` has from `prev`.
    let crc = update_fast_16(!0, &t[..LAP]);
    update_fast_16(crc, tail)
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

    // Every length from where folding starts to three laps past it, and a few long ones.
    #[test]
    fn fold_is_the_same_as_slow() {
        let data: Vec<u8> = (0..70_016u32).map(|i| ((i * 0x9E37) >> 11) as u8).collect();
        let lens = super::FOLD_MIN - 1..super::FOLD_MIN + 3 * super::LAP;
        for len in lens.chain([4096, 65_536, 70_001]) {
            let crc = (len as u32).wrapping_mul(0x9E37_79B9);
            let bytes = &data[len % 8..][..len];
            let slow = super::update_slow(crc, bytes);
            assert_eq!(super::update_fast_16(crc, bytes), slow, "{len}");
        }
    }
}

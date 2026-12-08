// The crate's portable baseline in four versions (`old`, `v1`, `evf`, `new`), exported for timing
// from JavaScript.
use std::cell::UnsafeCell;

const CAP: usize = (1 << 20) + 64;
struct Buf(UnsafeCell<[u8; CAP]>);
unsafe impl Sync for Buf {}
static DATA: Buf = Buf(UnsafeCell::new([0; CAP]));

fn data() -> &'static mut [u8; CAP] {
    unsafe { &mut *DATA.0.get() }
}

#[no_mangle]
pub extern "C" fn fill() {
    let mut s: u64 = 0x1234_5678_9abc | 1;
    for b in data().iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = (s >> 24) as u8;
    }
}

macro_rules! side {
    ($name:ident, $krate:ident) => {
        fn $name(crc: u32, buf: &[u8]) -> u32 {
            let mut h = $krate::Hasher::internal_new_baseline(crc, 0);
            h.update(buf);
            h.finalize()
        }
    };
}
side!(old, crc_old);
side!(v1, crc_v1);
side!(evf, crc_evf);
side!(new, crc_new);

/// Bit-at-a-time CRC-32, as the reference.
fn bitwise(init: u32, buf: &[u8]) -> u32 {
    let mut crc = !init;
    for &b in buf {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Returns the number of (side, length) pairs in 0..4000 that differ from the bitwise CRC.
#[no_mangle]
pub extern "C" fn mismatches() -> u32 {
    let d = data();
    let mut bad = 0;
    for len in 0..4000 {
        let s = &d[len % 5..len % 5 + len];
        let want = bitwise(len as u32, s);
        for f in [old, v1, evf, new] {
            bad += (f(len as u32, s) != want) as u32;
        }
    }
    bad
}

macro_rules! run {
    ($name:ident, $f:path) => {
        #[no_mangle]
        pub extern "C" fn $name(len: usize, iters: u32) -> u32 {
            let d = &data()[1..1 + len];
            let mut c = 0;
            for _ in 0..iters {
                c = $f(c, std::hint::black_box(d));
            }
            c
        }
    };
}
run!(run_old, old);
run!(run_v1, v1);
run!(run_evf, evf);
run!(run_new, new);

macro_rules! phase {
    ($name:ident, $f:path) => {
        /// The same call on a message that starts `off` bytes into the buffer.
        #[no_mangle]
        pub extern "C" fn $name(len: usize, iters: u32, off: usize) -> u32 {
            let d = &data()[off..off + len];
            let mut c = 0;
            for _ in 0..iters {
                c = $f(c, std::hint::black_box(d));
            }
            c
        }
    };
}
phase!(phase_old, old);
phase!(phase_v1, v1);
phase!(phase_evf, evf);
phase!(phase_new, new);

// The harness's variants, exported for timing from JavaScript.
#![allow(dead_code)]
#[path = "../../src/old_baseline.rs"]
mod old_baseline;
#[path = "../../src/table.rs"]
mod table;
#[path = "../../src/v1.rs"]
mod v1;
#[path = "../../src/v5r.rs"]
mod v5r;
#[path = "../../src/p0.rs"]
mod p0;
#[path = "../../src/ev.rs"]
mod ev;
#[path = "../../src/evs.rs"]
mod evs;
#[path = "../../src/v9.rs"]
mod v9;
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

type F = fn(u32, &[u8]) -> u32;
const NEW: [F; 6] = [v1::update, v5r::update_fast_16, p0::update_fast_16, ev::update_fast_16, evs::update_fast_16, v9::update_fast_16];

/// Returns the number of (variant, length) pairs in 0..4000 that differ from the bytewise CRC.
#[no_mangle]
pub extern "C" fn mismatches() -> u32 {
    let d = data();
    let mut bad = 0;
    for len in 0..4000 {
        let s = &d[len % 5..len % 5 + len];
        let want = old_baseline::update_slow(len as u32, s);
        for f in NEW {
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
run!(run_old, old_baseline::update_fast_16);
run!(run_v1, v1::update);
run!(run_v5r, v5r::update_fast_16);
run!(run_p0, p0::update_fast_16);
run!(run_ev, ev::update_fast_16);
run!(run_evs, evs::update_fast_16);
run!(run_v9, v9::update_fast_16);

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
phase!(phase_v1, v1::update);
phase!(phase_v5r, v5r::update_fast_16);
phase!(phase_p0, p0::update_fast_16);
phase!(phase_ev, ev::update_fast_16);
phase!(phase_evs, evs::update_fast_16);
phase!(phase_v9, v9::update_fast_16);

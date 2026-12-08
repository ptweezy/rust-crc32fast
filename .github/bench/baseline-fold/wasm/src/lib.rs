// The harness's variants, exported for timing from JavaScript.
#![allow(dead_code)]
#[path = "../../src/old_baseline.rs"]
mod old_baseline;
#[path = "../../src/table.rs"]
mod table;
#[path = "../../src/v1.rs"]
mod v1;
#[path = "../../src/v7.rs"]
mod v7;
#[path = "../../src/v8.rs"]
mod v8;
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
const NEW: [F; 3] = [v1::update, v7::update_fast_16, v8::update_fast_16];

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
run!(run_v7, v7::update_fast_16);
run!(run_v8, v8::update_fast_16);

/// Calls `f` from `d` frames further down the stack, 16 bytes per frame.
#[inline(never)]
fn deep(d: u32, f: F, data: &[u8], iters: u32) -> u32 {
    let pad = [d as u8; 8];
    std::hint::black_box(&pad);
    if d == 0 {
        let mut c = 0;
        for _ in 0..iters {
            c = f(c, std::hint::black_box(data));
        }
        c
    } else {
        deep(d - 1, f, data, iters) ^ pad[0] as u32
    }
}

macro_rules! sweep {
    ($name:ident, $f:path) => {
        #[no_mangle]
        pub extern "C" fn $name(len: usize, iters: u32, depth: u32) -> u32 {
            deep(depth, $f, &data()[1..1 + len], iters)
        }
    };
}
sweep!(sweep_v1, v1::update);
sweep!(sweep_v7, v7::update_fast_16);
sweep!(sweep_v8, v8::update_fast_16);

// The harness's variants, exported for timing from JavaScript.
#![allow(dead_code)]
#[path = "../../src/cur.rs"]
mod cur;
#[path = "../../src/old_baseline.rs"]
mod old_baseline;
#[path = "../../src/table.rs"]
mod table;
#[path = "../../src/v1.rs"]
mod v1;
#[path = "../../src/v3a.rs"]
mod v3a;
#[path = "../../src/v5.rs"]
mod v5;
#[path = "../../src/v5lo.rs"]
mod v5lo;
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
const NEW: [F; 5] = [
    v1::update,
    cur::update_fast_16,
    v3a::update_fast_16,
    v5::update_fast_16,
    v5lo::update_fast_16,
];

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
run!(run_cur, cur::update_fast_16);
run!(run_v3a, v3a::update_fast_16);
run!(run_v5, v5::update_fast_16);
run!(run_v5lo, v5lo::update_fast_16);

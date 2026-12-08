// Times the portable baseline on master (`old`) against versions of the XOR fold: the first one
// (`v1`), one with that version's lap and simpler ends (`v5r`), one whose lap is split at multiples
// of 16 bytes into runs short enough for the compiler to unroll and pair into vectors (`v8`), and
// that one with the wrap-around copy written a word at a time (`v9`).
#![allow(dead_code)]
mod old_baseline;
mod table;
mod v1;
mod v5r;
mod p0;
mod ev;
mod evs;
mod v9;
use std::hint::black_box;
use std::time::Instant;

type F = fn(u32, &[u8]) -> u32;

fn rng_fill(buf: &mut [u8], seed: u64) {
    let mut s = seed | 1;
    for b in buf.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = (s >> 24) as u8;
    }
}

#[inline(never)]
fn f_old(crc: u32, buf: &[u8]) -> u32 { old_baseline::update_fast_16(crc, buf) }
#[inline(never)]
fn f_v1(crc: u32, buf: &[u8]) -> u32 { v1::update(crc, buf) }
#[inline(never)]
fn f_v5r(crc: u32, buf: &[u8]) -> u32 { v5r::update_fast_16(crc, buf) }
#[inline(never)]
fn f_p0(crc: u32, buf: &[u8]) -> u32 { p0::update_fast_16(crc, buf) }
#[inline(never)]
fn f_ev(crc: u32, buf: &[u8]) -> u32 { ev::update_fast_16(crc, buf) }
#[inline(never)]
fn f_evs(crc: u32, buf: &[u8]) -> u32 { evs::update_fast_16(crc, buf) }
#[inline(never)]
fn f_v9(crc: u32, buf: &[u8]) -> u32 { v9::update_fast_16(crc, buf) }



#[inline(never)]
fn f_v5r(crc: u32, buf: &[u8]) -> u32 { v5r::update_fast_16(crc, buf) }
#[inline(never)]
fn f_v8(crc: u32, buf: &[u8]) -> u32 { v8::update_fast_16(crc, buf) }
#[inline(never)]
fn f_v9(crc: u32, buf: &[u8]) -> u32 { v9::update_fast_16(crc, buf) }

fn time(f: F, data: &[u8]) -> f64 {
    let mut iters = 1u64;
    loop {
        let t = Instant::now();
        for _ in 0..iters { black_box(f(black_box(0), black_box(data))); }
        if t.elapsed().as_micros() > 2000 { break; }
        iters *= 2;
    }
    let mut best = f64::MAX;
    for _ in 0..21 {
        let t = Instant::now();
        for _ in 0..iters { black_box(f(black_box(0), black_box(data))); }
        best = best.min(t.elapsed().as_nanos() as f64 / iters as f64);
    }
    best
}

#[inline(never)]
fn deep(d: usize, f: F, data: &[u8], iters: u64) -> u32 {
    let pad = [d as u8; 40];
    black_box(&pad);
    if d == 0 {
        STACK.with(|s| s.set(pad.as_ptr() as usize));
        let mut c = 0;
        for _ in 0..iters { c ^= black_box(f(black_box(0), black_box(data))); }
        c
    } else {
        deep(d - 1, f, data, iters) ^ pad[0] as u32
    }
}

thread_local! { static STACK: std::cell::Cell<usize> = std::cell::Cell::new(0); }

/// Times each variant at one size over many stack depths: prints the fastest, the median and the
/// slowest depth, and how many depths are more than 5% slower than the fastest.
fn sweep(fns: &[(&str, F)], size: usize) {
    let mut data = vec![0u8; size + 64];
    rng_fill(&mut data, 0xc0ffee ^ size as u64);
    let data = &data[1..1 + size];
    let iters = (40_000_000 / size as u64).max(1) / 16;
    for (name, f) in fns {
        let mut v = Vec::new();
        for d in 0..128 {
            let mut best = f64::MAX;
            for _ in 0..5 {
                let t = Instant::now();
                black_box(deep(d, *f, data, iters));
                best = best.min(t.elapsed().as_nanos() as f64 / iters as f64);
            }
            v.push(best);
            if std::env::var("DUMP").as_deref() == Ok(*name) {
                println!("  depth {d:>3}  stack {:>4}  {best:>9.1}", STACK.with(|s| s.get()) % 4096);
            }
        }
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let slow = v.iter().filter(|&&x| x > v[0] * 1.05).count();
        println!("{name:>5} {size:>8}  min {:>9.1}  median {:>9.1}  max {:>9.1}  slow depths {slow}/128", v[0], v[64], v[127]);
    }
}

/// Times each variant at one size over 64 message addresses, one byte apart from a page boundary,
/// to see how the speed depends on where the message lies relative to the ring.
fn phase(fns: &[(&str, F)], size: usize) {
    let mut store = vec![0u8; size + 8192];
    rng_fill(&mut store, 0xfeed ^ size as u64);
    let base = (4096 - store.as_ptr() as usize % 4096) % 4096;
    let iters = (20_000_000 / size as u64).max(1) / 8;
    for (name, f) in fns {
        let mut v = Vec::new();
        for off in 0..64 {
            let data = &store[base + off..base + off + size];
            let mut best = f64::MAX;
            for _ in 0..7 {
                let t = Instant::now();
                for _ in 0..iters { black_box(f(black_box(0), black_box(data))); }
                best = best.min(t.elapsed().as_nanos() as f64 / iters as f64);
            }
            v.push(best);
        }
        let mean = v.iter().sum::<f64>() / 64.0;
        let min = v.iter().cloned().fold(f64::MAX, f64::min);
        let max = v.iter().cloned().fold(0.0, f64::max);
        print!("phase {name:>4} {size:>8}  mean {mean:>9.1}  min {min:>9.1}  max {max:>9.1} |");
        for x in &v { print!(" {:.2}", x / min); }
        println!();
    }
}

fn main() {
    let fns: Vec<(&str, F)> = vec![("old", f_old), ("v1", f_v1), ("v5r", f_v5r), ("p0", f_p0), ("ev", f_ev), ("evs", f_evs), ("v9", f_v9)];
    let quiet = std::env::args().nth(1).as_deref() == Some("q");
    if std::env::args().nth(1).as_deref() == Some("phase") {
        let warm = Instant::now();
        while warm.elapsed().as_millis() < 300 { black_box(f_old(0, black_box(&[0u8; 4096][..]))); }
        for size in [4096, 65536] { phase(&fns[1..], size); }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("sweep") {
        let warm = Instant::now();
        while warm.elapsed().as_millis() < 300 { black_box(f_old(0, black_box(&[0u8; 4096][..]))); }
        for size in [4096, 65536] { sweep(&fns[1..], size); }
        return;
    }
    let mut data = vec![0u8; 300_000];
    rng_fill(&mut data, 0x1234_5678_9abc);
    for (name, f) in &fns[1..] {
        let mut n = 0;
        for len in (0..4000).chain([65535, 65536, 65537, 262144, 299_990]) {
            for (off, init) in [(0usize, 0u32), (1, 0xdead_beef), (3, !0), (7, 0x1234_5678)] {
                let s = &data[off..off + len];
                assert_eq!(f(init, s), old_baseline::update_slow(init, s), "{name} len={len} off={off}");
                n += 1;
            }
        }
        if !quiet { println!("{name}: {n} cases match the bytewise CRC"); }
    }
    // warm up the clock before the first cell
    let warm = Instant::now();
    while warm.elapsed().as_millis() < 300 { black_box(f_old(0, black_box(&data[..4096]))); }
    let sizes = [512usize, 544, 576, 608, 640, 704, 768, 1001, 1024, 1536, 2048, 4096, 4111, 16384, 65536, 1 << 20];
    if !quiet {
        print!("{:>9}", "bytes");
        for (name, _) in &fns { print!(" {:>10}", format!("{name} ns")); }
        for (name, _) in &fns[1..] { print!(" {:>7}", format!("{name} x")); }
        println!();
    }
    for &size in &sizes {
        let mut data = vec![0u8; size + 64];
        rng_fill(&mut data, 0xc0ffee ^ size as u64);
        let data = &data[1..1 + size];
        let t: Vec<f64> = fns.iter().map(|(_, f)| time(*f, data)).collect();
        print!("{:>9}", size);
        for x in &t { print!(" {:>10.1}", x); }
        for x in &t[1..] { print!(" {:>6.2}x", t[0] / x); }
        println!();
    }
}

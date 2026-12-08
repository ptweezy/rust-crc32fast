// Times the crate's portable baseline before (`old`) and after (`new`) a change, through
// `Hasher::internal_new_baseline`, so both sides are the code that the crate itself compiles to.
use std::hint::black_box;
use std::time::Instant;

type F = fn(u32, &[u8]) -> u32;

#[inline(never)]
fn f_old(crc: u32, buf: &[u8]) -> u32 {
    let mut h = crc_old::Hasher::internal_new_baseline(crc, 0);
    h.update(buf);
    h.finalize()
}

#[inline(never)]
fn f_new(crc: u32, buf: &[u8]) -> u32 {
    let mut h = crc_new::Hasher::internal_new_baseline(crc, 0);
    h.update(buf);
    h.finalize()
}

fn rng_fill(buf: &mut [u8], seed: u64) {
    let mut s = seed | 1;
    for b in buf.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = (s >> 24) as u8;
    }
}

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

/// Times each side at one size over 64 message addresses, one byte apart from a page boundary.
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
        println!("phase {name:>4} {size:>8}  mean {mean:>9.1}  min {min:>9.1}  max {max:>9.1}");
    }
}

fn main() {
    let fns: Vec<(&str, F)> = vec![("old", f_old), ("new", f_new)];
    let arg = std::env::args().nth(1);
    let quiet = arg.as_deref() == Some("q");
    let warm = Instant::now();
    while warm.elapsed().as_millis() < 300 { black_box(f_old(0, black_box(&[0u8; 4096][..]))); }
    if arg.as_deref() == Some("phase") {
        for size in [1024, 4096, 65536] { phase(&fns, size); }
        return;
    }
    if !quiet {
        let mut data = vec![0u8; 300_000];
        rng_fill(&mut data, 0x1234_5678_9abc);
        let mut n = 0;
        for len in (0..4000).chain([65535, 65536, 65537, 262144, 299_990]) {
            for (off, init) in [(0usize, 0u32), (1, 0xdead_beef), (3, !0), (7, 0x1234_5678)] {
                let s = &data[off..off + len];
                let want = if len <= 4000 { bitwise(init, s) } else { f_old(init, s) };
                assert_eq!(f_new(init, s), want, "new len={len} off={off}");
                assert_eq!(f_old(init, s), want, "old len={len} off={off}");
                n += 1;
            }
        }
        println!("new: {n} cases match the reference CRC");
        println!("{:>9} {:>10} {:>10} {:>7}", "bytes", "old ns", "new ns", "new x");
    }
    for size in [256usize, 512, 544, 576, 608, 640, 704, 768, 1001, 1024, 1536, 2048, 4096, 4111, 16384, 65536, 1 << 20] {
        let mut data = vec![0u8; size + 64];
        rng_fill(&mut data, 0xc0ffee ^ size as u64);
        let data = &data[1..1 + size];
        let t: Vec<f64> = fns.iter().map(|(_, f)| time(*f, data)).collect();
        println!("{:>9} {:>10.1} {:>10.1} {:>6.2}x", size, t[0], t[1], t[0] / t[1]);
    }
}

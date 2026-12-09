//! master against the cancel-fold port, interleaved in one process.
//! usage: bench-port sizes [offset] [rounds] | random <lo> <hi> [rounds] | check
use std::hint::black_box;
use std::time::Instant;

#[inline(never)]
fn master(crc: u32, data: &[u8]) -> u32 {
    let mut h = crc32fast_master::Hasher::new_with_initial(crc);
    h.update(data);
    h.finalize()
}

#[inline(never)]
fn port(crc: u32, data: &[u8]) -> u32 {
    let mut h = crc32fast::Hasher::new_with_initial(crc);
    h.update(data);
    h.finalize()
}

const VARIANTS: [(&str, fn(u32, &[u8]) -> u32); 2] = [("master", master), ("port", port)];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn buffer(len: usize) -> (Vec<u8>, usize) {
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    let mut data = vec![0u8; len + 8192];
    for b in data.iter_mut() {
        *b = rng.next() as u8;
    }
    let base = (64 - data.as_ptr() as usize % 64) % 64;
    (data, base)
}

fn warm_up(data: &[u8]) {
    let t0 = Instant::now();
    let mut crc = 0;
    while t0.elapsed().as_millis() < 300 {
        crc = port(crc, &data[..4096]);
    }
    black_box(crc);
}

fn stats(t: &mut [f64]) -> (f64, f64) {
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (t[0], t[t.len() / 2])
}

fn sizes(offset: usize, rounds: usize) {
    let sizes = [
        16384, 32768, 40959, 40960, 49152, 65536, 81919, 81920, 98304, 131072, 196608, 262143, 262144,
        524288, 1 << 20, 4 << 20,
    ];
    let (data, base) = buffer(4 << 20);
    warm_up(&data);
    println!("offset {offset}\nsize\tmaster_min\tport_min\tmaster_med\tport_med\tspeedup(min)\tspeedup(med)\tport GB/s");
    for &n in &sizes {
        let bytes = &data[base + offset..base + offset + n];
        let batch = (400_000 / n).clamp(2, 100_000);
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..rounds + 2 {
            for j in 0..2 {
                // Alternate which variant goes first.
                let k = if round % 2 == 0 { j } else { 1 - j };
                let f = VARIANTS[k].1;
                let mut crc = round as u32;
                let t = Instant::now();
                for _ in 0..batch {
                    crc = f(crc, black_box(bytes));
                }
                let ns = t.elapsed().as_nanos() as f64 / batch as f64;
                black_box(crc);
                if round >= 2 {
                    times[k].push(ns);
                }
            }
        }
        let (ml, mm) = stats(&mut times[0]);
        let (pl, pm) = stats(&mut times[1]);
        println!(
            "{n}\t{ml:.1}\t{pl:.1}\t{mm:.1}\t{pm:.1}\t{:.3}\t{:.3}\t{:.2}",
            ml / pl,
            mm / pm,
            n as f64 / pl
        );
    }
}

fn random(lo: usize, hi: usize, rounds: usize) {
    let (data, base) = buffer(hi + 64);
    let mut rng = Rng(0x0BAD_5EED_1234_5678);
    // Enough calls for about 4 MB per pass.
    let calls = (8 << 20) / (lo + hi) + 64;
    let jobs: Vec<(usize, usize)> = (0..calls)
        .map(|_| {
            let len = lo + rng.next() as usize % (hi - lo + 1);
            (base + rng.next() as usize % 64, len)
        })
        .collect();
    warm_up(&data);
    let mut times = [Vec::new(), Vec::new()];
    for round in 0..rounds + 2 {
        for j in 0..2 {
            let k = if round % 2 == 0 { j } else { 1 - j };
            let f = VARIANTS[k].1;
            let mut crc = round as u32;
            let t = Instant::now();
            for &(off, len) in &jobs {
                crc = f(crc, black_box(&data[off..off + len]));
            }
            let ns = t.elapsed().as_nanos() as f64 / jobs.len() as f64;
            black_box(crc);
            if round >= 2 {
                times[k].push(ns);
            }
        }
    }
    let (ml, mm) = stats(&mut times[0]);
    let (pl, pm) = stats(&mut times[1]);
    println!(
        "random {lo}..={hi}\tns/call min master {ml:.2} port {pl:.2} ({:.3}x)\tmedian master {mm:.2} port {pm:.2} ({:.3}x)",
        ml / pl,
        mm / pm
    );
}

fn check() {
    let (data, base) = buffer(1 << 20);
    let mut rng = Rng(77);
    for _ in 0..2000 {
        let len = rng.next() as usize % (1 << 20);
        let off = base + rng.next() as usize % 64;
        let init = rng.next() as u32;
        assert_eq!(master(init, &data[off..off + len]), port(init, &data[off..off + len]), "len {len}");
    }
    println!("check ok");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: usize| args.get(i).map_or(d, |s| s.parse().unwrap());
    match args.get(1).map(String::as_str) {
        Some("sizes") => sizes(num(2, 0), num(3, 41)),
        Some("random") => random(num(2, 1), num(3, 256), num(4, 41)),
        Some("check") => check(),
        _ => println!("usage: bench-port sizes [offset] [rounds] | random <lo> <hi> [rounds] | check"),
    }
}

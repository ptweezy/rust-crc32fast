//! The time of one CRC with a random length per call, so that branches on the length can't be
//! learned the way a benchmark of one fixed length lets them be.
//!
//! For each range of lengths, 64Ki (offset, length) pairs are drawn up front, more than a branch
//! predictor can remember, and the calls walk through them. `rand_<lo>/<hi>` hashes each slice with
//! `crc32fast::hash`, independently of the call before; `randchain_<lo>/<hi>` starts each CRC from
//! the result of the one before, so the calls can't overlap. Prints Criterion-style lines for
//! `compare.py`, with the median over batches of the time per call.

use std::hint::black_box;
use std::time::{Duration, Instant};

const RANGES: [(usize, usize); 6] = [
    (1, 64),
    (16, 256),
    (16, 2048),
    (64, 4096),
    (256, 16384),
    (256, 65536),
];

/// xorshift64*, so the draws don't need a dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The median time of one call of `f`, which makes `per` calls, from batches of about 3 ms.
fn time(per: usize, mut f: impl FnMut()) -> f64 {
    let start = Instant::now();
    let mut calls = 0u32;
    while start.elapsed() < Duration::from_millis(3) {
        f();
        calls += 1;
    }
    let mut batches: Vec<f64> = (0..21)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..calls {
                f();
            }
            start.elapsed().as_nanos() as f64 / f64::from(calls) / per as f64
        })
        .collect();
    batches.sort_by(|a, b| a.partial_cmp(b).unwrap());
    batches[batches.len() / 2]
}

fn report(what: &str, lo: usize, hi: usize, ns: f64) {
    println!("{what}_{lo}/{hi}");
    println!("                        time:   [{ns:.2} ns {ns:.2} ns {ns:.2} ns]");
}

fn main() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let data: Vec<u8> = (0..(65536 + 4096) as u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    const N: usize = 1 << 16;
    for &(lo, hi) in &RANGES {
        let slices: Vec<(usize, usize)> = (0..N)
            .map(|_| {
                let len = lo + rng.below(hi - lo + 1);
                (rng.below(data.len() - len + 1), len)
            })
            .collect();
        // Batches of 256 calls; each batch starts where the last one stopped, so all of `slices`
        // gets used.
        let mut i = 0;
        let ns = time(256, || {
            for _ in 0..256 {
                let (off, len) = slices[i % N];
                black_box(crc32fast::hash(black_box(&data[off..off + len])));
                i += 1;
            }
        });
        report("rand", lo, hi, ns);
        let mut crc = 0u32;
        let mut i = 0;
        let ns = time(256, || {
            for _ in 0..256 {
                let (off, len) = slices[i % N];
                let mut h = crc32fast::Hasher::new_with_initial(crc);
                h.update(&data[off..off + len]);
                crc = h.finalize();
                i += 1;
            }
        });
        black_box(crc);
        report("randchain", lo, hi, ns);
    }
}

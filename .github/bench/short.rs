//! The time of one CRC of a short input, where picking the kernel is a large part of the call.
//!
//! `sweep.rs` starts at 64 bytes and steps by 64. This covers 1 to 2048 bytes at the lengths
//! around each step of the kernels, with the calls back to back, in the ways a caller reaches
//! the kernels:
//!
//! - `hash/<len>`: `crc32fast::hash` written in the timed loop. It is `#[inline]`, so the choice
//!   of kernel is compiled into the loop.
//! - `upd/<len>`: a copy of a ready `Hasher`, one `update`, and `finalize`, likewise in the loop.
//! - `hashfn/<len>` and `updfn/<len>`: the same two inside a function that is never inlined, so
//!   the choice of kernel is compiled on its own, as it is in a caller that isn't a benchmark.
//! - `chain/<len>`: one `Hasher` fed over and over, so each CRC starts from the one before and
//!   the calls can't overlap.
//! - `randhash_<lo>/<hi>` and `randupd_<lo>/<hi>`: the two functions on a random length per call,
//!   from 64Ki draws, so that branches on the length can't be learned.
//!
//! Prints Criterion-style lines for `compare.py`: the fastest batch, the median, the slowest.

use std::hint::black_box;
use std::time::{Duration, Instant};

const LENS: [usize; 28] = [
    1, 8, 15, 16, 17, 24, 31, 32, 33, 48, 63, 64, 65, 96, 127, 128, 129, 192, 255, 256, 257, 320,
    384, 448, 512, 1024, 2047, 2048,
];
const RANGES: [(usize, usize); 4] = [(1, 64), (16, 64), (16, 256), (16, 2048)];
const BATCHES: usize = 25;

#[inline(never)]
fn hash_fn(buf: &[u8]) -> u32 {
    crc32fast::hash(buf)
}

#[inline(never)]
fn update_fn(ready: &crc32fast::Hasher, buf: &[u8]) -> u32 {
    let mut hasher = ready.clone();
    hasher.update(buf);
    hasher.finalize()
}

/// The time of one call of `f`, which makes `per` calls of the CRC, from batches of about two
/// milliseconds: the fastest batch, the median and the slowest.
fn time(per: usize, mut f: impl FnMut()) -> [f64; 3] {
    let start = Instant::now();
    let mut calls = 0u32;
    while start.elapsed() < Duration::from_millis(2) {
        for _ in 0..16 {
            f();
        }
        calls += 16;
    }
    let mut batches: Vec<f64> = (0..BATCHES)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..calls {
                f();
            }
            start.elapsed().as_nanos() as f64 / f64::from(calls) / per as f64
        })
        .collect();
    batches.sort_by(|a, b| a.partial_cmp(b).unwrap());
    [batches[0], batches[BATCHES / 2], batches[BATCHES - 1]]
}

fn report(what: &str, n: usize, [lo, mid, hi]: [f64; 3]) {
    println!("{what}/{n}");
    println!("                        time:   [{lo:.3} ns {mid:.3} ns {hi:.3} ns]");
}

/// xorshift64*, so the draws don't need a dependency.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) % n as u64) as usize
    }
}

fn main() {
    let data: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let ready = crc32fast::Hasher::new();

    for &len in &LENS {
        let buf = &data[..len];
        report(
            "hash",
            len,
            time(1, || {
                black_box(crc32fast::hash(black_box(buf)));
            }),
        );
        report(
            "upd",
            len,
            time(1, || {
                let mut hasher = ready.clone();
                hasher.update(black_box(buf));
                black_box(hasher.finalize());
            }),
        );
        report(
            "hashfn",
            len,
            time(1, || {
                black_box(hash_fn(black_box(buf)));
            }),
        );
        report(
            "updfn",
            len,
            time(1, || {
                black_box(update_fn(&ready, black_box(buf)));
            }),
        );
        let mut hasher = crc32fast::Hasher::new();
        report("chain", len, time(1, || hasher.update(black_box(buf))));
        black_box(hasher.finalize());
    }

    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    const N: usize = 1 << 16;
    for &(lo, hi) in &RANGES {
        let slices: Vec<(usize, usize)> = (0..N)
            .map(|_| {
                let len = lo + rng.below(hi - lo + 1);
                (rng.below(data.len() - len + 1), len)
            })
            .collect();
        // Each batch of 256 calls starts where the last one stopped, so all of `slices` is used.
        let mut i = 0;
        let t = time(256, || {
            for _ in 0..256 {
                let (off, len) = slices[i % N];
                black_box(hash_fn(black_box(&data[off..off + len])));
                i += 1;
            }
        });
        report(&format!("randhash_{lo}"), hi, t);
        let mut i = 0;
        let t = time(256, || {
            for _ in 0..256 {
                let (off, len) = slices[i % N];
                black_box(update_fn(&ready, black_box(&data[off..off + len])));
                i += 1;
            }
        });
        report(&format!("randupd_{lo}"), hi, t);
    }
}

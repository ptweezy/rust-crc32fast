//! What a CRC costs when other work runs between the calls, and what it costs that work: `../cold.rs`
//! at the lengths around the AMD 512-bit cutover, after 1 and 45 microseconds of other work.
//!
//! A benchmark of the CRC alone calls it back to back, which hides two costs:
//!
//! - Vector units that power down when idle start slowly, so a CRC that follows other work can
//!   take longer than one that follows another CRC.
//! - A CPU that lowers its frequency for wide vectors keeps it lowered for a while afterwards,
//!   which slows down whatever runs next.
//!
//! This alternates a CRC of `len` bytes with `gap` steps of scalar work: a chain of dependent
//! multiplies, which takes a fixed number of cycles, so its time follows the core's frequency.
//! Blocks of iterations with the CRC alternate with blocks of the same work without it, so a
//! drifting machine cancels out, and the first part of each block isn't measured, so the
//! frequency has settled into the block's pattern. Times come from the TSC, which runs at a
//! constant rate, converted to nanoseconds.
//!
//! The scalar work runs in chunks of `CHUNK` steps, each timed on its own. For each `<gap>/<len>`
//! it prints Criterion-style lines for `compare.py`:
//!
//! - `crc_<gap>/<len>`: the time of one CRC (the mean of the middle 80% of calls).
//! - `rel_<gap>/<len>`: the time of a chunk of scalar work after a CRC (likewise), as a percentage
//!   of the same chunk's time without CRCs (printed as ns). 100 means unaffected.
//! - For the longest gap, `at<t>us/<len>`: the same, for the chunks that start between the
//!   previous bin edge and `t` microseconds after the CRC returned, to show how long an effect
//!   lasts.

use std::hint::black_box;
use std::time::{Duration, Instant};

#[cfg(target_arch = "x86")]
use std::arch::x86 as arch;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64 as arch;

const LENS: [usize; 9] = [64, 96, 128, 160, 192, 224, 256, 320, 512];
/// Steps of scalar work between CRCs; `1k` takes about a microsecond.
const GAPS: [(&str, u64); 2] = [("1k", 1_000), ("30k", 30_000)];
/// Steps per timed chunk of scalar work.
const CHUNK: u64 = 1_000;
/// Upper edges of the bins of `at<t>us`, in microseconds after the CRC.
const BINS: [u64; 8] = [5, 20, 100, 300, 600, 1000, 2000, 4000];

/// Measured time per pattern, split evenly between blocks with and without the CRC.
const BUDGET: Duration = Duration::from_millis(500);
/// Blocks are at least this long, and at least `MIN_BLOCK_ITERS` iterations.
const BLOCK: Duration = Duration::from_millis(30);
const MIN_BLOCK_ITERS: usize = 6;
/// This much of each block is not measured (at least one iteration).
const SETTLE: Duration = Duration::from_millis(6);

#[inline(always)]
fn ticks() -> u64 {
    // SAFETY: `lfence` and `rdtsc` are on every x86 CPU this crate's SIMD kernels run on. The
    // fences keep the timed code from moving across the reading.
    unsafe {
        arch::_mm_lfence();
        let t = arch::_rdtsc();
        arch::_mm_lfence();
        t
    }
}

/// TSC ticks per nanosecond.
fn tsc_rate() -> f64 {
    let (t0, i0) = (ticks(), Instant::now());
    while i0.elapsed() < Duration::from_millis(100) {}
    let (t1, i1) = (ticks(), Instant::now());
    (t1 - t0) as f64 / (i1 - i0).as_nanos() as f64
}

/// The CRC under test. It is never inlined, so the code around it is the same machine code in every
/// variant's build, whatever `crc32fast::hash` inlines: when the loop below inlined the call, the
/// builds against the PR kept the loop's closure out of line and master's didn't, which put
/// spills, a read-modify-write of `x` in memory and a branch between the two readings of the TSC
/// in the PR's builds only.
#[inline(never)]
fn crc(buf: &[u8]) -> u32 {
    crc32fast::hash(buf)
}

/// Scalar work whose duration is a fixed number of cycles: each step waits for the one before,
/// and the shift keeps the compiler from reassociating the chain.
#[inline(never)]
fn spin(mut x: u64, n: u64) -> u64 {
    for _ in 0..n {
        x = (x ^ (x >> 29)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    x
}

#[derive(Default)]
struct Samples {
    crc: Vec<u32>,
    /// Chunk times, with and without the CRC.
    chunks: [Vec<u32>; 2],
    /// Chunk times by bin of `BINS`, with and without the CRC.
    bins: [Vec<Vec<u32>>; 2],
}

/// The mean of the middle 80% of `v`. Some TSCs only advance in steps of several ticks (10 ns on
/// AMD's Zen), so a median of single calls would land on a step; the mean of many readings, whose
/// phase against the steps varies, does not.
fn central_mean(v: &mut [u32]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_unstable();
    let cut = v.len() / 10;
    let mid = &v[cut..v.len() - cut];
    mid.iter().map(|&x| f64::from(x)).sum::<f64>() / mid.len() as f64
}

fn report(what: &str, len: usize, value: f64) {
    println!("{what}/{len}");
    println!("                        time:   [{value:.2} ns {value:.2} ns {value:.2} ns]");
}

fn main() {
    let rate = tsc_rate();
    eprintln!("TSC: {:.3} GHz", rate);
    let data: Vec<u8> = (0..65536u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let mut x = 1u64;

    for &len in &LENS {
        for (gi, &(name, gap)) in GAPS.iter().enumerate() {
            let buf = &data[..len];
            let trace = gi == GAPS.len() - 1;
            let chunks = (gap / CHUNK).max(1);
            let steps = gap / chunks;

            // One iteration: a CRC (or not), then the scalar work in chunks.
            let mut iteration = |with_crc: bool, s: Option<&mut Samples>| {
                let b = black_box(buf);
                let t0 = ticks();
                let c = if with_crc { crc(b) } else { 0 };
                let t1 = ticks();
                x ^= u64::from(c);
                let mut prev = t1;
                let k = usize::from(!with_crc);
                match s {
                    Some(s) => {
                        if with_crc {
                            s.crc.push((t1 - t0) as u32);
                        }
                        for _ in 0..chunks {
                            x = spin(black_box(x), black_box(steps));
                            let now = ticks();
                            let d = (now - prev) as u32;
                            s.chunks[k].push(d);
                            if trace {
                                let us = ((prev - t1) as f64 / rate / 1000.0) as u64;
                                if let Some(b) = BINS.iter().position(|&e| us < e) {
                                    s.bins[k][b].push(d);
                                }
                            }
                            prev = now;
                        }
                    }
                    None => {
                        for _ in 0..chunks {
                            x = spin(black_box(x), black_box(steps));
                        }
                    }
                }
            };

            // Size the blocks from the time of a few iterations.
            let start = Instant::now();
            for _ in 0..3 {
                iteration(true, None);
            }
            let per_iter = (start.elapsed() / 3).max(Duration::from_nanos(1));
            let iters_in = |d: Duration| (d.as_nanos() / per_iter.as_nanos()) as usize + 1;
            let block_iters = iters_in(BLOCK).max(MIN_BLOCK_ITERS);
            let settle_iters = iters_in(SETTLE).min(block_iters / 2);

            let mut s = Samples::default();
            s.bins = [vec![Vec::new(); BINS.len()], vec![Vec::new(); BINS.len()]];
            let start = Instant::now();
            let mut blocks = 0;
            while blocks < 8 || start.elapsed() < BUDGET {
                let with_crc = blocks % 2 == 1;
                for i in 0..block_iters {
                    iteration(with_crc, if i < settle_iters { None } else { Some(&mut s) });
                }
                blocks += 1;
            }

            report(&format!("crc_{name}"), len, central_mean(&mut s.crc) / rate);
            let alone = central_mean(&mut s.chunks[1]);
            report(&format!("rel_{name}"), len, 100.0 * central_mean(&mut s.chunks[0]) / alone);
            if trace {
                for (b, &edge) in BINS.iter().enumerate() {
                    let (w, wo) = (central_mean(&mut s.bins[0][b]), central_mean(&mut s.bins[1][b]));
                    if w.is_finite() && wo.is_finite() {
                        report(&format!("at{edge}us"), len, 100.0 * w / wo);
                    }
                }
            }
        }
    }
    black_box(x);
}

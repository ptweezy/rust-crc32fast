//! Times the experimental kernels of `crc32fast::probe` against master's `hash` on one buffer.
//! Prints a row per cell, `<kernel> <size> <ns per call>`: the least of several batches.

use std::hint::black_box;
use std::time::Instant;

/// The kernels: 0 is master's three `crc32x` chains, 1 its `PMULL` kernel, 8 and 16 the fold
/// kernel's streams, and `10 * V + W` is `V` streams with three chains of `W` words a round.
const KERNELS: &[usize] = &[1, 8, 43, 2043, 54, 2054, 64, 2064, 65, 2065, 86, 2086, 96, 2096, 97, 2097, 128, 2128];

fn master(crc: u32, buf: &[u8]) -> u32 {
    let mut hasher = crc32fast_master::Hasher::new_with_initial(crc);
    hasher.update(buf);
    hasher.finalize()
}

fn call(kernel: usize, crc: u32, buf: &[u8]) -> u32 {
    if kernel == usize::MAX {
        master(crc, buf)
    } else {
        crc32fast::probe(kernel, crc, buf)
    }
}

/// Nanoseconds per call for `calls` calls, each from the CRC of the last, or with `INDEP` set
/// each from the same CRC, so that the CPU can overlap them.
#[inline(never)]
fn time(kernel: usize, buf: &[u8], calls: u64, independent: bool) -> (f64, u32) {
    let start = Instant::now();
    let mut crc = 0;
    if independent {
        for _ in 0..calls {
            crc ^= call(black_box(kernel), 0x1234_5678, black_box(buf));
        }
    } else {
        for _ in 0..calls {
            crc = call(black_box(kernel), crc, black_box(buf));
        }
    }
    (start.elapsed().as_nanos() as f64 / calls as f64, crc)
}

fn main() {
    let sizes: Vec<usize> = match std::env::var("SIZES") {
        Ok(s) => s.split(',').map(|n| n.parse().unwrap()).collect(),
        Err(_) => vec![512, 640, 768, 896, 1024, 1280, 1536, 2048, 3072, 4096, 6144, 8192, 16384, 65536, 1048576],
    };
    let kernels: Vec<usize> = match std::env::var("KERNELS") {
        Ok(s) => s.split(',').map(|n| n.parse().unwrap()).collect(),
        Err(_) => KERNELS.to_vec(),
    };
    let ms: f64 = std::env::var("MS").ok().and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let batches: usize = std::env::var("BATCHES").ok().and_then(|s| s.parse().ok()).unwrap_or(15);

    let independent = std::env::var("INDEP").is_ok();

    let mut seed = 0x9E3779B97F4A7C15u64;
    let mut buf = vec![0u8; 2 << 20];
    for b in buf.iter_mut() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        *b = seed as u8;
    }

    // Every kernel against master, at every length up to 3000 bytes and some longer ones.
    let lengths = (272..3000).chain([4095, 4096, 4097, 5000, 8191, 16384, 16385, 65536, 100000])
        .chain([262144, 500000, 1048576, 1048577, 2097152]);
    for n in lengths {
        let want = master(0x1234_5678, &buf[..n]);
        for &k in &kernels {
            // The 3-way `crc32x` kernel takes any length; the others need their first vectors.
            let got = crc32fast::probe(k, 0x1234_5678, &buf[..n]);
            assert_eq!(got, want, "kernel {k} at {n} bytes");
        }
    }
    println!("machine {} {}", std::env::consts::ARCH, std::env::consts::OS);

    let mut all: Vec<usize> = vec![usize::MAX];
    all.extend(&kernels);
    let mut best = vec![f64::INFINITY; all.len() * sizes.len()];
    for _ in 0..batches {
        for (s, &size) in sizes.iter().enumerate() {
            let buf = &buf[..size];
            for (i, &k) in all.iter().enumerate() {
                let calls = ((ms * 1e6 / (size as f64 / 20.0)) as u64).max(4);
                let (ns, _) = time(k, buf, calls, independent);
                let cell = &mut best[i * sizes.len() + s];
                *cell = cell.min(ns);
            }
        }
    }
    for (i, &k) in all.iter().enumerate() {
        for (s, &size) in sizes.iter().enumerate() {
            let name = if k == usize::MAX { "master".to_string() } else { format!("k{k}") };
            println!("{name} {size} {:.2}", best[i * sizes.len() + s]);
        }
    }
}

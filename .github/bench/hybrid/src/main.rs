//! Times this branch's `Hasher` against upstream master's and the pull request's on one buffer.
//! Prints a row per cell, `<subject> <size> <ns>`: the least of several batches. `master`, `pr`
//! and `api` are nanoseconds per one-shot call; `mstream`, `pstream` and `bstream` are
//! nanoseconds per `update` of one `Hasher` fed 64 KiB in pieces of that size.

use std::hint::black_box;
use std::time::Instant;

macro_rules! subject {
    ($once:ident, $stream:ident, $krate:ident) => {
        fn $once(crc: u32, buf: &[u8]) -> u32 {
            let mut hasher = $krate::Hasher::new_with_initial(crc);
            hasher.update(buf);
            hasher.finalize()
        }

        /// Nanoseconds per update for `passes` passes over `buf` in `size`-byte updates.
        #[inline(never)]
        fn $stream(buf: &[u8], size: usize, passes: u64) -> f64 {
            let start = Instant::now();
            let mut all = 0u32;
            for _ in 0..passes {
                let mut hasher = $krate::Hasher::new();
                let size = black_box(size);
                for piece in buf.chunks(size) {
                    hasher.update(piece);
                }
                all ^= hasher.finalize();
                black_box(&all);
            }
            let updates = passes * ((buf.len() + size - 1) / size) as u64;
            start.elapsed().as_nanos() as f64 / updates as f64
        }
    };
}
subject!(master, master_stream, crc32fast_master);
subject!(pr, pr_stream, crc32fast_pr);
subject!(api, branch_stream, crc32fast);

const NAMES: [&str; 6] = ["master", "pr", "api", "mstream", "pstream", "bstream"];

/// Nanoseconds per call for `calls` calls, each from the CRC of the last, or with `independent`
/// each from the same CRC, so that the CPU can overlap them.
#[inline(never)]
fn time(subject: usize, buf: &[u8], calls: u64, independent: bool) -> f64 {
    let call = |crc: u32, buf: &[u8]| match black_box(subject) {
        0 => master(crc, buf),
        1 => pr(crc, buf),
        _ => api(crc, buf),
    };
    let start = Instant::now();
    let mut crc = 0;
    if independent {
        for _ in 0..calls {
            crc ^= call(0x1234_5678, black_box(buf));
        }
    } else {
        for _ in 0..calls {
            crc = call(crc, black_box(buf));
        }
    }
    black_box(crc);
    start.elapsed().as_nanos() as f64 / calls as f64
}

fn main() {
    let sizes: Vec<usize> = match std::env::var("SIZES") {
        Ok(s) => s.split(',').map(|n| n.parse().unwrap()).collect(),
        Err(_) => vec![
            16, 64, 128, 256, 512, 640, 768, 896, 1024, 1280, 1536, 2048, 3072, 4096, 6144, 8192,
            16384, 65536, 1048576,
        ],
    };
    let ms: f64 = std::env::var("MS").ok().and_then(|s| s.parse().ok()).unwrap_or(3.0);
    let batches: usize = std::env::var("BATCHES").ok().and_then(|s| s.parse().ok()).unwrap_or(15);
    let independent = std::env::var("INDEP").is_ok();

    let mut seed = 0x9E3779B97F4A7C15u64;
    let mut buf = vec![0u8; (10 << 20) + 16];
    for b in buf.iter_mut() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        *b = seed as u8;
    }

    // This branch against master: every length up to 10000 bytes and some longer ones, in one
    // update and in two.
    let lengths = (0..10000)
        .chain([16384, 16385, 65536, 100000, 262144, 500000, 1048576, 1048577, 2097152])
        .chain([2228224, 2228240, 4456448, 4456464, 4456735, 8912912, 10000000, 10485760]);
    for n in lengths {
        let data = &buf[n % 9..][..n];
        let want = master(0x1234_5678, data);
        assert_eq!(api(0x1234_5678, data), want, "api at {n} bytes");
        for cut in [n / 3, n.min(16), n.min(1500)] {
            let mut pieces = crc32fast::Hasher::new_with_initial(0x1234_5678);
            let (a, b) = data.split_at(cut);
            pieces.update(a);
            pieces.update(b);
            assert_eq!(pieces.finalize(), want, "{cut} then {} bytes", n - cut);
        }
    }
    println!("machine {} {}", std::env::consts::ARCH, std::env::consts::OS);

    let mut best = vec![f64::INFINITY; NAMES.len() * sizes.len()];
    for _ in 0..batches {
        for (s, &size) in sizes.iter().enumerate() {
            for subject in 0..NAMES.len() {
                let ns = if subject >= 3 {
                    if size > 16384 {
                        continue;
                    }
                    let passes = ((ms * 1e6 / (65536.0 / 20.0)) as u64).max(2);
                    let stream = [master_stream, pr_stream, branch_stream][subject - 3];
                    stream(&buf[..65536], size, passes)
                } else {
                    let calls = ((ms * 1e6 / (size as f64 / 20.0 + 2.0)) as u64).max(4);
                    time(subject, &buf[..size], calls, independent)
                };
                let cell = &mut best[subject * sizes.len() + s];
                *cell = cell.min(ns);
            }
        }
    }
    for (subject, name) in NAMES.iter().enumerate() {
        for (s, &size) in sizes.iter().enumerate() {
            let ns = best[subject * sizes.len() + s];
            if ns.is_finite() {
                println!("{name} {size} {ns:.2}");
            }
        }
    }
}

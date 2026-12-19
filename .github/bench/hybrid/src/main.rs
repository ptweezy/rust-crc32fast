//! Times the experimental kernels of `crc32fast::probe`, and this branch's `Hasher`, against
//! master's on one buffer. Prints a row per cell, `<subject> <size> <ns>`: the least of several
//! batches. One-shot subjects are nanoseconds per call; `mstream` and `bstream` are nanoseconds
//! per `update` of one `Hasher` fed 64 KiB in pieces of that size.

use std::hint::black_box;
use std::time::Instant;

/// The kernels: 1 is master's `PMULL` kernel, 8 and 16 the fold kernel's streams, and
/// `10 * V + W` is `V` streams with three chains of `W` words a round.
const KERNELS: &[usize] = &[1, 8, 43, 86, 96];

#[derive(Clone, Copy, PartialEq)]
enum Subject {
    /// Master's `Hasher`, one update.
    Master,
    /// This branch's `Hasher`, one update.
    Api,
    /// Master's `Hasher`, fed 64 KiB in pieces.
    MasterStream,
    /// This branch's `Hasher`, fed 64 KiB in pieces.
    BranchStream,
    /// A kernel of `crc32fast::probe`.
    Kernel(usize),
}

impl Subject {
    fn name(self) -> String {
        match self {
            Subject::Master => "master".into(),
            Subject::Api => "api".into(),
            Subject::MasterStream => "mstream".into(),
            Subject::BranchStream => "bstream".into(),
            Subject::Kernel(k) => format!("k{k}"),
        }
    }
}

fn master(crc: u32, buf: &[u8]) -> u32 {
    let mut hasher = crc32fast_master::Hasher::new_with_initial(crc);
    hasher.update(buf);
    hasher.finalize()
}

fn api(crc: u32, buf: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new_with_initial(crc);
    hasher.update(buf);
    hasher.finalize()
}

macro_rules! stream {
    ($name:ident, $krate:ident) => {
        /// Nanoseconds per update for `passes` passes over `buf` in `size`-byte updates.
        #[inline(never)]
        fn $name(buf: &[u8], size: usize, passes: u64) -> (f64, u32) {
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
            (start.elapsed().as_nanos() as f64 / updates as f64, all)
        }
    };
}
stream!(master_stream, crc32fast_master);
stream!(branch_stream, crc32fast);

/// Nanoseconds per call for `calls` calls, each from the CRC of the last, or with `independent`
/// each from the same CRC, so that the CPU can overlap them.
#[inline(never)]
fn time(subject: Subject, buf: &[u8], calls: u64, independent: bool) -> (f64, u32) {
    let call = |crc: u32, buf: &[u8]| match black_box(subject) {
        Subject::Master => master(crc, buf),
        Subject::Api => api(crc, buf),
        Subject::Kernel(k) => crc32fast::probe(k, crc, buf),
        _ => unreachable!(),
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
    (start.elapsed().as_nanos() as f64 / calls as f64, crc)
}

fn main() {
    let sizes: Vec<usize> = match std::env::var("SIZES") {
        Ok(s) => s.split(',').map(|n| n.parse().unwrap()).collect(),
        Err(_) => vec![
            256, 512, 640, 768, 896, 1024, 1280, 1536, 2048, 3072, 4096, 6144, 8192, 16384, 65536,
            1048576,
        ],
    };
    let kernels: Vec<usize> = match std::env::var("KERNELS") {
        Ok(s) => s.split(',').filter(|n| !n.is_empty()).map(|n| n.parse().unwrap()).collect(),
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

    // Every subject against master, at every length up to 3000 bytes and some longer ones.
    let lengths = (0..3000).chain([4095, 4096, 4097, 5000, 8191, 16384, 16385, 65536, 100000])
        .chain([262144, 500000, 1048576, 1048577, 2097152]);
    for n in lengths {
        let want = master(0x1234_5678, &buf[..n]);
        assert_eq!(api(0x1234_5678, &buf[..n]), want, "api at {n} bytes");
        let mut pieces = crc32fast::Hasher::new_with_initial(0x1234_5678);
        let (a, b) = buf[..n].split_at(n / 3);
        pieces.update(a);
        pieces.update(b);
        assert_eq!(pieces.finalize(), want, "two updates at {n} bytes");
        if n >= 272 {
            for &k in &kernels {
                let got = crc32fast::probe(k, 0x1234_5678, &buf[..n]);
                assert_eq!(got, want, "kernel {k} at {n} bytes");
            }
        }
    }
    println!("machine {} {}", std::env::consts::ARCH, std::env::consts::OS);

    let mut all = vec![Subject::Master, Subject::Api, Subject::MasterStream, Subject::BranchStream];
    all.extend(kernels.iter().map(|&k| Subject::Kernel(k)));
    let mut best = vec![f64::INFINITY; all.len() * sizes.len()];
    for _ in 0..batches {
        for (s, &size) in sizes.iter().enumerate() {
            for (i, &subject) in all.iter().enumerate() {
                let (ns, _) = match subject {
                    Subject::MasterStream | Subject::BranchStream => {
                        if size > 16384 {
                            continue;
                        }
                        let passes = ((ms * 1e6 / (65536.0 / 20.0)) as u64).max(2);
                        if subject == Subject::MasterStream {
                            master_stream(&buf[..65536], size, passes)
                        } else {
                            branch_stream(&buf[..65536], size, passes)
                        }
                    }
                    Subject::Kernel(_) if size < 272 => continue,
                    _ => {
                        let calls = ((ms * 1e6 / (size as f64 / 20.0)) as u64).max(4);
                        time(subject, &buf[..size], calls, independent)
                    }
                };
                let cell = &mut best[i * sizes.len() + s];
                *cell = cell.min(ns);
            }
        }
    }
    for (i, &subject) in all.iter().enumerate() {
        for (s, &size) in sizes.iter().enumerate() {
            let ns = best[i * sizes.len() + s];
            if ns.is_finite() {
                println!("{} {size} {ns:.2}", subject.name());
            }
        }
    }
}

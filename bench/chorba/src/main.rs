#![allow(dead_code)]

mod master;
mod pr;
mod table;
mod variants;
mod wring;
#[cfg(target_arch = "x86_64")]
mod cx;
#[cfg(target_arch = "x86_64")]
mod cg;

use std::hint::black_box;
use std::time::Instant;

type Update = fn(u32, &[u8]) -> u32;

/// Name, function, shortest input it's meant for.
fn registry() -> Vec<(&'static str, Update, usize)> {
    let mut v: Vec<(&'static str, Update, usize)> = vec![
        ("s16", master::update_fast_16, 0),
        ("pr", pr::update_fast_16, 0),
        ("mirror4", variants::mirror4::update, 320),
        ("slide4_1k", variants::slide4_1k::update, 32),
        ("slide4_2k", variants::slide4_2k::update, 32),
        ("slide4_4k", variants::slide4_4k::update, 32),
        ("mirror4b", variants::mirror4b::update, 544),
        ("slide4b_2k", variants::slide4b_2k::update, 32),
        ("mirror3", variants::mirror3::update, 3008),
        ("mirror3b", variants::mirror3b::update, 4032),
        ("slide3_16k", variants::slide3_16k::update, 352),
    ];
    v.extend(variants::extra());
    v.push(("wring", wring::update, 8 * wring::LAP));
    v.push(("bounce", wring::bounce::update, 40));
    #[cfg(target_arch = "x86_64")]
    v.extend(cx::registry());
    #[cfg(target_arch = "x86_64")]
    v.extend(cg::registry());
    v
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn fill(&mut self, buf: &mut [u8]) {
        for b in buf.iter_mut() {
            *b = (self.next() >> 24) as u8;
        }
    }
}

fn check(only: &[String]) {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut data = vec![0u8; 140_000];
    rng.fill(&mut data);
    let mut bad = 0;
    for (name, f, min) in registry() {
        if !only.is_empty() && !only.iter().any(|o| o == name) {
            continue;
        }
        let mut lens: Vec<usize> = (min..=13_500).collect();
        lens.extend([16_384, 20_000, 32_768, 50_001, 65_536, 100_003, 131_072]);
        let mut n = 0u64;
        let mut vbad: Vec<usize> = Vec::new();
        for len in lens {
            let off = len % 9;
            let init = (rng.next() as u32) | (len as u32 & 1);
            let bytes = &data[off..off + len];
            let want = master::update_slow(init, bytes);
            let got = f(init, bytes);
            if got != want {
                bad += 1;
                vbad.push(len);
            }
            n += 1;
        }
        if vbad.is_empty() {
            println!("{name}: {n} lengths checked, all match");
        } else {
            println!("{name}: {n} lengths checked, {} MISMATCH, first {:?}, last {:?}", vbad.len(), &vbad[..vbad.len().min(6)], vbad.last());
        }
    }
    if bad > 0 {
        println!("{bad} mismatches");
        std::process::exit(1);
    }
    println!("all match");
}

/// Large inputs at every alignment: the vector-unit kernels only start well past 30 KB.
fn check_big(only: &[String]) {
    let mut rng = Rng(0x5EED_1234_ABCD_0001);
    let mut data = vec![0u8; (2 << 20) + 256];
    rng.fill(&mut data);
    let mut lens: Vec<usize> = Vec::new();
    for base in [8_000usize, 16_384, 20_000, 30_000, 34_000, 37_000, 38_000, 40_000, 46_000, 60_000] {
        lens.extend(base..base + 260);
    }
    lens.extend((40_000..120_000).step_by(37));
    for _ in 0..200 {
        lens.push(40_000 + (rng.next() as usize) % (2 << 20) - 40_000 + 0);
    }
    // Every length just past each generic variant's threshold: the fewest blocks, the shortest tails.
    #[cfg(target_arch = "x86_64")]
    for (_, min) in cg::mins() {
        lens.extend(min.saturating_sub(70)..min + 700);
    }
    lens.retain(|&l| l + 64 <= data.len());
    // (length, offset, initial value, expected CRC), computed once.
    let cases: Vec<(usize, usize, u32, u32)> = lens
        .iter()
        .enumerate()
        .map(|(i, &len)| {
            let off = (i * 7 + len) % 64;
            let init = rng.next() as u32;
            (len, off, init, master::update_fast_16(init, &data[off..off + len]))
        })
        .collect();
    let mut bad = 0;
    for (name, f, _) in registry() {
        if !only.iter().any(|o| o == name) {
            continue;
        }
        let mut n = 0;
        let mut vbad = Vec::new();
        for &(len, off, init, want) in &cases {
            if f(init, &data[off..off + len]) != want {
                vbad.push((len, off));
                bad += 1;
            }
            n += 1;
        }
        if vbad.is_empty() {
            println!("{name}: {n} lengths checked, all match");
        } else {
            println!("{name}: {n} lengths checked, {} MISMATCH, first {:?}, last {:?}", vbad.len(), &vbad[..vbad.len().min(6)], vbad.last());
        }
    }
    if bad > 0 {
        println!("{bad} mismatches");
        std::process::exit(1);
    }
    println!("all match");
}

fn bench(sizes: &[usize], only: &[String], rounds: usize, offset: usize) {
    let reg: Vec<_> = registry()
        .into_iter()
        .filter(|(name, _, _)| only.is_empty() || only.iter().any(|o| o == name))
        .collect();
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    let max = *sizes.iter().max().unwrap();
    let mut data = vec![0u8; max + 8192];
    rng.fill(&mut data);
    // An aligned start, then the requested offset.
    let base = (64 - data.as_ptr() as usize % 64) % 64 + offset;

    // Warm up: the clock ramps for the first tens of milliseconds.
    let t0 = Instant::now();
    let mut crc = 0;
    while t0.elapsed().as_millis() < 300 {
        crc = pr::update_fast_16(crc, &data[..4096]);
    }
    black_box(crc);

    println!("size\tvariant\tmin_ns\tmedian_ns\tGB/s(min)");
    for &n in sizes {
        let bytes = &data[base..base + n];
        let batch = (400_000 / n.max(1)).clamp(2, 100_000);
        let mut times = vec![Vec::with_capacity(rounds); reg.len()];
        for round in 0..rounds + 2 {
            for (k, &(_, f, min)) in reg.iter().enumerate() {
                if n < min {
                    continue;
                }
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
        for (k, &(name, _, min)) in reg.iter().enumerate() {
            if n < min {
                continue;
            }
            let t = &mut times[k];
            t.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let (lo, med) = (t[0], t[t.len() / 2]);
            println!("{n}\t{name}\t{lo:.1}\t{med:.1}\t{:.2}", n as f64 / lo);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list = |flag: &str| -> Vec<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(|s| s.split(',').map(String::from).collect())
            .unwrap_or_default()
    };
    let only = list("--variants");
    match args.first().map(String::as_str) {
        Some("check") => check(&only),
        Some("check-big") => check_big(&only),
        Some("bench") => {
            let mut sizes: Vec<usize> = list("--sizes").iter().map(|s| s.parse().unwrap()).collect();
            if sizes.is_empty() {
                sizes = vec![512, 768, 1024, 2048, 4096, 8192, 16384, 65536, 1 << 20];
            }
            let rounds = list("--rounds").first().map_or(31, |s| s.parse().unwrap());
            let offset = list("--offset").first().map_or(0, |s| s.parse().unwrap());
            bench(&sizes, &only, rounds, offset);
        }
        Some("cpu") => {
            #[cfg(target_arch = "x86_64")]
            {
                let mut f = String::new();
                for (name, on) in [
                    ("pclmulqdq", is_x86_feature_detected!("pclmulqdq")),
                    ("avx2", is_x86_feature_detected!("avx2")),
                    ("avx512f", is_x86_feature_detected!("avx512f")),
                    ("avx512vl", is_x86_feature_detected!("avx512vl")),
                    ("vpclmulqdq", is_x86_feature_detected!("vpclmulqdq")),
                ] {
                    if on {
                        f.push(' ');
                        f.push_str(name);
                    }
                }
                let kernel = if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("vpclmulqdq") {
                    "AVX-512"
                } else if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("vpclmulqdq") {
                    "AVX2"
                } else {
                    "128-bit or table"
                };
                println!("features:{f}; crc32fast kernel: {kernel}");
            }
        }
        // For `perf stat`: one variant, one size, a fixed number of calls, nothing else.
        Some("spin") => {
            let n: usize = list("--size").first().map_or(262144, |s| s.parse().unwrap());
            let calls: usize = list("--calls").first().map_or(10000, |s| s.parse().unwrap());
            let f = registry().into_iter().find(|(name, _, _)| only.first() == Some(&name.to_string())).unwrap().1;
            let mut data = vec![0u8; n + 64];
            Rng(0x1234_5678_9ABC_DEF1).fill(&mut data);
            let base = (64 - data.as_ptr() as usize % 64) % 64;
            let mut crc = 0;
            for _ in 0..calls {
                crc = f(crc, black_box(&data[base..base + n]));
            }
            println!("{crc:08x}");
        }
        _ => println!("usage: chorba check | bench [--sizes a,b] [--variants x,y] [--rounds n] [--offset n] | spin --variants x --size n --calls n"),
    }
}

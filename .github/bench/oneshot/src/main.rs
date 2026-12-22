//! One-shot CRCs of short inputs: fixed or random lengths, fixed or random offsets, independent
//! or chained. Prints ns per call for each crate, net of an empty call, and the ratio to master.
//!
//! Rows: `hash` calls `crc32fast::hash`; `indep` makes a `Hasher` from a state of 0 that the
//! compiler can't see; `chain` makes each from the CRC that the call before returned; `resume`
//! makes each from a random CRC that no call waits for; `feed` updates one `Hasher` with each of
//! a list of slices, in ns per update, and draws the list afresh for each time it's fed; `feed8` and
//! the like start a new `Hasher` after that many updates.
//! Subjects: master, the pull request (`pr`), this branch (`dev`), and `m128` and `dev128`, which
//! are master and this branch with the 128-bit kernels only. `mb` and `mc` are master again,
//! `pb` the pull request and `db` and `dc` this branch: the same code at other addresses, to
//! tell what a build's code costs from where the linker happened to put it. `mk`, `pk` and `dk`
//! are master, the pull request and this branch with a wrapper that makes no tail call. `od` is
//! the version of this branch before this one.
use std::time::Instant;

type F = fn(u32, &[u8]) -> u32;
type G = fn(&[&[u8]], usize) -> u32;

/// Bytes of padding ahead of the crates' code on Linux and macOS, from `PAD` at build time: builds with
/// other values put every crate's code at other offsets within a cache line, which the copies
/// can't, as the linker starts each function on 16 bytes.
const PAD: usize = {
    let s = match option_env!("PAD") {
        Some(s) => s.as_bytes(),
        None => b"0",
    };
    let (mut n, mut i) = (0, 0);
    while i < s.len() {
        n = n * 10 + (s[i] - b'0') as usize;
        i += 1;
    }
    n
};
// Retained, as nothing refers to it, and ahead of the crates' code, as the linker takes this
// crate's objects first.
#[cfg(target_os = "linux")]
std::arch::global_asm!(
    ".pushsection .text.oneshot_pad,\"axR\",@progbits",
    ".skip {}",
    ".popsection",
    const PAD
);
#[cfg(windows)]
std::arch::global_asm!(".text", ".p2align 4", ".skip {}", const PAD);
#[cfg(target_os = "macos")]
std::arch::global_asm!(
    ".pushsection __TEXT,__text,regular,pure_instructions",
    ".no_dead_strip _oneshot_pad",
    "_oneshot_pad:",
    ".skip {}",
    ".popsection",
    const PAD
);

macro_rules! subject {
    ($name:ident, $hash:ident, $feed:ident, $krate:ident) => {
        #[inline(never)]
        fn $feed(list: &[&[u8]], each: usize) -> u32 {
            let mut crc = 0;
            for part in list.chunks(each) {
                let mut h = $krate::Hasher::new();
                for c in part {
                    h.update(c);
                }
                crc ^= h.finalize();
            }
            crc
        }
        #[inline(never)]
        fn $name(init: u32, buf: &[u8]) -> u32 {
            let mut h = $krate::Hasher::new_with_initial(init);
            h.update(buf);
            h.finalize()
        }
        /// The crate's one-shot function, whose `Hasher` the compiler knows is new.
        #[inline(never)]
        fn $hash(_init: u32, buf: &[u8]) -> u32 {
            $krate::hash(buf)
        }
    };
}
/// As `subject!`, with the CRC passed through `black_box` after the call, so that the call isn't
/// a tail call, as it isn't wherever a caller uses the CRC.
macro_rules! kept {
    ($name:ident, $hash:ident, $feed:ident, $krate:ident) => {
        #[inline(never)]
        fn $feed(list: &[&[u8]], each: usize) -> u32 {
            let mut crc = 0;
            for part in list.chunks(each) {
                let mut h = $krate::Hasher::new();
                for c in part {
                    h.update(c);
                }
                crc ^= h.finalize();
            }
            crc
        }
        #[inline(never)]
        fn $name(init: u32, buf: &[u8]) -> u32 {
            let mut h = $krate::Hasher::new_with_initial(init);
            h.update(buf);
            std::hint::black_box(h.finalize())
        }
        #[inline(never)]
        fn $hash(_init: u32, buf: &[u8]) -> u32 {
            std::hint::black_box($krate::hash(buf))
        }
    };
}
kept!(mk, mk_hash, mk_feed, crc32fast_master);
kept!(pk, pk_hash, pk_feed, crc32fast_pr);
kept!(dk, dk_hash, dk_feed, crc32fast_dev);
subject!(master, master_hash, master_feed, crc32fast_master);
subject!(pr, pr_hash, pr_feed, crc32fast_pr);
subject!(dev, dev_hash, dev_feed, crc32fast_dev);
subject!(m128, m128_hash, m128_feed, crc32fast_m128);
subject!(dev128, dev128_hash, dev128_feed, crc32fast_dev128);
subject!(mb, mb_hash, mb_feed, crc32fast_mb);
subject!(mc, mc_hash, mc_feed, crc32fast_mc);
subject!(pb, pb_hash, pb_feed, crc32fast_pb);
subject!(db, db_hash, db_feed, crc32fast_db);
subject!(dc, dc_hash, dc_feed, crc32fast_dc);
subject!(od, od_hash, od_feed, crc32fast_od);

#[inline(never)]
fn none(init: u32, buf: &[u8]) -> u32 {
    init ^ buf.len() as u32 ^ buf[0] as u32
}

#[inline(never)]
fn none_feed(list: &[&[u8]], each: usize) -> u32 {
    let mut crc = 0;
    for part in list.chunks(each) {
        crc ^= part.iter().fold(0, |a, c| none(a, c));
    }
    crc
}

#[derive(Clone, Copy)]
struct Work {
    lo: usize,
    hi: usize, // exclusive; hi == lo + 1 is a fixed length
    align: usize,
    chained: bool,
    skew: bool,
    resume: bool,
    /// The length is there before the call, not computed from the random number.
    known: bool,
}

#[inline(always)]
fn next(x: &mut u64) -> u64 {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x
}

/// A random number for call `i`. No call waits for the one before, so that the time of a
/// cheap call isn't hidden under the generator's own latency.
#[inline(always)]
fn mix(i: u64) -> u64 {
    let mut z = i.wrapping_mul(0x9E3779B97F4A7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

#[inline(never)]
fn run(f: F, buf: &[u8], w: Work, iters: usize, x: &mut u64) -> u32 {
    let span = (w.hi - w.lo) as u64;
    let mut acc = 0u32;
    let mut crc = 0u32;
    let start = *x;
    *x += iters as u64;
    for i in 0..iters as u64 {
        let r = mix(start + i);
        let len = if w.known {
            w.lo
        } else if w.skew {
            // Log-uniform: as many lengths between 16 and 32 as between 32 and 64.
            let bits = 64 - (w.hi as u64 - 1).leading_zeros() as u64;
            let top = 1 + (((r >> 20) as u32 as u64 * bits) >> 32); // 1..=bits
            let m = (1u64 << top) - 1;
            (w.lo + ((r as u32 as u64 & m) as usize)).min(w.hi - 1)
        } else {
            w.lo + ((r as u32 as u64 * span) >> 32) as usize
        };
        let off = ((r >> 52) as usize & 4095) & !(w.align - 1);
        let init = if w.chained { crc } else if w.resume { (r >> 24) as u32 | 1 } else { 0 };
        let c = f(init, &buf[off..off + len]);
        crc = c;
        acc ^= c;
    }
    acc
}

fn time(f: F, buf: &[u8], w: Work, ms: u64, batches: usize) -> f64 {
    let mut x = 1u64;
    // Calibrate.
    let mut iters = 1024;
    loop {
        let t = Instant::now();
        std::hint::black_box(run(f, buf, w, iters, &mut x));
        let e = t.elapsed().as_nanos() as u64;
        if e > 2_000_000 {
            iters = (iters as u64 * ms * 1_000_000 / e).max(64) as usize;
            break;
        }
        iters *= 4;
    }
    let mut v: Vec<f64> = (0..batches)
        .map(|_| {
            let t = Instant::now();
            std::hint::black_box(run(f, buf, w, iters, &mut x));
            t.elapsed().as_nanos() as f64 / iters as f64
        })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 4] // lower quartile
}

/// ns per update of a `Hasher` that is fed a list of slices, whose lengths and offsets are new each
/// time, so that the CPU can't learn them.
fn time_feed(f: G, each: usize, buf: &[u8], w: Work, ms: u64, batches: usize) -> f64 {
    let mut x = 1u64;
    let mut list: Vec<&[u8]> = vec![&[]; 2048];
    let mut v: Vec<f64> = (0..batches)
        .map(|_| {
            let (mut ns, mut calls) = (0, 0);
            while ns < ms * 1_000_000 {
                for s in list.iter_mut() {
                    let r = mix(x);
                    x += 1;
                    let len = w.lo + ((r as u32 as u64 * (w.hi - w.lo) as u64) >> 32) as usize;
                    let off = ((r >> 52) as usize & 4095) & !(w.align - 1);
                    *s = &buf[off..off + len];
                }
                let t = Instant::now();
                std::hint::black_box(f(std::hint::black_box(&list), each));
                ns += t.elapsed().as_nanos() as u64;
                calls += list.len();
            }
            ns as f64 / calls as f64
        })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 4]
}

fn main() {
    let ms: u64 = std::env::var("MS").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    let batches: usize = std::env::var("BATCHES").ok().and_then(|s| s.parse().ok()).unwrap_or(15);
    let names: Vec<String> = std::env::var("SUBJECTS")
        .unwrap_or_else(|_| "master,mb,mc,pr,pb,dev,db,dc,m128,dev128".into())
        .split(',')
        .map(String::from)
        .collect();
    let all: [(&str, F, F, G); 14] = [
        ("master", master, master_hash, master_feed),
        ("mb", mb, mb_hash, mb_feed),
        ("mc", mc, mc_hash, mc_feed),
        ("pr", pr, pr_hash, pr_feed),
        ("pb", pb, pb_hash, pb_feed),
        ("dev", dev, dev_hash, dev_feed),
        ("db", db, db_hash, db_feed),
        ("dc", dc, dc_hash, dc_feed),
        ("m128", m128, m128_hash, m128_feed),
        ("dev128", dev128, dev128_hash, dev128_feed),
        ("mk", mk, mk_hash, mk_feed),
        ("pk", pk, pk_hash, pk_feed),
        ("dk", dk, dk_hash, dk_feed),
        ("od", od, od_hash, od_feed),
    ];
    let picked: Vec<(&str, F, F, G)> = all.iter().copied().filter(|(n, _, _, _)| names.iter().any(|m| m == n)).collect();
    let subjects: Vec<(&str, F)> = picked.iter().map(|&(n, f, _, _)| (n, f)).collect();
    let hashes: Vec<(&str, F)> = picked.iter().map(|&(n, _, h, _)| (n, h)).collect();
    let feeds: Vec<(&str, G)> = picked.iter().map(|&(n, _, _, g)| (n, g)).collect();

    // PERF=<subject|none>:<len>:<calls>: just that many calls, for `perf stat`.
    if let Ok(spec) = std::env::var("PERF") {
        let mut it = spec.split(':');
        let name = it.next().unwrap();
        let len: usize = it.next().unwrap().parse().unwrap();
        let calls: u64 = it.next().unwrap().parse().unwrap();
        let f: F = if name == "none" { none } else { all.iter().find(|(n, _, _, _)| *n == name).unwrap().2 };
        let buf = vec![0x5au8; 8192];
        let mut acc = 0u32;
        if it.next() == Some("chain") {
            // Each call continues the CRC that the one before returned.
            let g: F = all.iter().find(|(n, _, _, _)| *n == name).unwrap().1;
            acc = 0x1234_5678;
            for _ in 0..calls {
                acc = g(acc, std::hint::black_box(&buf[64..64 + len]));
            }
            println!("{acc:08x}");
            return;
        }
        if let Ok(each) = std::env::var("EACH") {
            // `feed` of that length, with a new `Hasher` after each `EACH` updates.
            let g: G = if name == "none" { none_feed } else { all.iter().find(|(n, _, _, _)| *n == name).unwrap().3 };
            let list: Vec<&[u8]> = (0..2048).map(|i| &buf[16 * (i % 256)..][..len]).collect();
            for _ in 0..calls / 2048 {
                acc ^= g(std::hint::black_box(&list), each.parse().unwrap());
            }
            println!("{acc:08x}");
            return;
        }
        for _ in 0..calls {
            acc ^= f(0, std::hint::black_box(&buf[64..64 + len]));
        }
        println!("{acc:08x}");
        return;
    }
    let mut buf = vec![0u8; (1 << 16) + 8192];
    let mut x = 88172645463325252u64;
    for b in buf.iter_mut() {
        *b = next(&mut x) as u8;
    }
    // Every crate agrees, at every length up to 5000, at two offsets, from two states.
    for len in 0..5000 {
        for off in [0, 3] {
            for init in [0, 0xDEADBEEF] {
                let want = master(init, &buf[off..off + len]);
                for (n, f) in &subjects {
                    assert_eq!(f(init, &buf[off..off + len]), want, "{n} len {len} off {off}");
                }
            }
        }
    }

    // And at every start up to 32 bytes in, for the lengths with paths of their own.
    for len in 0..300 {
        for off in 0..33 {
            for init in [0, 1, 0xDEADBEEF] {
                let want = master(init, &buf[off..off + len]);
                for (n, f) in &subjects {
                    assert_eq!(f(init, &buf[off..off + len]), want, "{n} len {len} off {off}");
                }
            }
        }
    }

    for len in 0..5000 {
        for off in [0, 3, 7] {
            let want = master(0, &buf[off..off + len]);
            for (n, f) in &hashes {
                assert_eq!(f(0, &buf[off..off + len]), want, "hash {n} len {len} off {off}");
            }
        }
    }

    // And each list of slices, at lengths of up to 300 and up to 3000.
    for max in [20u64, 70, 300, 3000] {
        for _ in 0..200 {
            let list: Vec<&[u8]> = (0..20)
                .map(|_| {
                    let r = next(&mut x);
                    let off = (r >> 40) as usize & 63;
                    &buf[off..off + (r as u32 as u64 % max) as usize]
                })
                .collect();
            for (n, f) in &feeds {
                for each in [1, 2, 3, 4, 5, 8, 16, list.len()] {
                    assert_eq!(f(&list, each), master_feed(&list, each), "feed {n}");
                }
            }
        }
    }

    let mut works: Vec<(String, Work, bool)> = Vec::new();
    let fixed = [1usize, 2, 3, 4, 5, 7, 8, 9, 12, 13, 15, 16, 17, 20, 24, 32, 33, 40, 48, 56, 64, 72, 80, 96, 100, 112, 128, 129, 144, 160, 192, 200, 224, 255, 256, 257, 288, 300, 320, 352, 384, 416, 448, 480, 511, 512, 576, 640, 700, 768, 1000, 1024, 1500, 1536, 2048, 3000, 4080, 4096];
    let ranges = [(1usize, 4usize), (1, 9), (1, 16), (4, 16), (1, 64), (17, 65), (16, 64), (65, 129), (16, 128), (1, 256), (64, 256), (1, 1024), (128, 256), (256, 512), (256, 1024), (1, 4096), (1024, 4096)];
    let mode = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let only = std::env::var("CALLS").unwrap_or_else(|_| "hash,indep,chain,resume".into());
    for c in ["hash", "indep", "chain", "resume", "feed", "feed1", "feed2", "feed3", "feed4", "feed8", "feed16"] {
        if !only.split(',').any(|o| o == c) {
            continue;
        }
        let chained = c == "chain";
        let hash = c == "hash";
        let resume = c == "resume";
        for align in [16usize, 1] {
            if (resume || c.starts_with("feed")) && align == 1 {
                continue;
            }
            if mode == "all" || mode == "fixed" {
                for &n in &fixed {
                    if let Ok(l) = std::env::var("LENS") {
                        if !l.split(',').any(|x| x.parse() == Ok(n)) {
                            continue;
                        }
                    }
                    works.push((format!("{c} fixed {n:>5} align {align:>2}"), Work { lo: n, hi: n + 1, align, chained, skew: false, resume, known: false }, hash));
                    if hash && align == 16 {
                        works.push((format!("known fixed {n:>5} align {align:>2}"), Work { lo: n, hi: n + 1, align, chained, skew: false, resume, known: true }, hash));
                    }
                }
            }
            if mode == "all" || mode == "rand" {
                for &(lo, hi) in &ranges {
                    // RANGES=64..256,256..512: only those.
                    if let Ok(r) = std::env::var("RANGES") {
                        if !r.split(',').any(|x| x == format!("{lo}..{hi}")) {
                            continue;
                        }
                    }
                    works.push((format!("{c} rand {lo:>4}..{hi:<5} align {align:>2}"), Work { lo, hi, align, chained, skew: false, resume, known: false }, hash));
                }
                for &hi in &[64usize, 256, 1024, 4096] {
                    if std::env::var("RANGES").is_ok() {
                        continue;
                    }
                    works.push((format!("{c} skew    1..{hi:<5} align {align:>2}"), Work { lo: 1, hi, align, chained, skew: true, resume, known: false }, hash));
                }
            }
            // LONG=1: lengths around and past 4 KiB too.
            if std::env::var("LONG").is_ok() {
                for &n in &[2048usize, 4080, 4095, 4096, 4112, 6144, 8192, 16384, 65536] {
                    works.push((format!("{c} fixed {n:>5} align {align:>2}"), Work { lo: n, hi: n + 1, align, chained, skew: false, resume, known: false }, hash));
                }
                for &(lo, hi) in &[(4096usize, 16384usize), (1024, 65536)] {
                    works.push((format!("{c} rand {lo:>4}..{hi:<5} align {align:>2}"), Work { lo, hi, align, chained, skew: false, resume, known: false }, hash));
                }
            }
        }
    }
    #[cfg(target_arch = "aarch64")]
    println!("detected: sha3 {}", std::arch::is_aarch64_feature_detected!("sha3"));
    print!("{:<36} {:>7}", "work", "none");
    for (n, _) in &subjects {
        print!(" {:>8}", n);
    }
    for (n, _) in subjects.iter().skip(1) {
        print!(" {:>7}", format!("{n}/m"));
    }
    println!();
    for (label, w, hash) in &works {
        let kind = label.split(' ').next().unwrap();
        let feed = kind.starts_with("feed");
        let each = kind[4..].parse().unwrap_or(2048);
        let base = if feed { time_feed(none_feed, each, &buf, *w, ms, batches) } else { time(none, &buf, *w, ms, batches) };
        let fns = if *hash { &hashes } else { &subjects };
        let t: Vec<f64> = if feed {
            feeds.iter().map(|(_, f)| time_feed(*f, each, &buf, *w, ms, batches)).collect()
        } else {
            fns.iter().map(|(_, f)| time(*f, &buf, *w, ms, batches)).collect()
        };
        print!("{label:<36} {base:>7.2}");
        for v in &t {
            print!(" {:>8.2}", v - base);
        }
        for v in t.iter().skip(1) {
            print!(" {:>7.2}", (t[0] - base) / (v - base));
        }
        println!();
    }
}

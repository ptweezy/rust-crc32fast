//! Head-to-head CRC-32 (IEEE) timing across crc32fast variants and other libraries.
//!
//! Modes (first argument):
//! - `oneshot`: independent calls on one buffer, `hash(buf)` for crc32fast.
//! - `chain`: each call's CRC is the next call's initial value.
//! - `stream <total>`: one hasher fed `total` bytes in pieces of each size, then finalized.
//! - `random <max>`: independent calls with lengths uniform in 1..=max, from a long ring.
//!
//! Every implementation goes through an out-of-line wrapper. Rounds interleave the
//! implementations; the best round per cell is reported.
use std::hint::black_box;
use std::time::Instant;

type F = fn(u32, &[u8]) -> u32;
type S = fn(&[u8], usize) -> u32;

macro_rules! variant {
    ($f:ident, $s:ident, $krate:ident) => {
        #[inline(never)]
        fn $f(init: u32, b: &[u8]) -> u32 {
            if init == 0 {
                $krate::hash(b)
            } else {
                let mut h = $krate::Hasher::new_with_initial(init);
                h.update(b);
                h.finalize()
            }
        }
        #[inline(never)]
        fn $s(b: &[u8], k: usize) -> u32 {
            let mut h = $krate::Hasher::new();
            for c in b.chunks(k) {
                h.update(black_box(c));
            }
            h.finalize()
        }
    };
}
variant!(dev, dev_s, crc32fast_dev);
variant!(master, master_s, crc32fast_master);
variant!(oneshot, oneshot_s, crc32fast_oneshot);
variant!(cancel, cancel_s, crc32fast_cancel);
#[cfg(feature = "extra")]
variant!(extra, extra_s, crc32fast_extra);

#[cfg(feature = "crcfast")]
#[inline(never)]
fn crcfast(init: u32, b: &[u8]) -> u32 {
    if init == 0 {
        crc_fast::checksum(crc_fast::CrcAlgorithm::Crc32IsoHdlc, b) as u32
    } else {
        let mut d = crc_fast::Digest::new_with_init_state(
            crc_fast::CrcAlgorithm::Crc32IsoHdlc,
            (!init) as u64,
        );
        d.update(b);
        d.finalize() as u32
    }
}
#[cfg(feature = "crcfast")]
#[inline(never)]
fn crcfast_s(b: &[u8], k: usize) -> u32 {
    let mut d = crc_fast::Digest::new(crc_fast::CrcAlgorithm::Crc32IsoHdlc);
    for c in b.chunks(k) {
        d.update(black_box(c));
    }
    d.finalize() as u32
}

#[cfg(feature = "zlibrs")]
#[inline(never)]
fn zlibrs(init: u32, b: &[u8]) -> u32 {
    zlib_rs::crc32::crc32(init, b)
}
#[cfg(feature = "zlibrs")]
#[inline(never)]
fn zlibrs_s(b: &[u8], k: usize) -> u32 {
    let mut c = 0;
    for p in b.chunks(k) {
        c = zlib_rs::crc32::crc32(c, black_box(p));
    }
    c
}

#[cfg(feature = "zlibng")]
#[inline(never)]
fn zlibng(init: u32, b: &[u8]) -> u32 {
    unsafe { libz_sys::crc32(init as _, b.as_ptr(), b.len() as _) as u32 }
}
#[cfg(feature = "zlibng")]
#[inline(never)]
fn zlibng_s(b: &[u8], k: usize) -> u32 {
    let mut c = 0;
    for p in b.chunks(k) {
        c = zlibng(c, black_box(p));
    }
    c
}

#[cfg(feature = "libdeflate")]
extern "C" {
    fn libdeflate_crc32(crc: u32, buf: *const core::ffi::c_void, len: usize) -> u32;
}
#[cfg(feature = "libdeflate")]
#[inline(never)]
fn libdeflate(init: u32, b: &[u8]) -> u32 {
    unsafe { libdeflate_crc32(init, b.as_ptr() as *const _, b.len()) }
}
#[cfg(feature = "libdeflate")]
#[inline(never)]
fn libdeflate_s(b: &[u8], k: usize) -> u32 {
    let mut c = 0;
    for p in b.chunks(k) {
        c = libdeflate(c, black_box(p));
    }
    c
}

fn impls() -> Vec<(&'static str, F, S)> {
    let mut v: Vec<(&'static str, F, S)> = vec![
        ("dev", dev, dev_s),
        ("master", master, master_s),
        ("oneshot", oneshot, oneshot_s),
        ("cancel", cancel, cancel_s),
    ];
    #[cfg(feature = "extra")]
    v.push(("extra", extra, extra_s));
    #[cfg(feature = "crcfast")]
    v.push(("crc-fast", crcfast, crcfast_s));
    #[cfg(feature = "zlibrs")]
    v.push(("zlib-rs", zlibrs, zlibrs_s));
    #[cfg(feature = "zlibng")]
    v.push(("zlib-ng", zlibng, zlibng_s));
    #[cfg(feature = "libdeflate")]
    v.push(("libdeflate", libdeflate, libdeflate_s));
    v
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    OneShot,
    Chain,
    Stream(usize),
    Random(usize),
}

/// One batch: ns per call (per byte-run for `Stream`, per call for `Random`).
#[inline(never)]
fn batch(f: F, s: S, buf: &[u8], size: usize, iters: u64, mode: Mode, lens: &[u32], pos: &mut usize) -> f64 {
    let mut acc = 0u32;
    let t = Instant::now();
    match mode {
        Mode::OneShot => {
            for _ in 0..iters {
                acc ^= f(0, black_box(&buf[..size]));
            }
        }
        Mode::Chain => {
            for _ in 0..iters {
                acc = f(acc, black_box(&buf[..size]));
            }
        }
        Mode::Stream(total) => {
            for _ in 0..iters {
                acc ^= s(black_box(&buf[..total]), size);
            }
        }
        Mode::Random(_) => {
            let mut p = *pos;
            for _ in 0..iters {
                let n = lens[p] as usize;
                p += 1;
                if p == lens.len() {
                    p = 0;
                }
                acc ^= f(0, black_box(&buf[(n * 7) & 63..][..n]));
            }
            *pos = p;
        }
    }
    let ns = t.elapsed().as_nanos() as f64;
    black_box(acc);
    ns / iters as f64
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args.first().map(|s| s.as_str()) {
        Some("chain") => Mode::Chain,
        Some("stream") => Mode::Stream(args[1].parse().unwrap()),
        Some("random") => Mode::Random(args[1].parse().unwrap()),
        _ => Mode::OneShot,
    };
    let skip = match mode {
        Mode::Stream(_) | Mode::Random(_) => 2,
        _ => 1,
    };
    args.drain(..skip.min(args.len()));
    let mut sizes: Vec<usize> = match mode {
        Mode::Stream(_) => vec![1, 4, 8, 16, 32, 64, 100, 256, 1024, 4096],
        Mode::Random(_) => vec![0],
        _ => vec![
            1, 4, 8, 16, 32, 48, 64, 100, 128, 256, 512, 1024, 2048, 4096, 16384, 65536, 262144,
            1 << 20, 4 << 20, 16 << 20,
        ],
    };
    let mut only: Option<Vec<String>> = None;
    let mut offset = 0usize;
    let mut rounds = 9usize;
    let mut batch_ms = 2.0f64;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--sizes" => sizes = it.next().unwrap().split(',').map(|s| s.parse().unwrap()).collect(),
            "--only" => only = Some(it.next().unwrap().split(',').map(String::from).collect()),
            "--offset" => offset = it.next().unwrap().parse().unwrap(),
            "--rounds" => rounds = it.next().unwrap().parse().unwrap(),
            "--batch-ms" => batch_ms = it.next().unwrap().parse().unwrap(),
            _ => panic!("unknown argument {a}"),
        }
    }
    let impls: Vec<_> = impls()
        .into_iter()
        .filter(|(n, _, _)| only.as_ref().map_or(true, |o| o.iter().any(|x| x == n)))
        .collect();

    #[cfg(feature = "crcfast")]
    eprintln!(
        "crc-fast target: {}",
        crc_fast::get_calculator_target(crc_fast::CrcAlgorithm::Crc32IsoHdlc)
    );

    let max = match mode {
        Mode::Stream(t) => t,
        Mode::Random(m) => m + 64,
        _ => *sizes.iter().max().unwrap(),
    };
    let mut store = vec![0u8; max + 128 + 4096];
    let base = store.as_ptr() as usize;
    let start = ((base + 63) & !63) - base + offset;
    let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
    for b in store.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = (s >> 24) as u8;
    }
    let buf = &store[start..start + max];
    // 262147 lengths, so the ring doesn't repeat within a branch predictor's memory.
    let lens: Vec<u32> = match mode {
        Mode::Random(m) => (0..262147u64)
            .map(|i| {
                let mut x = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
                x ^= x >> 31;
                x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                x ^= x >> 29;
                (1 + x % m as u64) as u32
            })
            .collect(),
        _ => vec![],
    };

    print!("{:>9}", "bytes");
    for (n, _, _) in &impls {
        print!(" {:>17}", n);
    }
    println!();

    for &size in &sizes {
        // Agreement check.
        match mode {
            Mode::Stream(total) => {
                let want = impls[0].2(&buf[..total], size);
                for (n, _, s) in &impls {
                    assert_eq!(s(&buf[..total], size), want, "{n} disagrees at {size}");
                }
            }
            Mode::Random(_) => {
                for &n in lens.iter().take(2000) {
                    let b = &buf[..n as usize];
                    let want = impls[0].1(0, b);
                    for (name, f, _) in &impls {
                        assert_eq!(f(0, b), want, "{name} disagrees at {n}");
                        assert_eq!(f(0x1234_5678, b), impls[0].1(0x1234_5678, b), "{name} init {n}");
                    }
                }
            }
            _ => {
                let b = &buf[..size];
                let want = impls[0].1(0, b);
                let want2 = impls[0].1(0x1234_5678, b);
                for (n, f, _) in &impls {
                    assert_eq!(f(0, b), want, "{n} disagrees at {size}");
                    assert_eq!(f(0x1234_5678, b), want2, "{n} disagrees at {size} (init)");
                }
            }
        }
        let mut pos = 0usize;
        let iters: Vec<u64> = impls
            .iter()
            .map(|(_, f, s)| {
                let mut it = 1u64;
                loop {
                    let ns = batch(*f, *s, buf, size, it, mode, &lens, &mut pos) * it as f64;
                    if ns > 2.0e5 || it > 1 << 28 {
                        break ((it as f64 * batch_ms * 1.0e6 / ns.max(1.0)).ceil() as u64).max(3);
                    }
                    it *= 4;
                }
            })
            .collect();
        let mut best = vec![f64::INFINITY; impls.len()];
        for _ in 0..rounds {
            for (i, (_, f, s)) in impls.iter().enumerate() {
                let ns = batch(*f, *s, buf, size, iters[i], mode, &lens, &mut pos);
                if ns < best[i] {
                    best[i] = ns;
                }
            }
        }
        let bytes = match mode {
            Mode::Stream(total) => total,
            Mode::Random(m) => (m + 1) / 2,
            _ => size,
        };
        print!("{:>9}", if let Mode::Random(m) = mode { m } else { size });
        for b in &best {
            print!(" {:>8.2} {:>6.1}G", b, bytes as f64 / b);
        }
        println!();
    }
}

// Times CRC-32 (IEEE) through each crate's one-shot API on the same 64-byte-aligned buffer, for the
// README's table: crc (bytewise and slicing-by-16 tables), crc-fast, and crc32fast (its portable
// baseline and the default, runtime-detected kernel).
//
// Usage: readme-bench            check every side against a bitwise CRC, then time
//        readme-bench q <k>      time only, starting the sides' order at k (to rotate it)
use std::hint::black_box;
use std::time::Instant;

type F = fn(&[u8]) -> u32;

const CRC_BYTEWISE: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_ISO_HDLC);
const CRC_SLICE16: crc::Crc<u32, crc::Table<16>> =
    crc::Crc::<u32, crc::Table<16>>::new(&crc::CRC_32_ISO_HDLC);

#[inline(never)]
fn f_crc(buf: &[u8]) -> u32 {
    CRC_BYTEWISE.checksum(buf)
}

#[inline(never)]
fn f_crc16(buf: &[u8]) -> u32 {
    CRC_SLICE16.checksum(buf)
}

#[inline(never)]
fn f_crcfast(buf: &[u8]) -> u32 {
    crc_fast::checksum(crc_fast::CrcAlgorithm::Crc32IsoHdlc, buf) as u32
}

#[inline(never)]
fn f_baseline(buf: &[u8]) -> u32 {
    let mut h = crc32fast::Hasher::internal_new_baseline(0, 0);
    h.update(buf);
    h.finalize()
}

#[inline(never)]
fn f_crc32fast(buf: &[u8]) -> u32 {
    crc32fast::hash(buf)
}

const SIDES: [(&str, F); 5] = [
    ("crc", f_crc),
    ("crc16", f_crc16),
    ("crc-fast", f_crcfast),
    ("baseline", f_baseline),
    ("crc32fast", f_crc32fast),
];

const SIZES: [usize; 3] = [64, 1024, 1 << 20];

fn rng_fill(buf: &mut [u8], seed: u64) {
    let mut s = seed | 1;
    for b in buf.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = (s >> 24) as u8;
    }
}

/// Bit-at-a-time CRC-32, as the reference.
fn bitwise(buf: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in buf {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// A 64-byte-aligned slice of `len` random bytes.
fn aligned(store: &mut Vec<u8>, len: usize, seed: u64) -> &[u8] {
    *store = vec![0u8; len + 64];
    let start = (64 - store.as_ptr() as usize % 64) % 64;
    rng_fill(&mut store[start..start + len], seed);
    &store[start..start + len]
}

/// Median ns per call over 31 batches of at least 2 ms each.
fn time(f: F, data: &[u8]) -> f64 {
    let mut iters = 1u64;
    loop {
        let t = Instant::now();
        for _ in 0..iters {
            black_box(f(black_box(data)));
        }
        if t.elapsed().as_micros() > 2000 {
            break;
        }
        iters *= 2;
    }
    let mut v: Vec<f64> = (0..31)
        .map(|_| {
            let t = Instant::now();
            for _ in 0..iters {
                black_box(f(black_box(data)));
            }
            t.elapsed().as_nanos() as f64 / iters as f64
        })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let quiet = args.get(1).map(String::as_str) == Some("q");
    let rot: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0) % SIDES.len();

    if !quiet {
        let mut store = Vec::new();
        let mut n = 0;
        for len in (0..2100).chain([65535, 65536, 65537, 1 << 20]) {
            for (i, off) in [0usize, 1, 7, 13].into_iter().enumerate() {
                let data = aligned(&mut store, len + off, len as u64 * 4 + i as u64);
                let s = &data[off..];
                let want = bitwise(s);
                for (name, f) in SIDES {
                    assert_eq!(f(s), want, "{name} len={len} off={off}");
                }
                n += 1;
            }
        }
        println!("all sides: {n} cases match a bitwise CRC");
        print!("{:>9}", "bytes");
        for (name, _) in SIDES {
            print!(" {name:>10}");
        }
        println!();
    }

    let warm = Instant::now();
    while warm.elapsed().as_millis() < 300 {
        black_box(f_crc32fast(black_box(&[0u8; 4096][..])));
    }

    let mut store = Vec::new();
    for size in SIZES {
        let data = aligned(&mut store, size, 0xc0ffee ^ size as u64);
        let mut ns = [0f64; SIDES.len()];
        for j in 0..SIDES.len() {
            let i = (j + rot) % SIDES.len();
            ns[i] = time(SIDES[i].1, data);
        }
        print!("{size:>9}");
        for t in ns {
            print!(" {t:>10.2}");
        }
        println!();
    }
}

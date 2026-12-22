//! Times master (`mst`), the pull request (`new`), and master again (`ctl`, whose distance from `mst`
//! is noise) at the opt-level of the build. Usage: levels <order> <length>...
//!
//! - `new`: a new CRC with `hash`.
//! - `update`: updates of one hasher that the compiler can keep in registers.
//! - `memory`: updates of a hasher behind a pointer.
//! - `one`: a new hasher with a single update.
use std::{env, hint::black_box, time::Instant};

type Loop = fn(u32, &[u8]);

/// The timing loops, each a function of its own so that the linker can move it.
macro_rules! loops {
    ($name:ident, $crc:ident) => {
        mod $name {
            use std::hint::black_box;

            pub const ROWS: [(&str, super::Loop); 4] = [
                ("new", new),
                ("update", update),
                ("memory", memory),
                ("one", one),
            ];

            #[inline(never)]
            pub fn new(n: u32, d: &[u8]) {
                let mut out = 0;
                for _ in 0..n {
                    out = $crc::hash(black_box(d));
                    black_box(&mut out);
                }
                black_box(out);
            }

            #[inline(never)]
            pub fn update(n: u32, d: &[u8]) {
                let mut h = $crc::Hasher::new();
                for _ in 0..n {
                    h.update(black_box(d));
                }
                black_box(h.finalize());
            }

            #[inline(never)]
            pub fn memory(n: u32, d: &[u8]) {
                let mut h = $crc::Hasher::new();
                for _ in 0..n {
                    let (h, d) = black_box((&mut h, d));
                    h.update(d);
                }
                black_box(h.finalize());
            }

            #[inline(never)]
            pub fn one(n: u32, d: &[u8]) {
                let mut out = 0;
                for _ in 0..n {
                    let mut h = $crc::Hasher::new();
                    h.update(black_box(d));
                    out = h.finalize();
                    black_box(&mut out);
                }
                black_box(out);
            }
        }
    };
}
loops!(mst, crc_mst);
loops!(new, crc_new);
loops!(ctl, crc_ctl);
loops!(alt, crc_alt);

/// Returns the ns per call in the best of 6 batches of at least 40 us.
fn best(f: Loop, d: &[u8]) -> f64 {
    let batch = |n| {
        let t = Instant::now();
        f(n, d);
        t.elapsed().as_nanos() as f64
    };
    // The best of several, so that an interrupt neither ends the calibration early nor counts.
    let best_of = |k, n| (0..k).map(|_| batch(n)).fold(f64::MAX, f64::min);
    let mut n = 4;
    while best_of(3, n) < 40_000.0 && n < 1 << 22 {
        n *= 2;
    }
    best_of(6, n) / f64::from(n)
}

fn main() {
    let args: Vec<usize> = env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (&order, lengths) = args.split_first().unwrap();
    let data: Vec<u8> = (0..70_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let data = &data[data.as_ptr().align_offset(64)..];
    let mut crates = [
        ("mst", mst::ROWS),
        ("new", new::ROWS),
        ("ctl", ctl::ROWS),
        ("alt", alt::ROWS),
    ];
    // The crate that runs first can have an advantage, so each run starts with another one.
    crates.rotate_left(order % 4);
    for &len in lengths {
        let d = black_box(&data[16..16 + len]);
        for (name, rows) in &crates {
            for (row, f) in rows {
                println!("{row} {len} {name} {:.3}", best(*f, d));
            }
        }
    }
}

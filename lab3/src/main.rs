//! Times a hasher in memory that gets two short updates, for the crates named in $ORDER in turn.
use std::{hint::black_box, time::Instant};
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_nanos() > 40_000 || n > 1 << 22 { break } n *= 2; }
    (0..6).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
const LENS: [usize; 8] = [5, 9, 15, 17, 24, 31, 48, 64];
fn main() {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    let order = std::env::var("ORDER").unwrap();
    for len in LENS {
        let d = black_box(&d[16..16 + len]);
        for (i, name) in order.split(',').enumerate() {
            macro_rules! subject { ($k:ident) => { if name == &stringify!($k)[4..] {
                println!("mem2 {len} {i}-{name} {:.2}", best(|n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); for _ in 0..2 { let (h, d) = black_box((&mut h, d)); h.update(d); } out = h.finalize(); black_box(&mut out); } black_box(out); }));
            } } }
            subject!(crc_mst); subject!(crc_old); subject!(crc_dev); subject!(crc_cold); subject!(crc_kind);
        }
    }
}

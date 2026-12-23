//! Times each crate at fixed lengths: a new CRC, a resumed one, one that goes on from the last, and
//! updates of one hasher. Then the first, the second and the last at lengths that vary.
use std::{hint::black_box, time::Instant};
/// ns per call: the best of six batches of `us` and more
fn best(us: u128, mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_micros() > us || n > 1 << 22 { break } n *= 2; }
    (0..6).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
const LENS: [usize; 30] = [1, 2, 3, 4, 8, 12, 16, 17, 24, 32, 48, 64, 80, 128, 144, 200, 256, 257, 272, 300, 350, 400, 500, 512, 700, 1000, 1024, 1500, 2048, 4096];
macro_rules! all { ($m:ident) => { $m!(crc_mst); $m!(crc_old); $m!(crc_dc); $m!(crc_dev); } }
fn main() {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    for len in LENS {
        let d = black_box(&d[16..16 + len]);
        macro_rules! subject { ($k:ident) => {{
            println!("new {len} {} {:.2}", stringify!($k), best(30, |n| { let mut out = 0; for _ in 0..n { out = $k::hash(black_box(d)); black_box(&mut out); } black_box(out); }));
            println!("resumed {len} {} {:.2}", stringify!($k), best(30, |n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new_with_initial(black_box(1)); h.update(black_box(d)); out = h.finalize(); black_box(&mut out); } black_box(out); }));
            println!("chained {len} {} {:.2}", stringify!($k), best(30, |n| { let mut c = 1; for _ in 0..n { let mut h = $k::Hasher::new_with_initial(c); h.update(black_box(d)); c = h.finalize(); } black_box(c); }));
            println!("update {len} {} {:.2}", stringify!($k), best(30, |n| { let mut h = $k::Hasher::new(); for _ in 0..n { h.update(black_box(d)); } black_box(h.finalize()); }));
        }} }
        all!(subject);
    }
    // 65,536 lengths, and each batch goes on where the last one ended, so that the CPU can't learn
    // them. The row's length is the range's end.
    let mut x = 1u64;
    for (lo, hi) in [(1, 64), (16, 128), (64, 255), (257, 512), (256, 1023), (1024, 4095)] {
        let lens: Vec<u16> = (0..65_536).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (lo + (x >> 20) as usize % (hi - lo + 1)) as u16 }).collect();
        let lens = black_box(&lens[..]);
        macro_rules! subject { ($k:ident) => {{
            println!("newvary {hi} {} {:.2}", stringify!($k), { let mut at = 0usize; best(150, |n| { let mut out = 0; for _ in 0..n { at = (at + 1) % 65_536; out ^= $k::hash(&d[..lens[at] as usize]); } black_box(out); }) });
            println!("resvary {hi} {} {:.2}", stringify!($k), { let mut at = 0usize; best(150, |n| { let mut out = 0; for i in 0..n { at = (at + 1) % 65_536; let mut h = $k::Hasher::new_with_initial(i | 1); h.update(&d[..lens[at] as usize]); out ^= h.finalize(); } black_box(out); }) });
            println!("upvary {hi} {} {:.2}", stringify!($k), { let mut at = 0usize; best(150, |n| { let mut h = $k::Hasher::new(); for _ in 0..n { at = (at + 1) % 65_536; h.update(&d[..lens[at] as usize]); } black_box(h.finalize()); }) });
        }} }
        all!(subject);
    }
}

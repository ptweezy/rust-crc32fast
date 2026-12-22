//! Times each crate at fixed lengths of 128 bytes and more: a new CRC, a resumed one, one that goes on
//! from the last, and updates of one hasher. Then the first and the last at lengths that vary, any
//! or multiples of 16.
use std::{hint::black_box, time::Instant};
/// ns per call: the best of 12 batches of about 60 us
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_nanos() > 40_000 || n > 1 << 22 { break } n *= 2; }
    (0..6).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
const LENS: [usize; 15] = [128, 129, 160, 192, 240, 256, 257, 320, 384, 448, 512, 768, 1000, 1024, 4096];
fn main() {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    for len in LENS {
        let d = black_box(&d[16..16 + len]);
        macro_rules! subject { ($k:ident) => {{
            println!("new {len} {} {:.2}", stringify!($k), best(|n| { let mut out = 0; for _ in 0..n { out = $k::hash(black_box(d)); black_box(&mut out); } black_box(out); }));
            println!("resumed {len} {} {:.2}", stringify!($k), best(|n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new_with_initial(black_box(1)); h.update(black_box(d)); out = h.finalize(); black_box(&mut out); } black_box(out); }));
            println!("chained {len} {} {:.2}", stringify!($k), best(|n| { let mut c = 1; for _ in 0..n { let mut h = $k::Hasher::new_with_initial(c); h.update(black_box(d)); c = h.finalize(); } black_box(c); }));
            println!("update {len} {} {:.2}", stringify!($k), best(|n| { let mut h = $k::Hasher::new(); for _ in 0..n { h.update(black_box(d)); } black_box(h.finalize()); }));
        }} }
        subject!(crc_mst); subject!(crc_p87); subject!(crc_old); subject!(crc_dev); subject!(crc_dc); subject!(crc_db);
    }
    // 65,536 lengths, and each batch goes on where the last one ended, so that the CPU can't learn them.
    // The row's length is the range's end, plus 1 for multiples of 16.
    let mut x = 1u64;
    for (lo, hi, step) in [(129, 256, 1), (129, 256, 16), (129, 512, 1), (129, 512, 16)] {
        let lens: Vec<u16> = (0..65_536).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; let n = lo + (x >> 20) as usize % (hi - lo + 1); (n.div_ceil(step) * step) as u16 }).collect();
        let (row, lens) = (hi + (step > 1) as usize, black_box(&lens[..]));
        macro_rules! subject { ($k:ident) => {{
            println!("newvary {row} {} {:.2}", stringify!($k), { let mut at = 0usize; best(|n| { let mut out = 0; for _ in 0..n { at = (at + 1) % 65_536; out ^= $k::hash(&d[..lens[at] as usize]); } black_box(out); }) });
            println!("upvary {row} {} {:.2}", stringify!($k), { let mut at = 0usize; best(|n| { let mut h = $k::Hasher::new(); for _ in 0..n { at = (at + 1) % 65_536; h.update(&d[..lens[at] as usize]); } black_box(h.finalize()); }) });
        }} }
        subject!(crc_mst); subject!(crc_p87); subject!(crc_old); subject!(crc_dev); subject!(crc_dc); subject!(crc_db);
    }
}

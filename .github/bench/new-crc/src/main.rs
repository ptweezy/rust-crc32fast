//! Times each crate's new CRCs: `hash()`, a new hasher with one update, and a CRC that goes on from the last.
use std::{hint::black_box, time::Instant};
// moves the code after it by PAD bytes
const PAD: usize = match option_env!("PAD") { Some(p) => { let b = p.as_bytes(); let (mut n, mut i) = (0, 0); while i < b.len() { n = 10 * n + (b[i] - b'0') as usize; i += 1; } n } None => 0 };
#[cfg(target_vendor = "apple")]
core::arch::global_asm!(".text", ".p2align 6", ".space {n}", n = const PAD);
#[cfg(not(target_vendor = "apple"))]
core::arch::global_asm!(".text", ".p2align 6", ".space {n}", n = const PAD);
/// ns per call: the best of 12 batches of about 60 us
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_nanos() > 40_000 || n > 1 << 22 { break } n *= 2; }
    (0..6).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
const LENS: &[usize] = &[16, 17, 24, 32, 33, 48, 49, 64, 65, 96, 128];
fn main() {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    for &len in LENS {
        let d = black_box(&d[16..16 + len]);
        macro_rules! subject { ($k:ident) => {{
            println!("new {len} {} {:.2}", stringify!($k), best(|n| for _ in 0..n { black_box($k::hash(black_box(d))); }));
            println!("one {len} {} {:.2}", stringify!($k), best(|n| for _ in 0..n { let mut h = $k::Hasher::new(); h.update(black_box(d)); black_box(h.finalize()); }));
            println!("chained {len} {} {:.2}", stringify!($k), best(|n| { let mut c = 0; for _ in 0..n { let mut h = $k::Hasher::new_with_initial(c); h.update(black_box(d)); c = h.finalize(); } black_box(c); }));
        }} }
        subject!(crc_mst); subject!(crc_p87); subject!(crc_fix);
    }
}

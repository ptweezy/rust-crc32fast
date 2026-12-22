//! Does the place of a loop's black_box slots decide how long a call takes? `one` and `new`: the compiler
//! chooses the slots; `sep` and `nsep`: the result has its own; `dep`: each call waits for the last one's result.
use std::{hint::black_box, time::Instant};
const PAD: usize = match option_env!("PAD") { Some(p) => { let b = p.as_bytes(); let (mut n, mut i) = (0, 0); while i < b.len() { n = 10 * n + (b[i] - b'0') as usize; i += 1; } n } None => 0 };
core::arch::global_asm!(".text", ".p2align 6", ".space {n}", n = const PAD);
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_nanos() > 40_000 || n > 1 << 22 { break } n *= 2; }
    (0..12).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
fn main() {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    let zero = black_box(0usize);
    for len in [8, 16, 32, 48, 64, 80, 100, 128, 144, 200, 272, 384, 512, 1024] {
        let d = black_box(&d[16..16 + len]);
        macro_rules! subject { ($k:ident) => {{
            let n = stringify!($k);
            println!("new {len} {n} {:.2}", best(|n| for _ in 0..n { black_box($k::hash(black_box(d))); }));
            println!("nsep {len} {n} {:.2}", best(|n| { let mut out = 0; for _ in 0..n { out = $k::hash(black_box(d)); black_box(&mut out); } black_box(out); }));
            println!("one {len} {n} {:.2}", best(|n| for _ in 0..n { let mut h = $k::Hasher::new(); h.update(black_box(d)); black_box(h.finalize()); }));
            println!("sep {len} {n} {:.2}", best(|n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); h.update(black_box(d)); out = h.finalize(); black_box(&mut out); } black_box(out); }));
            println!("dep {len} {n} {:.2}", best(|n| { let mut o = 0usize; for _ in 0..n { let x = unsafe { std::slice::from_raw_parts(d.as_ptr().add(o), len) }; let mut h = $k::Hasher::new(); h.update(x); o = h.finalize() as usize & zero; } black_box(o); }));
        }} }
        subject!(crc_mst); subject!(crc_acc); subject!(crc_old); subject!(crc_dev);
    }
}

use std::{hint::black_box, time::Instant};
// moves the code after it by PAD bytes
const PAD: usize = match option_env!("PAD") { Some(p) => { let b = p.as_bytes(); let (mut n, mut i) = (0, 0); while i < b.len() { n = 10 * n + (b[i] - b'0') as usize; i += 1; } n } None => 0 };
#[cfg(target_os = "macos")]
core::arch::global_asm!(".pushsection __TEXT,__text,regular,pure_instructions", ".no_dead_strip _optlab_pad", ".p2align 6", "_optlab_pad:", ".skip {}", ".popsection", const PAD);
#[cfg(target_os = "linux")]
core::arch::global_asm!(".pushsection .text.optlab_pad,\"axR\",@progbits", ".p2align 6", ".skip {}", ".popsection", const PAD);
/// ns per call: the best of 12 batches of about 60 us
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_nanos() > 40_000 || n > 1 << 22 { break } n *= 2; }
    (0..6).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
const LENS: [usize; 18] = [1, 4, 8, 16, 17, 24, 32, 48, 64, 80, 96, 128, 160, 200, 256, 320, 512, 1024];
fn main() {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let rot: usize = std::env::args().nth(1).map_or(0, |a| a.parse().unwrap());
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    let lens: Vec<usize> = std::env::var("LENS").map_or(LENS.to_vec(), |v| v.split(',').map(|x| x.trim().parse().unwrap()).collect());
    for len in lens {
        let d = black_box(&d[16..16 + len]);
        // random lengths from 1 to len
        let mut r = 0x9E37_79B9u32; let mix: Vec<usize> = (0..16384).map(|_| { r ^= r << 13; r ^= r >> 17; r ^= r << 5; 1 + (r as usize >> 7) % len }).collect(); let mix = black_box(&mix[..]);
        macro_rules! subject { ($k:ident) => {
            println!("new {len} {} {:.2}", stringify!($k), best(|n| for _ in 0..n { black_box($k::hash(black_box(d))); }));
            println!("chained {len} {} {:.2}", stringify!($k), best(|n| { let mut c = 1; for _ in 0..n { let mut h = $k::Hasher::new_with_initial(c); h.update(black_box(d)); c = h.finalize(); } black_box(c); }));
            println!("resumed {len} {} {:.2}", stringify!($k), best(|n| for _ in 0..n { let mut h = $k::Hasher::new_with_initial(black_box(1)); h.update(black_box(d)); black_box(h.finalize()); }));
            println!("update {len} {} {:.2}", stringify!($k), best(|n| { let mut h = $k::Hasher::new(); for _ in 0..n { h.update(black_box(d)); } black_box(h.finalize()); }));
            println!("memory {len} {} {:.2}", stringify!($k), best(|n| { let mut h = $k::Hasher::new(); h.update(d); for _ in 0..n { black_box(&mut h).update(black_box(d)); } black_box(h.finalize()); }));
            println!("mix {len} {} {:.2}", stringify!($k), best(|n| for i in 0..n as usize { let l = mix[i & 16383]; black_box($k::hash(black_box(&d[..l]))); }));
            println!("three {len} {} {:.2}", stringify!($k), best(|n| for _ in 0..n { let mut h = $k::Hasher::new(); h.update(black_box(d)); h.update(black_box(d)); h.update(black_box(d)); black_box(h.finalize()); }));
        } }
        for turn in 0..6 { match (turn + rot) % 6 {  0 => { subject!(crc_yf6); } 1 => { subject!(crc_yg1); } 2 => { subject!(crc_yg2); } 3 => { subject!(crc_yg3); } 4 => { subject!(crc_acc); } 5 => { subject!(crc_mst); } _ => {} } }
    }
}

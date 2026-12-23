//! Times updates of one hasher, ns each: `one`, the same slice again and again; `list`, slices from a
//! list; `mem`, a hasher in memory through a function; `byte`, `u32` and `u64`, of a size the compiler
//! knows; `vary`, slices from a list whose lengths vary from 1 to `len`.
use std::{hint::black_box, time::Instant};
/// ns per call: the best of six batches of 30 us and more
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_micros() > 30 || n > 1 << 22 { break } n *= 2; }
    (0..6).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
macro_rules! subjects { ($($k:ident)*) => { $(mod $k {
    #[inline(never)] pub fn list(l: &[&[u8]]) -> u32 { let mut h = $k::Hasher::new(); for s in l { h.update(s); } h.finalize() }
    #[inline(never)] pub fn mem(h: &mut $k::Hasher, s: &[u8]) { h.update(s); }
    #[inline(never)] pub fn byte(h: &mut $k::Hasher, l: &[u8]) { for &x in l { h.update(&[x]); } }
    #[inline(never)] pub fn u32(h: &mut $k::Hasher, l: &[u32]) { for x in l { h.update(&x.to_le_bytes()); } }
    #[inline(never)] pub fn u64(h: &mut $k::Hasher, l: &[u64]) { for x in l { h.update(&x.to_le_bytes()); } }
    #[inline(never)] pub fn both(h: &mut $k::Hasher, l: &[(u32, u64, u8)]) { for x in l { h.update(&x.0.to_le_bytes()); h.update(&x.1.to_le_bytes()); h.update(&[x.2]); } }
})* fn main() { run(&[$((stringify!($k), $k::list as fn(&[&[u8]]) -> u32)),*]); $(known!($k);)* } } }
macro_rules! known { ($k:ident) => {{
    let name = stringify!($k);
    let (b, w, q): (Vec<u8>, Vec<u32>, Vec<u64>) = ((0..256).map(|i| i as u8).collect(), (0..256).collect(), (0..256).collect());
    let m: Vec<(u32, u64, u8)> = (0..256).map(|i| (i, i as u64, i as u8)).collect();
    let mut h = ::$k::Hasher::new();
    for len in [1usize, 2, 4, 8, 12, 16, 32] { let s = black_box(&b[..len]); println!("one {len} {name} {:.2}", best(|n| { let mut h = ::$k::Hasher::new(); for _ in 0..n { h.update(black_box(s)); } black_box(h.finalize()); })); let mut h = ::$k::Hasher::new(); println!("mem {len} {name} {:.2}", best(|n| for _ in 0..n { $k::mem(&mut h, s) })); black_box(h.finalize()); }
    println!("byte 1 {name} {:.2}", best(|n| for _ in 0..n { $k::byte(&mut h, black_box(&b)) }) / 256.0);
    println!("u32 4 {name} {:.2}", best(|n| for _ in 0..n { $k::u32(&mut h, black_box(&w)) }) / 256.0);
    println!("u64 8 {name} {:.2}", best(|n| for _ in 0..n { $k::u64(&mut h, black_box(&q)) }) / 256.0);
    println!("fields 13 {name} {:.2}", best(|n| for _ in 0..n { $k::both(&mut h, black_box(&m)) }) / 768.0);
    black_box(h.finalize());
}} }
fn run(all: &[(&str, fn(&[&[u8]]) -> u32)]) {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    for len in [1usize, 2, 3, 4, 8, 12, 16, 17, 32, 64, 128, 256] {
        let l: Vec<&[u8]> = (0..2048).map(|i| &d[16 * i..][..len]).collect();
        for (name, f) in all { println!("list {len} {name} {:.2}", best(|n| for _ in 0..n { black_box(f(black_box(&l))); }) / 2048.0); }
    }
    let mut x = 1u64;
    for top in [8usize, 16, 32, 64, 255] {
        let ls: Vec<Vec<&[u8]>> = (0..16).map(|_| (0..2048).map(|i| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; &d[16 * i..][..1 + (x >> 20) as usize % top] }).collect()).collect();
        for (name, f) in all { let mut at = 0; println!("vary {top} {name} {:.2}", best(|n| for _ in 0..n { at = (at + 1) % 16; black_box(f(black_box(&ls[at]))); }) / 2048.0); }
    }
    let want = all[0].1(&[&d[..1], &d[..4], &d[..8], &d[..13], &d[..1], &d[..77]]);
    for (name, f) in all { assert_eq!(f(&[&d[..1], &d[..4], &d[..8], &d[..13], &d[..1], &d[..77]]), want, "{name}"); }
}
subjects! { crc_mst crc_f20 crc_f21 crc_f22 crc_f23 }

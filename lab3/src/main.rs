//! Times each kind of use, for the crates named in $ORDER in turn.
use std::{hint::black_box, time::Instant};
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_nanos() > 30_000 || n > 1 << 22 { break } n *= 2; }
    (0..5).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
const LENS: [usize; 18] = [1, 4, 5, 8, 9, 15, 16, 17, 24, 31, 32, 48, 64, 80, 128, 200, 256, 300];
fn main() {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    let order = std::env::var("ORDER").unwrap();
    for len in LENS {
        let d = black_box(&d[16..16 + len]);
        for name in order.split(',') {
            macro_rules! row { ($k:ident, $r:literal, $f:expr) => { println!("{} {len} {} {:.2}", $r, stringify!($k), best($f)) } }
            macro_rules! subject { ($k:ident) => { if name == &stringify!($k)[4..] {
                row!($k, "new", |n| { let mut out = 0; for _ in 0..n { out = $k::hash(black_box(d)); black_box(&mut out); } black_box(out); });
                row!($k, "chained", |n| { let mut c = 1; for _ in 0..n { let mut h = $k::Hasher::new_with_initial(c); h.update(black_box(d)); c = h.finalize(); } black_box(c); });
                row!($k, "two", |n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); h.update(black_box(d)); h.update(black_box(d)); out = h.finalize(); black_box(&mut out); } black_box(out); });
                row!($k, "memory", |n| { let mut h = $k::Hasher::new(); h.update(d); for _ in 0..n { let (h, d) = black_box((&mut h, d)); h.update(d); } black_box(h.finalize()); });
                row!($k, "mem1", |n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); { let (h, d) = black_box((&mut h, d)); h.update(d); } out = h.finalize(); black_box(&mut out); } black_box(out); });
                row!($k, "mem2", |n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); for _ in 0..2 { let (h, d) = black_box((&mut h, d)); h.update(d); } out = h.finalize(); black_box(&mut out); } black_box(out); });
                row!($k, "mem3", |n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); for _ in 0..3 { let (h, d) = black_box((&mut h, d)); h.update(d); } out = h.finalize(); black_box(&mut out); } black_box(out); });
                // As a program's own type often has it: a hasher in a field, behind calls.
                struct Sink { h: $k::Hasher }
                #[inline(never)] fn write(s: &mut Sink, d: &[u8]) { s.h.update(d) }
                #[inline(never)] fn finish(s: &mut Sink) -> u32 { std::mem::take(&mut s.h).finalize() }
                row!($k, "field2", |n| { let mut out = 0; let mut s = Sink { h: $k::Hasher::new() }; for _ in 0..n { write(&mut s, black_box(d)); write(&mut s, black_box(d)); out = finish(&mut s); black_box(&mut out); } black_box(out); });
            } } }
            subject!(crc_mst); subject!(crc_old); subject!(crc_dev); subject!(crc_cold); subject!(crc_pos);
        }
    }
}

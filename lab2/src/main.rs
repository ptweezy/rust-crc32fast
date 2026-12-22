//! Times each crate at each optimization level: a new CRC, one that goes on from the last, updates of
//! a hasher that the compiler can keep in registers, of one fed from a list of 64 slices, of one in
//! memory, and three updates. The result has a stack slot of its own: where the compiler puts it in the
//! next call's arguments' slot, some CPUs hold that call up.
use std::{hint::black_box, time::Instant};
/// ns per call: the best of 12 batches of about 60 us
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_nanos() > 40_000 || n > 1 << 22 { break } n *= 2; }
    (0..6).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
const LENS: [usize; 20] = [1, 2, 3, 4, 5, 8, 9, 12, 16, 17, 24, 31, 32, 48, 64, 80, 128, 256, 1000, 4096];
fn main() {
    let d: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    for len in LENS {
        let d = black_box(&d[16..16 + len]);
        let list = [d; 64];
        let list = black_box(&list[..]);
        macro_rules! subject { ($k:ident) => {{
            #[inline(never)]
            fn feed(d: &[&[u8]]) -> u32 { let mut h = $k::Hasher::new(); for c in d { h.update(c); } h.finalize() }
            println!("fed {len} {} {:.2}", stringify!($k), best(|n| for _ in 0..n.div_ceil(64) { black_box(feed(list)); }));
            println!("new {len} {} {:.2}", stringify!($k), best(|n| { let mut out = 0; for _ in 0..n { out = $k::hash(black_box(d)); black_box(&mut out); } black_box(out); }));
            println!("chained {len} {} {:.2}", stringify!($k), best(|n| { let mut c = 1; for _ in 0..n { let mut h = $k::Hasher::new_with_initial(c); h.update(black_box(d)); c = h.finalize(); } black_box(c); }));
            println!("update {len} {} {:.2}", stringify!($k), best(|n| { let mut h = $k::Hasher::new(); for _ in 0..n { h.update(black_box(d)); } black_box(h.finalize()); }));
            println!("memory {len} {} {:.2}", stringify!($k), best(|n| { let mut h = $k::Hasher::new(); h.update(d); for _ in 0..n { let (h, d) = black_box((&mut h, d)); h.update(d); } black_box(h.finalize()); }));
            println!("one {len} {} {:.2}", stringify!($k), best(|n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); h.update(black_box(d)); out = h.finalize(); black_box(&mut out); } black_box(out); }));
            println!("two {len} {} {:.2}", stringify!($k), best(|n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); h.update(black_box(d)); h.update(black_box(d)); out = h.finalize(); black_box(&mut out); } black_box(out); }));
            println!("mem2 {len} {} {:.2}", stringify!($k), best(|n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); for _ in 0..2 { let (h, d) = black_box((&mut h, d)); h.update(d); } out = h.finalize(); black_box(&mut out); } black_box(out); }));
            println!("three {len} {} {:.2}", stringify!($k), best(|n| { let mut out = 0; for _ in 0..n { let mut h = $k::Hasher::new(); h.update(black_box(d)); h.update(black_box(d)); h.update(black_box(d)); out = h.finalize(); black_box(&mut out); } black_box(out); }));
            // As a program's own type often has it: a hasher in a field, behind calls.
            struct Sink { h: $k::Hasher }
            #[inline(never)] fn write(s: &mut Sink, d: &[u8]) { s.h.update(d) }
            #[inline(never)] fn finish(s: &mut Sink) -> u32 { std::mem::take(&mut s.h).finalize() }
            println!("field {len} {} {:.2}", stringify!($k), best(|n| { let mut out = 0; let mut s = Sink { h: $k::Hasher::new() }; for _ in 0..n { write(&mut s, black_box(d)); write(&mut s, black_box(d)); out = finish(&mut s); black_box(&mut out); } black_box(out); }));
        }} }
        subject!(crc_mst); subject!(crc_p87); subject!(crc_old); subject!(crc_dev); subject!(crc_dc); subject!(crc_db);
    }
}

//! Times hashers with few updates, and the other uses beside them. Prints `<row> <len> <subject> <ns>`:
//! `one` to `four`, a local hasher with as many updates of `len` bytes; `m1` to `m6`, one in memory;
//! `r2` to `r6`, the same in a loop whose count isn't known before;
//! `png`, 4 bytes and then `len`; `new`, `hash`; `cha`, a CRC that goes on from the last; and for each
//! update, `fed`, a hasher fed from a list of 64 slices, `upd`, one in registers, and `mem`, one in
//! memory. `f1` to `f8`, per update, are new hashers for each so many of the list, in a loop like that of
//! `fed`. A row that starts with `v` has lengths that vary from 1 to `len`.
#![allow(clippy::all)]
use std::{hint::black_box, time::Instant};
/// ns per call: the best of six batches of 40 us
fn best(mut batch: impl FnMut(u32)) -> f64 {
    let mut n = 4u32;
    loop { let t = Instant::now(); batch(n); if t.elapsed().as_nanos() > 40_000 || n > 1 << 22 { break } n *= 2; }
    (0..6).map(|_| { let t = Instant::now(); batch(n); t.elapsed().as_nanos() as f64 / n as f64 }).fold(f64::MAX, f64::min)
}
type S<'a> = &'a [&'a [u8]];
macro_rules! subjects { ($($k:ident)*) => { $(#[allow(dead_code)] mod $k {
    use super::*;
    use ::$k::{hash, Hasher};
    #[inline(never)] fn feed(l: S) -> u32 { let mut h = Hasher::new(); for s in l { h.update(s); } h.finalize() }
    #[inline(never)] fn feeds(l: S, each: usize) -> u32 { let mut c = 0; for part in l.chunks(each) { let mut h = Hasher::new(); for s in part { h.update(s); } c ^= h.finalize(); } c }
    macro_rules! row { ($name:literal, $n:expr, |$it:ident| $b:expr) => { println!("{} {} {} {:.2}", $name, $n, stringify!($k), best(|n| { let mut out = 0u32; let mut i = 0; while i < n { let $it = i as usize; out = $b; black_box(&mut out); i += 1; } black_box(out); })) } }
    pub fn fixed(d: &[u8], len: usize) {
        let d = black_box(&d[16..16 + len]);
        let list = [d; 64]; let list = black_box(&list[..]); let tag = black_box(&d[..len.min(4)]);
        row!("one", len, |_i| { let mut h = Hasher::new(); h.update(black_box(d)); h.finalize() });
        row!("two", len, |_i| { let mut h = Hasher::new(); h.update(black_box(d)); h.update(black_box(d)); h.finalize() });
        row!("three", len, |_i| { let mut h = Hasher::new(); h.update(black_box(d)); h.update(black_box(d)); h.update(black_box(d)); h.finalize() });
        row!("four", len, |_i| { let mut h = Hasher::new(); h.update(black_box(d)); h.update(black_box(d)); h.update(black_box(d)); h.update(black_box(d)); h.finalize() });
        macro_rules! up { ($h:ident) => { { let (h, d) = black_box((&mut $h, d)); h.update(d); } } }
        row!("m1", len, |_i| { let mut h = Hasher::new(); { up!(h) } h.finalize() });
        row!("m2", len, |_i| { let mut h = Hasher::new(); { up!(h) } { up!(h) } h.finalize() });
        row!("m3", len, |_i| { let mut h = Hasher::new(); { up!(h) } { up!(h) } { up!(h) } h.finalize() });
        row!("m4", len, |_i| { let mut h = Hasher::new(); { up!(h) } { up!(h) } { up!(h) } { up!(h) } h.finalize() });
        row!("m6", len, |_i| { let mut h = Hasher::new(); { up!(h) } { up!(h) } { up!(h) } { up!(h) } { up!(h) } { up!(h) } h.finalize() });
        macro_rules! run { ($name:literal, $m:literal) => { row!($name, len, |_i| { let mut h = Hasher::new(); for _ in 0..black_box($m) { let (h, d) = black_box((&mut h, d)); h.update(d); } h.finalize() }) } }
        run!("r2", 2); run!("r3", 3); run!("r4", 4); run!("r6", 6);
        if len >= 4 { row!("png", len, |_i| { let mut h = Hasher::new(); h.update(black_box(tag)); h.update(black_box(d)); h.finalize() }); }
        row!("new", len, |_i| hash(black_box(d)));
        println!("cha {len} {} {:.2}", stringify!($k), best(|n| { let mut c = 1; for _ in 0..n { let mut h = Hasher::new_with_initial(c); h.update(black_box(d)); c = h.finalize(); } black_box(c); }));
        println!("upd {len} {} {:.2}", stringify!($k), best(|n| { let mut h = Hasher::new(); for _ in 0..n { h.update(black_box(d)); } black_box(h.finalize()); }));
        println!("mem {len} {} {:.2}", stringify!($k), best(|n| { let mut h = Hasher::new(); h.update(d); for _ in 0..n { let (h, d) = black_box((&mut h, d)); h.update(d); } black_box(h.finalize()); }));
        println!("fed {len} {} {:.2}", stringify!($k), best(|n| for _ in 0..n.div_ceil(64) { black_box(feed(list)); }));
        for each in [1usize, 2, 4, 8] { println!("f{each} {len} {} {:.2}", stringify!($k), best(|n| for _ in 0..n.div_ceil(64) { black_box(feeds(list, black_box(each))); })); }
    }
    /// A slice at random, from numbers that no batch repeats.
    #[inline(always)] fn draw<'a>(x: &mut u64, d: &'a [u8; 1 << 17], top: usize) -> &'a [u8] { *x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407); let at = 16 * (*x >> 52) as usize; &d[at..at + 1 + ((*x >> 40) as usize & (top - 1) & 0xFFFF)] }
    #[inline(never)] fn drawn(x: &mut u64, d: &[u8; 1 << 17], top: usize) -> u32 { let mut y = *x; let mut h = Hasher::new(); for _ in 0..64 { h.update(draw(&mut y, d, top)); } *x = y; h.finalize() }
    pub fn vary(d: &[u8; 1 << 17], top: usize) {
        let top = black_box(top); let mut x = 1u64;
        row!("vone", top, |_i| { let mut h = Hasher::new(); h.update(draw(&mut x, d, top)); h.finalize() });
        row!("vtwo", top, |_i| { let mut h = Hasher::new(); h.update(draw(&mut x, d, top)); h.update(draw(&mut x, d, top)); h.finalize() });
        row!("vthree", top, |_i| { let mut h = Hasher::new(); h.update(draw(&mut x, d, top)); h.update(draw(&mut x, d, top)); h.update(draw(&mut x, d, top)); h.finalize() });
        row!("vfour", top, |_i| { let mut h = Hasher::new(); h.update(draw(&mut x, d, top)); h.update(draw(&mut x, d, top)); h.update(draw(&mut x, d, top)); h.update(draw(&mut x, d, top)); h.finalize() });
        row!("vm2", top, |_i| { let mut h = Hasher::new(); { let (h, d) = black_box((&mut h, draw(&mut x, d, top))); h.update(d); } { let (h, d) = black_box((&mut h, draw(&mut x, d, top))); h.update(d); } h.finalize() });
        row!("vm3", top, |_i| { let mut h = Hasher::new(); for _ in 0..black_box(3) { let (h, d) = black_box((&mut h, draw(&mut x, d, top))); h.update(d); } h.finalize() });
        row!("vnew", top, |_i| hash(draw(&mut x, d, top)));
        println!("vcha {top} {} {:.2}", stringify!($k), best(|n| { let mut c = 1; for _ in 0..n { let mut h = Hasher::new_with_initial(c); h.update(draw(&mut x, d, top)); c = h.finalize(); } black_box(c); }));
        println!("vfed {top} {} {:.2}", stringify!($k), best(|n| for _ in 0..n.div_ceil(64) { black_box(drawn(&mut x, d, top)); }));
        println!("vmem {top} {} {:.2}", stringify!($k), best(|n| { let mut h = Hasher::new(); h.update(&d[..5]); h.update(&d[..5]); for _ in 0..n { let (h, d) = black_box((&mut h, draw(&mut x, d, top))); h.update(d); } black_box(h.finalize()); }));
    }
    pub fn sum(l: S) -> u32 { let mut a = 0u32; for w in l.windows(4).take(4000) { for m in 0..=4 { let mut h = Hasher::new(); for s in &w[..m] { h.update(s); } let c = h.finalize(); let mut r = Hasher::new_with_initial(a); r.update(w[0]); a = a.rotate_left(1) ^ c ^ hash(w[m % 4]) ^ r.finalize() ^ feed(&w[..m]); } } a }
})* fn main() {
    let d: Vec<u8> = (0..140_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64);
    let d = black_box(&d[base..]);
    let arg = |n| std::env::args().nth(n).filter(|x| !x.is_empty());
    let lens: Vec<usize> = arg(1).unwrap_or("1,2,3,4,5,7,8,9,12,15,16,17,24,31,32,48,64,80,100,128,200,256,512,1024".into()).split(',').filter_map(|x| x.parse().ok()).collect();
    let tops: Vec<usize> = arg(2).unwrap_or("4,8,16,32,64,256".into()).split(',').filter_map(|x| x.parse().ok()).collect();
    let mut x = 1u64;
    let mut lists = vec![];
    for &top in &tops { lists.push((top, (0..5000).map(|i| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; &d[16 * (i % 4096)..][..1 + (x >> 20) as usize % top] }).collect::<Vec<&[u8]>>())); }
    for (top, l) in &lists { let s = [$((stringify!($k), $k::sum(l))),*]; assert!(s.iter().all(|x| x.1 == s[0].1), "{top}: {s:x?}"); }
    for &len in &lens { $($k::fixed(d, len);)* }
    let d: &[u8; 1 << 17] = d[..1 << 17].try_into().unwrap();
    for (top, _) in &lists { $($k::vary(d, *top);)* }
} } }
include!("subjects.rs");

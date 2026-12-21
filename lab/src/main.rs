use std::{hint::black_box, time::Instant};
extern "C" {
    fn r_direct(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;
    fn r_align(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;
    fn r_addr(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;
    fn r_ab(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;
    fn r_ab_addr(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;

    fn f_now_256(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;
    fn f_now_192(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;
    fn f_pair_ab_256(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;
}
#[repr(align(64))]
struct A([u8; 16384]);
static K: A = A([0x5a; 16384]);
const LENS: &[usize] = &[128,192,256];
type F = fn(&[u8]) -> u32;
#[inline(never)]
fn asm256(d: &[u8]) -> u32 { unsafe { f_now_256(0, d.as_ptr(), d.len(), K.0.as_ptr()) } }
#[inline(never)]
fn asm192(d: &[u8]) -> u32 { unsafe { f_now_192(0, d.as_ptr(), d.len(), K.0.as_ptr()) } }
#[inline(never)]
fn pair256(d: &[u8]) -> u32 { unsafe { f_pair_ab_256(0, d.as_ptr(), d.len(), K.0.as_ptr()) } }
#[inline(never)]
fn r_direct_f(d: &[u8]) -> u32 { unsafe { r_direct(0, d.as_ptr(), d.len(), K.0.as_ptr()) } }
#[inline(never)]
fn r_align_f(d: &[u8]) -> u32 { unsafe { r_align(0, d.as_ptr(), d.len(), K.0.as_ptr()) } }
#[inline(never)]
fn r_addr_f(d: &[u8]) -> u32 { unsafe { r_addr(0, d.as_ptr(), d.len(), K.0.as_ptr()) } }
#[inline(never)]
fn r_ab_f(d: &[u8]) -> u32 { unsafe { r_ab(0, d.as_ptr(), d.len(), K.0.as_ptr()) } }
#[inline(never)]
fn r_ab_addr_f(d: &[u8]) -> u32 { unsafe { r_ab_addr(0, d.as_ptr(), d.len(), K.0.as_ptr()) } }
#[inline(never)]
fn none(d: &[u8]) -> u32 { d.len() as u32 }
fn mix(i: u64) -> u64 {
    let mut z = i.wrapping_mul(0x9E3779B97F4A7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}
#[inline(never)]
fn run(f: F, d: &[u8], len0: usize, n: u64, how: u32) -> u32 {
    let mut s = 0;
    let span = black_box(1u64);
    for i in 0..n {
        let len = if how == 3 { len0 + ((mix(i) as u32 as u64 * span) >> 32) as usize } else { len0 };
        let o = match how {
            0 => 64,
            1 => ((i.wrapping_mul(0x9E3779B97F4A7C15) >> 53) as usize) & !15,
            _ => (mix(i) >> 52) as usize & !15,
        };
        s ^= f(&d[o..o + len]);
    }
    s
}
fn main() {
    let mut d = Box::new(A([0; 16384]));
    for (i, x) in d.0.iter_mut().enumerate() { *x = (i * 167 + 13) as u8; }
    let ghz = {
        let t = Instant::now();
        let mut x = 1u64;
        for _ in 0..20_000_000u64 { unsafe { std::arch::asm!("add {x}, {x}, #1", "add {x}, {x}, #1", "add {x}, {x}, #1", "add {x}, {x}, #1", "add {x}, {x}, #1", "add {x}, {x}, #1", "add {x}, {x}, #1", "add {x}, {x}, #1", x = inout(reg) x) } }
        black_box(x);
        160_000_000.0 / t.elapsed().as_nanos() as f64
    };
    println!("{ghz:.2} GHz");
    let v: &[(&str, F, &[usize])] = &[
        ("none", none, &[256]), ("asm_now", asm256, &[256]), ("asm_now", asm192, &[192]), ("asm_pair_ab", pair256, &[256]),
        ("r_direct", r_direct_f, &[128, 192, 256]), ("r_align", r_align_f, &[128, 192, 256]), ("r_addr", r_addr_f, &[128, 192, 256]), ("r_ab", r_ab_f, &[128, 192, 256]), ("r_ab_addr", r_ab_addr_f, &[128, 192, 256]),
        ("acc", crc_acc::hash, LENS), ("h1", crc_h1::hash, LENS),
    ];
    for (name, f, lens) in v { for &len in *lens {
        let mut out = String::new();
        for how in [0, 2, 3] {
            let mut best = f64::MAX;
            for _ in 0..12 { let t = Instant::now(); black_box(run(black_box(*f), black_box(&d.0), len, 50_000, how)); best = best.min(t.elapsed().as_nanos() as f64 / 50_000.0); }
            out += &format!(" {:7.1}", best * ghz);
        }
        println!("r {name:12} {len:4} {out}");
    } }
}

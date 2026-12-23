//! Cycles per update for each pair of a caller's loop and a kernel, both as machine code.
use std::{arch::{asm, global_asm}, hint::black_box, time::Instant};
global_asm!(include_str!("k.s"));
type K = unsafe extern "C" fn();
extern "C" { fn lp(); fn ld(); fn ln(); fn lo(); fn ldr(); fn lfp(); fn lfm(); fn kd16(); fn kpb(); fn kd(); fn kxb(); fn kz(); fn kw(); fn ka(); fn s0(); fn s1(); fn s2(); fn s3(); fn s4(); fn s5(); fn s6(); fn s7(); fn s8(); }
global_asm!(".globl kn", ".balign 64", "kn: ret");
extern "C" { fn kn(); }
#[inline(never)] fn run(l: K, k: K, k16: K, list: &[&[u8]]) -> u128 { let r = list.as_ptr_range(); let x: std::arch::x86_64::__m128i; unsafe { asm!("movq xmm0, rax", "call r8", in("r8") l, in("rax") 0x1234_5678_9abcu64, inout("rdi") r.start => _, inout("rsi") r.end => _, inout("rdx") k => _, inout("rcx") k16 => _, out("xmm0") x, clobber_abi("C")); std::mem::transmute(x) } }
/// ns per cycle, from a chain of multiplies that take three each
fn cycle() -> f64 { let n = 8_000u64; (0..5).map(|_| { let t = Instant::now(); unsafe { asm!("2:", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "dec {n}", "jnz 2b", x = inout(reg) 3u64 => _, n = inout(reg) n => _) } t.elapsed().as_nanos() as f64 / (24 * n) as f64 }).fold(f64::MAX, f64::min) }
fn main() {
    let d: Vec<u8> = (0..1u32 << 16).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64); let d = black_box(&d[base..]);
    let z = is_x86_feature_detected!("avx512vl");
    let loops: [(&str, K); 7] = [("lp", lp), ("ld", ld), ("ldr", ldr), ("ln", ln), ("lo", lo), ("lfp", lfp), ("lfm", lfm)];
    let long: Vec<(&str, K)> = [("kpb", kpb as K), ("kd", kd), ("kxb", kxb), ("ka", ka), ("kz", kz), ("kw", kw)].into_iter().filter(|x| z || !["kz", "kw"].contains(&x.0)).collect();
    let short: [(&str, K); 12] = [("kpb", kpb), ("kd16", kd16), ("ka", ka), ("s0", s0), ("s1", s1), ("s2", s2), ("s3", s3), ("s4", s4), ("s5", s5), ("s6", s6), ("s7", s7), ("s8", s8)];
    for len in [16usize, 32, 48, 0, 80, 128, 256] {
        let list: Vec<&[u8]> = (0..64).map(|i| &d[16 + 512 * i..][..if len == 0 { 17 + (i * 37 + 11) % 48 } else { len }]).collect(); let list = black_box(&list[..]);
        let mut rows = vec![];
        for (l_, l) in loops { rows.push((l_, "none", l, kn as K, kn as K)); if len == 16 { for (k_, k) in short { rows.push((l_, k_, l, k, k)) } } else { for &(k_, k) in &long { if len < 65 || ["kpb", "kd", "kxb"].contains(&k_) { rows.push((l_, k_, l, k, k)) } } } }
        { let k0 = if len < 257 { run(ln, kpb, kpb, list) } else { 0 }; for r in &rows { if r.1 != "none" { assert_eq!(run(r.2, r.3, r.4, list), k0, "{} {} {}", len, r.0, r.1) } } }
        let mut best = vec![vec![]; rows.len()];
        for _ in 0..15 { let c = cycle(); for (i, &(_, _, l, k, k16)) in rows.iter().enumerate() { let t = Instant::now(); for _ in 0..40 { run(l, k, k16, list); } best[i].push(t.elapsed().as_nanos() as f64 / 2560.0 / c) } }
        for (i, r) in rows.iter().enumerate() { best[i].sort_by(f64::total_cmp); println!("{} {} {} {:.2}", if len == 0 { "mix".into() } else { len.to_string() }, r.0, r.1, best[i][7]) }
    }
}

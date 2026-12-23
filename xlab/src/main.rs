//! Cycles per update for each pair of a caller's loop and a kernel, both as machine code.
use std::{arch::{asm, global_asm}, hint::black_box, time::Instant};
global_asm!(include_str!("k.s"));
type K = unsafe extern "C" fn();
extern "C" { fn lp(); fn ld(); fn ln(); fn lf(); fn lo(); fn kp(); fn kd(); fn kd16(); fn kds(); fn kx(); }
global_asm!(".globl kn", ".balign 64", "kn: ret");
extern "C" { fn kn(); }
#[inline(never)] fn run(l: K, k: K, k16: K, list: &[&[u8]]) { let r = list.as_ptr_range(); unsafe { asm!("call r8", in("r8") l, inout("rdi") r.start => _, inout("rsi") r.end => _, inout("rdx") k => _, inout("rcx") k16 => _, clobber_abi("C")) } }
/// ns per cycle, from a chain of additions that take one each
fn cycle() -> f64 { let n = 20_000u64; (0..5).map(|_| { let t = Instant::now(); unsafe { asm!("2:", "add {x}, 1", "add {x}, 3", "add {x}, 1", "add {x}, 3", "add {x}, 1", "add {x}, 3", "add {x}, 1", "add {x}, 3", "dec {n}", "jnz 2b", x = inout(reg) 1u64 => _, n = inout(reg) n => _) } t.elapsed().as_nanos() as f64 / (8 * n) as f64 }).fold(f64::MAX, f64::min) }
fn main() {
    let d: Vec<u8> = (0..1u32 << 16).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let base = d.as_ptr().align_offset(64); let d = black_box(&d[base..]);
    let loops: [(&str, K); 5] = [("lp", lp), ("ld", ld), ("ln", ln), ("lf", lf), ("lo", lo)];
    let kernels: [(&str, K); 4] = [("kp", kp), ("kd", kd), ("kds", kds), ("kx", kx)];
    for len in [16usize, 17, 32, 40, 48, 64, 0] {
        let list: Vec<&[u8]> = (0..64).map(|i| &d[16 + 256 * i..][..if len == 0 { 17 + (i * 37 + 11) % 48 } else { len }]).collect(); let list = black_box(&list[..]);
        let mut rows = vec![];
        for (ln_, l) in loops { rows.push((ln_, "none", l, kn as K, kn as K)); for (kn_, k) in kernels { if len == 16 { if kn_ == "kp" { rows.push((ln_, "kp", l, k, k)) } else if kn_ == "kd" { rows.push((ln_, "kd16", l, kd16 as K, kd16 as K)) } } else { rows.push((ln_, kn_, l, k, kd16 as K)) } } }
        let mut best = vec![vec![]; rows.len()];
        for _ in 0..15 { let c = cycle(); for (i, &(_, _, l, k, k16)) in rows.iter().enumerate() { let t = Instant::now(); for _ in 0..40 { run(l, k, k16, list) } best[i].push(t.elapsed().as_nanos() as f64 / 2560.0 / c) } }
        for (i, r) in rows.iter().enumerate() { best[i].sort_by(f64::total_cmp); println!("{} {} {} {:.2}", if len == 0 { "mix".into() } else { len.to_string() }, r.0, r.1, best[i][7]) }
    }
}

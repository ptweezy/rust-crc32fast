# Writes lab.rs: hand-ordered variants of crc_near for `n` 16-byte vectors, timed against each other.
import subprocess
S="/tmp/claude-1000/s/049942775388/scratchpad"
def prologue(first="ab"):
    return """ sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65"""
def epi(split):
    # first vector with the state, last
    j = " eor v0.16b, v0.16b, v2.16b\n eor v0.16b, v1.16b, v0.16b" 
    return """ mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
"""+j+"""
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret"""
def fn(name, n, order, exits=True, pairs=False):
    o=[f" .p2align 6\n .globl {name}\n{name}:", prologue()]
    o.append(" ldr q1, [x1, x9]\n ldr q5, [x3]\n and v1.16b, v5.16b, v1.16b\n movi v0.2d, #0")
    i=1
    while i<n-1:
        s = 0 if i%2 else 1   # the sum of the plain form
        if pairs and i+1<n-1:
            o.append(f" ldp q2, q6, [x1, #{16*i}]\n ldp q3, q7, [x8, #{16*i}]")
            if exits: o.append(f" cmp x2, #{16*i+33}")
            if order=="ab":
                o.append(" pmull v4.1q, v2.1d, v3.1d\n eor v0.16b, v0.16b, v4.16b\n pmull2 v2.1q, v2.2d, v3.2d\n eor v1.16b, v1.16b, v2.16b\n pmull v4.1q, v6.1d, v7.1d\n eor v0.16b, v0.16b, v4.16b\n pmull2 v6.1q, v6.2d, v7.2d\n eor v1.16b, v1.16b, v6.16b")
            else:
                o.append(" pmull v4.1q, v2.1d, v3.1d\n pmull2 v2.1q, v2.2d, v3.2d\n pmull v5.1q, v6.1d, v7.1d\n pmull2 v6.1q, v6.2d, v7.2d\n eor v2.16b, v2.16b, v4.16b\n eor v6.16b, v6.16b, v5.16b\n eor v0.16b, v0.16b, v2.16b\n eor v1.16b, v1.16b, v6.16b")
            if exits: o.append(" b.lo 9f")
            i+=2; continue
        o.append(f" ldr q2, [x1, #{16*i}]\n ldr q3, [x8, #{16*i}]")
        if exits: o.append(f" cmp x2, #{16*i+17}")
        if order=="now":
            o.append(f" pmull v4.1q, v2.1d, v3.1d\n pmull2 v2.1q, v2.2d, v3.2d\n eor v2.16b, v2.16b, v4.16b\n eor v{s}.16b, v{s}.16b, v2.16b")
        elif order=="ab":      # sums of the low and of the high products, interleaved
            o.append(" pmull v4.1q, v2.1d, v3.1d\n eor v0.16b, v0.16b, v4.16b\n pmull2 v2.1q, v2.2d, v3.2d\n eor v1.16b, v1.16b, v2.16b")
        elif order=="abseq":   # the same sums, multiplies first
            o.append(" pmull v4.1q, v2.1d, v3.1d\n pmull2 v2.1q, v2.2d, v3.2d\n eor v0.16b, v0.16b, v4.16b\n eor v1.16b, v1.16b, v2.16b")
        elif order=="serial":  # one sum, interleaved
            o.append(" pmull v4.1q, v2.1d, v3.1d\n eor v0.16b, v0.16b, v4.16b\n pmull2 v2.1q, v2.2d, v3.2d\n eor v0.16b, v0.16b, v2.16b")
        if exits: o.append(" b.lo 9f")
        i+=1
    o.append("9:"); o.append(epi(0)); return "\n".join(o)
def accepted(name, n):
    t=subprocess.run(["python3","-I",S+"/tools/a64pathA.py",S+"/late/cut/linasm-acc.s","crc_near_eor3",str(16*n)],capture_output=True,text=True).stdout
    b=[l for l in t.split("\n") if l.strip() and not l.startswith(".L") and not l.strip().startswith(("cbz","cbnz"))]
    b=[" b.vs 9f" if l.strip().startswith("b.") else l for l in b]   # never taken
    return f" .p2align 6\n .globl {name}\n{name}:\n"+"\n".join(b)+"\n9: ret"
V=[]
A=[]
for n in (8,12,16):
    for tag,kw in [("now",dict(order="now")),("ab",dict(order="ab")),("abseq",dict(order="abseq")),("serial",dict(order="serial")),("now_noexit",dict(order="now",exits=False)),("ab_noexit",dict(order="ab",exits=False)),("pair_now",dict(order="now",pairs=True)),("pair_ab",dict(order="ab",pairs=True))]:
        nm=f"f_{tag}_{16*n}"; A.append(fn(nm,n,**kw)); V.append((nm,16*n))
    if n==16: A.append(accepted("f_accepted_256",16)); V.append(("f_accepted_256",256))
asm="\n".join(A)
apple="\n".join(A)
open("lab.S","w").write(".arch armv8.2-a+crc+aes+sha3\n.text\n"+asm+"\n")
open("lab_apple.S","w").write(".text\n"+apple.replace("f_","_f_").replace(".arch armv8.2-a+crc+aes+sha3\n","")+"\n")
rs="""use std::hint::black_box; use std::time::Instant;
extern "C" { %s }
type F = unsafe extern "C" fn(u32, *const u8, usize, *const u8) -> u32;
#[inline(never)] fn adds(n: u64) -> u64 { let mut x = 1u64; for i in 0..n { x = black_box_add(x, i); } x }
#[inline(always)] fn black_box_add(x: u64, _i: u64) -> u64 { let y; unsafe { std::arch::asm!("add {y}, {x}, #1", "add {y}, {y}, #1", "add {y}, {y}, #1", "add {y}, {y}, #1", "add {y}, {y}, #1", "add {y}, {y}, #1", "add {y}, {y}, #1", "add {y}, {y}, #1", x = in(reg) x, y = out(reg) y) }; y }
fn main() {
    #[repr(align(64))] struct A([u8; 16384]);
    let mut d = Box::new(A([0; 16384])); for (i, x) in d.0.iter_mut().enumerate() { *x = (i * 167 + 13) as u8; }
    let t = Instant::now(); black_box(adds(20_000_000)); let ghz = 160_000_000.0 / t.elapsed().as_nanos() as f64;
    println!("{:.2} GHz", ghz);
    let v: &[(&str, F, usize)] = &[%s];
    let mut best = vec![f64::MAX; v.len()];
    for _ in 0..15 { for (j, (_, f, len)) in v.iter().enumerate() {
        let n = 60_000u64; let mut s = 0u32; let t = Instant::now();
        for i in 0..n { let o = ((i.wrapping_mul(0x9E3779B97F4A7C15) >> 53) as usize) & !15; s ^= unsafe { f(0, d.0.as_ptr().add(8192 + o), *len, d.0.as_ptr()) }; }
        black_box(s); let e = t.elapsed().as_nanos() as f64 / n as f64; if e < best[j] { best[j] = e; }
    } }
    for (j, (name, _, _)) in v.iter().enumerate() { println!("{:22} {:6.2} ns {:6.1} cycles", name, best[j], best[j] * ghz); }
}
""" % (" ".join(f"fn {n}(c: u32, p: *const u8, l: usize, k: *const u8) -> u32;" for n,_ in V), ", ".join(f'("{n}", {n}, {l})' for n,l in V))
open("lab.rs","w").write(rs)

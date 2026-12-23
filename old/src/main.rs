// Random operation sequences on two copies of the crate, compared after every step.
// seq <seconds> <threads> <seed>
use std::hash::Hasher as _;
use std::time::{Duration, Instant};
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
}
fn len(r: &mut Rng) -> usize {
    match r.below(100) {
        0..=54 => r.below(18),
        55..=74 => r.below(70),
        75..=88 => r.below(300),
        89..=95 => r.below(2600),
        96..=98 => r.below(9000),
        _ => r.below(70000),
    }
}
#[derive(Clone)]
struct Pair { m: crc_m::Hasher, n: crc_n::Hasher }
impl Pair {
    fn new(r: &mut Rng) -> Pair {
        match r.below(8) {
            0..=3 => Pair { m: crc_m::Hasher::new(), n: crc_n::Hasher::new() },
            4 => Pair { m: Default::default(), n: Default::default() },
            5 => { let i = r.next() as u32; Pair { m: crc_m::Hasher::new_with_initial(i), n: crc_n::Hasher::new_with_initial(i) } }
            6 => Pair { m: crc_m::Hasher::new_with_initial(0), n: crc_n::Hasher::new_with_initial(0) },
            _ => { let (i, l) = (r.next() as u32, r.next() >> r.below(64)>>1); Pair { m: crc_m::Hasher::new_with_initial_len(i, l), n: crc_n::Hasher::new_with_initial_len(i, l) } }
        }
    }
    fn same(&self, log: &str) {
        let (a, b) = (self.m.clone().finalize(), self.n.clone().finalize());
        assert_eq!(a, b, "crc differs after{log}");
        assert_eq!(self.m.finish(), self.n.finish(), "finish differs after{log}");
        assert_eq!(self.m.total_len(), self.n.total_len(), "total_len differs after{log}");
    }
}
fn run(seed: u64, until: Instant, data: &[u8]) -> (u64, u64) {
    let mut r = Rng(seed);
    let (mut seqs, mut steps) = (0u64, 0u64);
    let mut log = String::new();
    while Instant::now() < until {
        for _ in 0..64 {
            log.clear();
            let quiet = r.below(2) == 0; // half the sequences look at the CRC only at the end
            let mut hs = vec![Pair::new(&mut r)];
            for _ in 0..1 + r.below(24) {
                use std::fmt::Write;
                let i = r.below(hs.len());
                match r.below(40) {
                    0 => { log.push_str(" clone"); let c = hs[i].clone(); if hs.len() < 4 { hs.push(c) } else { hs[(i + 1) % 4] = c } }
                    1 => { log.push_str(" reset"); hs[i].m.reset(); hs[i].n.reset(); }
                    2 => { log.push_str(" combine"); let c = hs[r.below(hs.len())].clone(); hs[i].m.combine(&c.m); hs[i].n.combine(&c.n); }
                    3 => { log.push_str(" new"); let p = Pair::new(&mut r); if hs.len() < 4 { hs.push(p) } else { hs[i] = p } }
                    k => {
                        let n = len(&mut r); let at = r.below(data.len() - n + 1); let b = &data[at..at + n];
                        let _ = write!(log, " {i}:{n}@{}", at % 64);
                        if k == 4 { hs[i].m.write(b); hs[i].n.write(b) } else { hs[i].m.update(b); hs[i].n.update(b) }
                        if k == 5 { assert_eq!(crc_m::hash(b), crc_n::hash(b), "hash of {n} at {at}"); }
                    }
                }
                steps += 1;
                if !quiet { hs[i].same(&log) }
            }
            for h in &hs { h.same(&log) }
            seqs += 1;
        }
    }
    (seqs, steps)
}
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let mut r = Rng(a[2] ^ 0x5555);
    let data: Vec<u8> = (0..200_000).map(|_| r.next() as u8).collect();
    let until = Instant::now() + Duration::from_secs(a[0]);
    let t: Vec<_> = (0..a[1]).map(|i| { let d = data.clone(); let s = a[2].wrapping_mul(1000) + i; std::thread::spawn(move || run(s, until, &d)) }).collect();
    let (mut s, mut n) = (0, 0);
    for t in t { let (a, b) = t.join().expect("a sequence differs"); s += a; n += b; }
    println!("{s} sequences, {n} steps, all equal");
}

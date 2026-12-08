//! Tap sets for cancelling whole vector units in a carry-less-multiply fold.
//!
//! A unit of `U` bits at unit index `k` may be dropped and XORed into units `k + d_j` instead
//! when `sum_j x^(-U * d_j) = 1 (mod G)`: the message keeps its remainder. With a period `P` and a
//! set `C` of cancelled residues, every target `k + d_j` of a cancelled unit must itself be kept,
//! so its sources are always the original input (re-read, never modified, no ring buffer).
//!
//! Prints, for each tap count, the sets with the smallest largest distance.

use std::collections::HashMap;

const G: u64 = 0x1_04C1_1DB7;

fn mulmod(a: u32, b: u32) -> u32 {
    let mut r: u64 = 0;
    for i in 0..32 {
        if (b >> i) & 1 == 1 {
            r ^= (a as u64) << i;
        }
    }
    for i in (32..64).rev() {
        if (r >> i) & 1 == 1 {
            r ^= G << (i - 32);
        }
    }
    r as u32
}

fn pow(mut a: u32, mut e: u64) -> u32 {
    let mut r = 1;
    while e > 0 {
        if e & 1 == 1 {
            r = mulmod(r, a);
        }
        a = mulmod(a, a);
        e >>= 1;
    }
    r
}

/// `d` may be a tap: every cancelled residue moves to a kept one.
fn allowed(d: usize, p: usize, c: &[usize]) -> bool {
    c.iter().all(|&r| !c.contains(&((r + d) % p)))
}

fn search(unit_bits: u64, p: usize, c: &[usize], r: usize, dmax: usize, want: usize) {
    let xinv = ((G ^ 1) >> 1) as u32;
    assert_eq!(mulmod(2, xinv), 1, "x * x^-1 = 1");
    let z = pow(xinv, unit_bits);
    let zp: Vec<u32> = (0..=dmax).map(|d| pow(z, d as u64)).collect();
    let ds: Vec<usize> = (1..=dmax).filter(|&d| allowed(d, p, c)).collect();
    println!(
        "== unit {} bytes, period {p}, cancelled {:?}, {r} taps (searched to distance {dmax}, {} candidates)",
        unit_bits / 8,
        c,
        ds.len()
    );
    // Sets are found with their largest element last added: `need` is what the rest must sum to.
    let mut found = 0;
    // Map from XOR of a subset of size `h` to subsets, over elements below the current maximum.
    let h = (r - 1) / 2; // the map holds subsets of size `r - 1 - h` (the larger half)
    let big = r - 1 - h;
    let mut map: HashMap<u32, Vec<Vec<usize>>> = HashMap::new();
    let mut seen: Vec<usize> = Vec::new();
    for &d in &ds {
        let need = 1 ^ zp[d];
        // Enumerate subsets of size `h` of `seen`, look up the complement among size-`big` sets.
        let mut hits: Vec<Vec<usize>> = Vec::new();
        for_each_subset(&seen, h, &mut |s: &[usize]| {
            let v = s.iter().fold(need, |acc, &x| acc ^ zp[x]);
            if let Some(list) = map.get(&v) {
                for t in list {
                    if t.iter().all(|x| !s.contains(x)) {
                        let mut all: Vec<usize> = s.iter().chain(t.iter()).copied().collect();
                        all.push(d);
                        all.sort();
                        all.dedup();
                        if all.len() == r && !hits.contains(&all) {
                            hits.push(all);
                        }
                    }
                }
            }
        });
        for hit in hits {
            let check = hit.iter().fold(0, |acc, &x| acc ^ zp[x]);
            assert_eq!(check, 1);
            println!("taps {:?}  (largest {}, {} KiB back)", hit, d, d as u64 * unit_bits / 8 / 1024);
            found += 1;
        }
        if found >= want {
            return;
        }
        // Add the subsets of size `big` that contain `d`.
        for_each_subset(&seen, big - 1, &mut |s: &[usize]| {
            let mut t: Vec<usize> = s.to_vec();
            t.push(d);
            let v = t.iter().fold(0, |acc, &x| acc ^ zp[x]);
            map.entry(v).or_default().push(t);
        });
        seen.push(d);
    }
    println!("(none up to {dmax})");
}

fn for_each_subset(items: &[usize], k: usize, f: &mut dyn FnMut(&[usize])) {
    fn go(items: &[usize], k: usize, start: usize, cur: &mut Vec<usize>, f: &mut dyn FnMut(&[usize])) {
        if cur.len() == k {
            f(cur);
            return;
        }
        for i in start..items.len() {
            if items.len() - i < k - cur.len() {
                break;
            }
            cur.push(items[i]);
            go(items, k, i + 1, cur, f);
            cur.pop();
        }
    }
    let mut cur = Vec::new();
    go(items, k, 0, &mut cur, f);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let unit: u64 = args.first().map_or(512, |s| s.parse().unwrap());
    let p: usize = args.get(1).map_or(2, |s| s.parse().unwrap());
    let c: Vec<usize> = args
        .get(2)
        .map_or(vec![1], |s| s.split(',').map(|x| x.parse().unwrap()).collect());
    let r: usize = args.get(3).map_or(5, |s| s.parse().unwrap());
    let dmax: usize = args.get(4).map_or(2000, |s| s.parse().unwrap());
    let want: usize = args.get(5).map_or(3, |s| s.parse().unwrap());
    search(unit, p, &c, r, dmax, want);
}

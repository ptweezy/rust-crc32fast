//! Times one `Hasher` fed 64 KiB in pieces, with the crate from master and the crate from the pull
//! request on the same buffer. Prints two rows per cell, `<table> <size> <crate> <ns>`: nanoseconds
//! per `update`.

/// Moves the code after it by `PAD` bytes, as the same loop can take a cycle more or less at
/// another address. `build.sh` builds the program with several.
const PAD: usize = match option_env!("PAD") {
    Some(digits) => {
        let (digits, mut n, mut i) = (digits.as_bytes(), 0, 0);
        while i < digits.len() {
            n = 10 * n + (digits[i] - b'0') as usize;
            i += 1;
        }
        n
    }
    None => 0,
};
core::arch::global_asm!(".text", ".p2align 6", ".space {n}", n = const PAD);

/// Nanoseconds per pass over the buffer, and the CRC.
type Run = (f64, u32);

macro_rules! side {
    ($name:ident, $krate:ident) => {
        mod $name {
            use super::Run;
            use std::hint::black_box;
            use std::time::Instant;

            /// One hasher over `buf` in `size`-byte updates. With `POINTER`, the hasher is behind
            /// a pointer that the compiler can't see through, as in a struct that a caller holds.
            /// A function for each: a pointer taken anywhere in a function keeps the hasher in
            /// memory for all of it.
            #[inline(never)]
            pub fn fixed<const POINTER: bool>(buf: &[u8], size: usize, passes: u64) -> Run {
                let start = Instant::now();
                let mut all = 0u32;
                for _ in 0..passes {
                    let mut hasher = $krate::Hasher::new();
                    let size = black_box(size);
                    if POINTER {
                        let hasher = black_box(&mut hasher);
                        for piece in buf.chunks(size) {
                            hasher.update(piece);
                        }
                    } else {
                        for piece in buf.chunks(size) {
                            hasher.update(piece);
                        }
                    }
                    all ^= hasher.finalize();
                    black_box(&all);
                }
                (start.elapsed().as_nanos() as f64 / passes as f64, all)
            }

            /// One hasher over `buf` with update sizes from `sizes` in turn.
            #[inline(never)]
            pub fn mixed(buf: &[u8], sizes: &[u16], passes: u64) -> Run {
                let start = Instant::now();
                let mut all = 0u32;
                // Carried from pass to pass: sizes that repeat every pass are a pattern that a
                // branch predictor learns.
                let mut next = 0;
                for _ in 0..passes {
                    let mut hasher = $krate::Hasher::new();
                    let mut rest = buf;
                    while !rest.is_empty() {
                        let n = (sizes[next] as usize).min(rest.len());
                        next += 1;
                        if next == sizes.len() {
                            next = 0;
                        }
                        let (piece, after) = rest.split_at(n);
                        hasher.update(piece);
                        rest = after;
                    }
                    all ^= hasher.finalize();
                    black_box(&all);
                }
                (start.elapsed().as_nanos() as f64 / passes as f64, all)
            }
        }
    };
}
side!(master, crc_mst);
side!(branch, crc_fix);

/// The median of seven rounds of about 10 ms each.
fn median(mut run: impl FnMut(u64) -> Run) -> Run {
    const ROUND_NS: f64 = 10e6;
    let mut passes = 1u64;
    let mut first;
    loop {
        first = run(passes);
        if first.0 * passes as f64 >= ROUND_NS / 4.0 || passes > 1 << 40 {
            break;
        }
        passes *= 4;
    }
    let passes = ((ROUND_NS / first.0) as u64).max(1);
    let mut rounds: Vec<f64> = (0..7).map(|_| run(passes).0).collect();
    rounds.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (rounds[3], first.1)
}

fn xorshift(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

/// The CPU features that pick the crate's kernel.
fn features() -> Vec<&'static str> {
    #[allow(unused_mut)]
    let mut found = Vec::new();
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if is_x86_feature_detected!("pclmulqdq") {
            found.push("pclmulqdq");
        }
        if is_x86_feature_detected!("avx2") {
            found.push("avx2");
        }
        if is_x86_feature_detected!("vpclmulqdq") {
            found.push("vpclmulqdq");
        }
        if is_x86_feature_detected!("avx512f") {
            found.push("avx512f");
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("crc") {
            found.push("crc");
        }
        if std::arch::is_aarch64_feature_detected!("aes") {
            found.push("aes");
        }
        if std::arch::is_aarch64_feature_detected!("sha3") {
            found.push("sha3");
        }
    }
    found
}

fn main() {
    const TOTAL: usize = 64 << 10;
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let data: Vec<u8> = (0..TOTAL + 128).map(|_| xorshift(&mut seed) as u8).collect();
    // The buffer starts at a multiple of 64 bytes, whatever the allocator gave.
    let aligned = &data[data.as_ptr().align_offset(64)..];

    eprintln!(
        "machine {} {} features {}",
        std::env::consts::ARCH,
        std::env::consts::OS,
        features().join(",")
    );

    // Updates of one size. `local` has the hasher in a local variable and `pointer` behind a
    // pointer. `shifted` is `local` with the data one byte past a multiple of 8, and `offset16`
    // with it 16 bytes past a multiple of 64: an accumulator ahead of the data moves each wide
    // load back by 16 bytes, so one of the two starts splits those loads across cache lines.
    let all = [1, 8, 16, 24, 32, 48, 64, 100, 128, 256, 512, 1024, 4096, 16384];
    let tables: [(&str, usize, bool, &[usize]); 4] = [
        ("local", 0, false, &all),
        ("pointer", 0, true, &all),
        ("shifted", 1, false, &[16, 32, 48]),
        ("offset16", 16, false, &[256, 512, 1024, 4096, 16384]),
    ];
    for (table, shift, pointer, sizes) in tables {
        let buf = &aligned[shift..shift + TOTAL];
        for &size in sizes {
            let (master, branch) = if pointer {
                (
                    median(|passes| master::fixed::<true>(buf, size, passes)),
                    median(|passes| branch::fixed::<true>(buf, size, passes)),
                )
            } else {
                (
                    median(|passes| master::fixed::<false>(buf, size, passes)),
                    median(|passes| branch::fixed::<false>(buf, size, passes)),
                )
            };
            assert_eq!(master.1, branch.1, "{} {}", table, size);
            let updates = ((TOTAL + size - 1) / size) as f64;
            println!("{table} {size} crc_mst {:.3}", master.0 / updates);
            println!("{table} {size} crc_fix {:.3}", branch.0 / updates);
        }
    }

    // Update sizes drawn uniformly from 1 to twice the mean less one, from more of them than a
    // branch predictor learns.
    let buf = &aligned[..TOTAL];
    for mean in [16usize, 32, 64, 128, 256, 1024] {
        let sizes: Vec<u16> = (0..262_147)
            .map(|_| 1 + (xorshift(&mut seed) % (2 * mean as u64 - 1)) as u16)
            .collect();
        let check = (master::mixed(buf, &sizes, 3).1, branch::mixed(buf, &sizes, 3).1);
        assert_eq!(check.0, check.1, "mixed {}", mean);
        let master = median(|passes| master::mixed(buf, &sizes, passes));
        let branch = median(|passes| branch::mixed(buf, &sizes, passes));
        let updates = (TOTAL / mean) as f64;
        println!("mixed {mean} crc_mst {:.3}", master.0 / updates);
        println!("mixed {mean} crc_fix {:.3}", branch.0 / updates);
    }
}

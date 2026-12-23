use std::{env, process::Command};

fn main() {
    if let Some(minor_version) = minor_rustc_version() {
        // rustc 1.80 stabilized ARM CRC32 intrinsics:
        // https://doc.rust-lang.org/nightly/core/arch/aarch64/fn.__crc32d.html
        if minor_version >= 80 {
            for cfg in [
                "stable_arm_crc32_intrinsics",
                "stable_vpclmulqdq",
                "fold_kernels",
                "dev_profile",
                "opt_level_0",
                "opt_level_1",
                "opt_level_s",
                "opt_level_z",
                "opt_size",
                "vectors_in_registers",
            ] {
                println!("cargo:rustc-check-cfg=cfg({})", cfg);
            }
            println!("cargo:rustc-cfg=stable_arm_crc32_intrinsics");
        }

        // An inlined function is compiled with the program. A dev build often optimizes only the
        // dependencies, so there the functions that the program calls stay in this crate.
        if env::var("PROFILE").as_deref() == Ok("debug") {
            println!("cargo:rustc-cfg=dev_profile");
        }

        let level = opt_level();
        if let "0" | "1" | "s" | "z" = level.as_str() {
            println!("cargo:rustc-cfg=opt_level_{}", level);
        }
        if let "s" | "z" = level.as_str() {
            println!("cargo:rustc-cfg=opt_size");
        }

        // rustc 1.87 made an intrinsic safe to call in a function that enables its target
        // features, and 1.86 let that function be safe. The `fold` kernels are written that way,
        // without `unsafe`, so older toolchains leave them out. So do opt-levels 0 and `z`: the
        // compiler then inlines too little for them to be fast. On Arm, they need little-endian
        // vectors.
        let target = |name: &str| env::var(name).unwrap_or_default();
        let arch = target("CARGO_CFG_TARGET_ARCH");
        let vectors = match arch.as_str() {
            "aarch64" => {
                target("CARGO_CFG_TARGET_ENDIAN") == "little"
                    && target("CARGO_CFG_TARGET_FEATURE")
                        .split(',')
                        .any(|x| x == "neon")
            }
            _ => arch.starts_with("x86"),
        };
        if minor_version >= 87 && level != "0" && level != "z" && vectors {
            println!("cargo:rustc-cfg=fold_kernels");
        }

        // On x86-64, rustc 1.88 to 1.99 pass a 128-bit vector through memory, and on Windows every
        // version does. Two floats go in registers instead. On 32-bit x86, they might go in x87
        // registers, which change a signaling NaN.
        let windows = env::var_os("CARGO_CFG_WINDOWS").is_some();
        if arch != "x86_64" || !windows && !(88..100).contains(&minor_version) {
            println!("cargo:rustc-cfg=vectors_in_registers");
        }

        // rustc 1.89 stabilized the x86 VPCLMULQDQ intrinsics (256-bit AVX2 and 512-bit AVX-512):
        // https://doc.rust-lang.org/core/arch/x86_64/fn._mm256_clmulepi64_epi128.html
        // Gating the wide fold paths on this keeps the crate MSRV unchanged on older toolchains.
        if minor_version >= 89 {
            println!("cargo:rustc-cfg=stable_vpclmulqdq");
        }
    }
}

/// The opt-level that this crate gets. One in `RUSTFLAGS`, where `cargo afl` sets it, overrides the
/// profile's.
fn opt_level() -> String {
    let flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    let mut levels = flags.split('\u{1f}').filter_map(|x| match x {
        "-O" => Some("3"),
        _ => x.split("opt-level=").nth(1),
    });
    match levels.next_back() {
        Some(level) => level.to_string(),
        None => env::var("OPT_LEVEL").unwrap_or_default(),
    }
}

fn minor_rustc_version() -> Option<u32> {
    Command::new(env::var_os("RUSTC")?)
        .arg("--version")
        .output()
        .ok()
        .and_then(|output| {
            std::str::from_utf8(&output.stdout).ok().and_then(|output| {
                output
                    .split('.')
                    .nth(1)
                    .and_then(|minor_version| minor_version.parse().ok())
            })
        })
}

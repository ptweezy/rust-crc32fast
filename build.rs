use std::{env, process::Command};

fn main() {
    if let Some(minor_version) = minor_rustc_version() {
        // rustc 1.80 stabilized ARM CRC32 intrinsics:
        // https://doc.rust-lang.org/nightly/core/arch/aarch64/fn.__crc32d.html
        if minor_version >= 80 {
            println!("cargo:rustc-check-cfg=cfg(stable_arm_crc32_intrinsics)");
            println!("cargo:rustc-check-cfg=cfg(stable_vpclmulqdq)");
            println!("cargo:rustc-check-cfg=cfg(safe_arch_intrinsics)");
            println!("cargo:rustc-check-cfg=cfg(dev_profile)");
            println!("cargo:rustc-check-cfg=cfg(opt_level_0)");
            println!("cargo:rustc-check-cfg=cfg(opt_level_s)");
            println!("cargo:rustc-check-cfg=cfg(opt_level_z)");
            println!("cargo:rustc-check-cfg=cfg(vectors_in_registers)");
            println!("cargo:rustc-cfg=stable_arm_crc32_intrinsics");
        }

        // An inlined function is compiled with the program. A dev build often optimizes only the
        // dependencies, so there the functions that the program calls stay in this crate.
        if env::var("PROFILE").as_deref() == Ok("debug") {
            println!("cargo:rustc-cfg=dev_profile");
        }

        if let Ok(level @ ("0" | "s" | "z")) = env::var("OPT_LEVEL").as_deref() {
            println!("cargo:rustc-cfg=opt_level_{}", level);
        }

        // rustc 1.87 made an intrinsic safe to call in a function that enables its target
        // features, and 1.86 let that function be safe. The kernels that fold into a `Hasher`'s
        // accumulator are written that way, without `unsafe`, so older toolchains leave them out.
        // So do opt-levels 0 and `z`: the compiler then inlines too little for them to be fast.
        let inlines = !matches!(env::var("OPT_LEVEL").as_deref(), Ok("0" | "z"));
        if minor_version >= 87 && inlines {
            println!("cargo:rustc-cfg=safe_arch_intrinsics");
        }

        // On x86-64, rustc 1.88 to 1.99 pass a 128-bit vector through memory, and on Windows every
        // version does. Two floats go in registers instead. On 32-bit x86, they might go in x87
        // registers, which change a signaling NaN.
        let x86_64 = env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64");
        let windows = env::var_os("CARGO_CFG_WINDOWS").is_some();
        if !(x86_64 && (windows || (88..100).contains(&minor_version))) {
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

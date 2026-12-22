fn main() {
    println!("cargo:rerun-if-env-changed=LEAGUE_LIBDEFLATE");
    if let Ok(p) = std::env::var("LEAGUE_LIBDEFLATE") {
        // Full path to the shared library: no dev symlink or header needed.
        println!("cargo:rustc-link-arg={p}");
    }
}

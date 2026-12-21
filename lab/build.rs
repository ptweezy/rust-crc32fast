fn main() {
    let o = std::env::var("OUT_DIR").unwrap();
    println!("cargo:rustc-link-search={}", std::env::var("LAB").unwrap_or(o));
    println!("cargo:rustc-link-lib=static=lab");
}

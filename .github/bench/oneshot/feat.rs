fn main() {
    println!("features: avx {} avx2 {} pclmulqdq {} vpclmulqdq {} sse4.1 {} avx512f {}", is_x86_feature_detected!("avx"),
        is_x86_feature_detected!("avx2"), is_x86_feature_detected!("pclmulqdq"), is_x86_feature_detected!("vpclmulqdq"),
        is_x86_feature_detected!("sse4.1"), is_x86_feature_detected!("avx512f"));
}

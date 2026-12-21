#!/usr/bin/env bash
# From which release does the compiler pass a 128-bit vector in a register?
cat > probe.rs <<'R'
#![crate_type = "lib"]
use std::arch::x86_64::*;
#[inline(never)]
#[target_feature(enable = "sse2")]
pub unsafe fn probe(x: __m128i, y: __m128i) -> __m128i { _mm_xor_si128(x, y) }
R
for v in 87 90 93 95 96 97 98 99 100; do
  rustup toolchain install 1.$v --profile minimal --no-self-update >/dev/null 2>&1 || { echo "1.$v: not there"; continue; }
  rustc +1.$v -O --emit=asm -o probe.s probe.rs 2>/dev/null
  if grep -q '(%r[sd][ix])' probe.s; then echo "1.$v: through memory"; else echo "1.$v: in registers"; fi
done

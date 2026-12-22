#!/usr/bin/env bash
# Lays out the crates to compare under v/. Usage: prepare.sh <master> <pull request>
set -euo pipefail
cd "$(dirname "$0")"
root=$(git rev-parse --show-toplevel)
for x in "mst $1" "new $2" "ctl $1" "alt $2"; do
  set -- $x
  mkdir -p "v/$1"
  git -C "$root" archive -o "$PWD/v/$1.tar" "$2" src build.rs Cargo.toml
  tar -xf "v/$1.tar" -C "v/$1"
  rm "v/$1.tar"
  # Only what the library needs, under a name of its own.
  sed -i.bak -e '/^\[\[bench\]\]/,$d' -e '/^\[dev-dependencies\]/,/^$/d' \
    -e "s/^name = \"crc32fast\"/name = \"crc_$1\"/" "v/$1/Cargo.toml"
done
# `alt` is the pull request with 256-bit vectors in place of 512-bit ones at opt-level 0.
sed -i.bak 's/is_x86_feature_detected!("avx512f")/!cfg!(opt_level_0) \&\& &/' v/alt/src/specialized/pclmulqdq.rs
grep -q 'opt_level_0) && is_x86' v/alt/src/specialized/pclmulqdq.rs

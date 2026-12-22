#!/usr/bin/env bash
# Lays out the crates to compare under v/. Usage: prepare.sh <name>=<rev>...
set -euo pipefail
cd "$(dirname "$0")"
root=$(git rev-parse --show-toplevel)
mkdir v
for x in "$@"; do
  n=${x%%=*} rev=${x#*=}
  mkdir "v/$n"
  # macOS's tar stops before the end of its input, which fails a pipe.
  git -C "$root" archive -o "$PWD/v/$n.tar" "$rev" src build.rs Cargo.toml
  tar -xf "v/$n.tar" -C "v/$n"
  rm "v/$n.tar"
  sed -i.bak -e '/^\[\[bench\]\]/,$d' -e '/^\[dev-dependencies\]/,/^$/d' \
    -e "s/^name = \"crc32fast\"/name = \"crc_$n\"/" "v/$n/Cargo.toml"
done

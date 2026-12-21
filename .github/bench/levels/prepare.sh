#!/usr/bin/env bash
# Lays out the crates to compare under v/. Usage: prepare.sh <name>=<rev>...
set -euo pipefail
cd "$(dirname "$0")"
root=$(git rev-parse --show-toplevel)
mkdir v
for x in "$@"; do
  n=${x%%=*} rev=${x#*=}
  mkdir "v/$n"
  git -C "$root" archive "$rev" src build.rs Cargo.toml | tar -x -C "v/$n"
  sed -i.bak -e '/^\[\[bench\]\]/,$d' -e '/^\[dev-dependencies\]/,/^$/d' \
    -e "s/^name = \"crc32fast\"/name = \"crc_$n\"/" "v/$n/Cargo.toml"
done

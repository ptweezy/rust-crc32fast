#!/bin/bash
# optrun.sh: on a runner: 8 builds with their functions in random orders, then 3 processes of each, every one with the lengths in an order of its own
set -euo pipefail; cd "$(dirname "$0")"
host=$(rustc -vV | sed -n 's/^host: //p'); b="$(rustc --print sysroot)/lib/rustlib/$host/bin/gcc-ld"; lens=$(cat lens.txt)
build() { RUSTFLAGS="${FLAGS:-} -C link-arg=-fuse-ld=lld -C link-arg=-B$b -C link-arg=-Wl,--shuffle-sections=.text*=$1" CARGO_TARGET_DIR=$PWD/t$1 cargo build --profile o3 2>&1 | { grep -E '^error' -A9 || true; }; }
for s in 1 2 3 4; do build $s & done; wait; for s in 5 6 7 8; do build $s & done; wait
for i in 1 2 3; do for s in 1 2 3 4 5 6 7 8; do LENS=$(echo $lens | tr ' ' '\n' | shuf | paste -sd,) t$s/o3/optlab $i | sed "s/^/o3@$s /"; done; done > rot.txt; wc -l rot.txt

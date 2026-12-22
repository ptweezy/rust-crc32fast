#!/usr/bin/env bash
# Each level with its functions in three random orders, eight processes each, in turn.
set -euo pipefail
cd "$(dirname "$0")"
host=$(rustc -vV | sed -n 's/^host: //p'); ld="$(rustc --print sysroot)/lib/rustlib/$host/bin/gcc-ld"
one() { RUSTFLAGS="-C link-arg=-fuse-ld=lld -C link-arg=-B$ld -C link-arg=-Wl,--shuffle-sections=.text*=$2" PAD=0 CARGO_TARGET_DIR=$PWD/t-$1-$2 cargo build --profile "$1" 2>&1 | { grep -E '^error' -A8 || true; }; cp "t-$1-$2/$1/lab" "lab-$1@$2"; }
for s in 1 2 3; do for l in o1 o2 o3 os; do one $l $s & done; wait; done
: > levels.txt
for _ in 1 2 3 4 5 6 7 8; do for b in lab-*; do "./$b" | sed "s/^/${b#lab-} /" >> levels.txt; done; done
# Levels 2 and 3 again with store bypass off, which turns off predictive store forwarding too.
grep -i speculation_store /proc/self/status > ssbd.txt || true
for _ in 1 2 3 4; do for b in lab-o2* lab-o3*; do { python3 ssbd.py "./$b" || true; } | sed "s/^/${b#lab-}-nosb /" >> levels.txt; done; done
wc -l levels.txt

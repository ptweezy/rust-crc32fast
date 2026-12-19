#!/usr/bin/env bash
# Relinks the harness once per seed with its functions in a shuffled order, which moves every loop
# to another address, and keeps the rows of two processes per layout in layouts.txt.
# Usage: layouts.sh <seed>...
set -uo pipefail
command -v ld.lld > /dev/null || sudo apt-get install -y -q lld > /dev/null
: > layouts.txt
for seed in "$@"; do
  cargo rustc --release -- -C link-arg=-fuse-ld=lld -C "link-arg=-Wl,--shuffle-sections=.text*=$seed" 2>&1 |
    { grep -E '^(warning|error)' -A8 || true; }
  nm target/release/hasher-fold-bench | grep -E 'fold_far|calculate_pmull|fold_into' |
    awk -v l="layout$seed" '{ print l, "address", $1, $3 }' >> layouts.txt
  for process in 1 2; do target/release/hasher-fold-bench | sed "s/^/layout$seed /" >> layouts.txt; done
done
grep address layouts.txt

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
  for process in 1 2; do target/release/hasher-fold-bench | sed "s/^/layout$seed /" >> layouts.txt; done
done
awk '$3 == 512 || $3 == 1024 || $3 == 4096 { if ($2 == "local") print }' layouts.txt | sort -k1,1 -k3,3n | head -60

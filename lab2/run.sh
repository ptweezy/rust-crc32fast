#!/usr/bin/env bash
# The program with its functions in eight random orders. On these CPUs, a jump that crosses or ends
# on a 32-byte line is decoded slowly, and the order decides which ones do.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release 2>&1 | { grep -E '^error' -A8 || true; }
nm target/release/lab | awk '$2 ~ /^[tT]$/ {print $3}' | sort -u > syms.txt
for s in 1 2 3 4 5 6 7 8; do
  python3 -c "import random,sys; l=open('syms.txt').read().split(); random.Random($s).shuffle(l); open('order-$s.txt','w').write('\n'.join(l)+'\n')"
  cargo rustc --release -- -C link-arg=-Wl,-order_file,$PWD/order-$s.txt 2>&1 | { grep -E '^(error|warning: linker)' -A8 || true; }
  cp target/release/lab lab-plain@$s
done
for b in lab-*; do nm -n "$b" | grep -E "(crc|fold)_streams_avx$" | head -12 | sed "s/^/$b /"; done > places.txt || true
: > levels.txt
for _ in 1 2 3 4 5 6; do for b in lab-*; do "./$b" | sed "s/^/${b#lab-} /" >> levels.txt; done; done
wc -l levels.txt

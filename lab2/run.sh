#!/usr/bin/env bash
# The program with its functions in four random orders, as compiled, and with no jump across the end
# of a 32-byte line (`jcc`), which Intel's CPUs from Skylake to Comet Lake decode slowly.
set -euo pipefail
cd "$(dirname "$0")"
for f in plain jcc; do
  flags=; [ $f = jcc ] && flags="-C llvm-args=-x86-branches-within-32B-boundaries"
  ( RUSTFLAGS="$flags" CARGO_TARGET_DIR=$PWD/t-$f cargo build --release 2>&1 | { grep -E '^error' -A8 || true; } ) &
done; wait
for f in plain jcc; do
  flags=; [ $f = jcc ] && flags="-C llvm-args=-x86-branches-within-32B-boundaries"
  nm t-$f/release/lab | awk '$2 ~ /^[tT]$/ {print $3}' | sort -u > syms-$f.txt
  for s in 1 2 3 4; do
    python3 -c "import random,sys; l=open('syms-$f.txt').read().split(); random.Random($s).shuffle(l); open('order-$f-$s.txt','w').write('\n'.join(l)+'\n')"
    RUSTFLAGS="$flags" CARGO_TARGET_DIR=$PWD/t-$f cargo rustc --release -- -C link-arg=-Wl,-order_file,$PWD/order-$f-$s.txt 2>&1 | { grep -E '^(error|warning: linker)' -A8 || true; }
    cp t-$f/release/lab lab-$f@$s
  done
done
for b in lab-*; do nm -n "$b" | grep -E "fold9fold_into$|fold_into$" | head -8 | sed "s/^/$b /"; done > places.txt || true
: > levels.txt
for _ in 1 2 3 4 5 6; do for b in lab-*; do "./$b" | sed "s/^/${b#lab-} /" >> levels.txt; done; done
wc -l levels.txt

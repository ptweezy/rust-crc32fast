#!/usr/bin/env bash
# The program at opt-levels 3 and s, each with its functions in <n> random orders. On these CPUs, a
# jump that crosses or ends on a 32-byte line is decoded slowly, and the order decides which ones do.
set -euo pipefail
cd "$(dirname "$0")"
n=${1:-4}; rounds=${2:-5}
order() { case "$(uname)" in Darwin) echo "-Wl,-order_file,$PWD/order-$1.txt" ;; *) echo "-Wl,--shuffle-sections=.text*=$1" ;; esac; }
lld=(); [ "$(uname)" = Darwin ] || lld=(-C link-arg=-fuse-ld=lld -C "link-arg=-B$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/gcc-ld")
build() { # <level>
  export CARGO_PROFILE_RELEASE_OPT_LEVEL=$1 CARGO_TARGET_DIR=$PWD/target-$1
  cargo build --release 2>&1 | { grep -E '^error' -A8 || true; }
  nm "$CARGO_TARGET_DIR/release/lab" | awk '$2 ~ /^[tT]$/ {print $3}' | sort -u > syms-$1.txt
  for s in $(seq 1 "$n"); do
    python3 -c "import random; l=open('syms-$1.txt').read().split(); random.Random('${SEED:-}$1$s').shuffle(l); open('order-$1$s.txt','w').write('\n'.join(l)+'\n')"
    if [ "$(uname)" = Darwin ]; then a=$1$s; else a=${SEED:-}$s; fi
    cargo rustc --release -- ${lld[@]+"${lld[@]}"} -C "link-arg=$(order $a)" 2>&1 | { grep -E '^(error|warning: linker)' -A8 || true; }
    cp "$CARGO_TARGET_DIR/release/lab" "lab-$1@$s"
  done
}
rm -f lab-*
build 3 & build s & wait
: > levels.txt
for _ in $(seq 1 "$rounds"); do for b in lab-*; do "./$b" | sed "s/^/${b#lab-} /" >> levels.txt; done; done
wc -l levels.txt

#!/usr/bin/env bash
# Builds the program at each opt-level, on Linux with all functions in random orders, and runs the
# builds in turn. Each line of levels.txt: <opt-level>[-<rustc>]@<order> <row> <bytes> <crate> <ns>.
set -euo pipefail
cd "$(dirname "$0")"
old=${OLD-1.87.0} orders=1 exe=
[ "$(uname -s)" = Linux ] && orders=$(seq "${ORDERS:-12}")
[ "${RUNNER_OS:-}" = Windows ] && exe=.exe
builds="o0 o1 o2 o3 os oz mix0 dev3 ${old:+o3-$old}"
mkdir -p bin
cargo fetch -q

build() { # <opt-level>[-<rustc>]
  local p=${1%%-*} v= s flags=
  [ "$p" = "$1" ] || v=+${1#*-}
  export CARGO_TARGET_DIR=$PWD/t-$1
  cargo $v build -q --profile "$p"
  for s in $orders; do
    if [ "$orders" != 1 ]; then
      # rustup's own `lld` can shuffle.
      flags="-C link-arg=-fuse-ld=lld -C link-arg=-B$(rustc $v --print sysroot)/lib/rustlib/$(rustc $v -vV | sed -n 's/^host: //p')/bin/gcc-ld"
      flags="$flags -C link-arg=-Wl,--shuffle-sections=.text*=$s -C link-arg=-Wl,--shuffle-sections=.rodata*=$s"
      cargo $v rustc -q --profile "$p" -- $flags
    fi
    cp "$CARGO_TARGET_DIR/$p/levels$exe" "bin/$1@$s$exe"
  done
}
pids=
for b in $builds; do build "$b" & pids="$pids $!"; done
for pid in $pids; do wait "$pid"; done

: > levels.txt
for pass in 0 1 2; do
  for b in $builds; do
    for s in $orders; do
      "bin/$b@$s$exe" $((pass + s)) ${LENGTHS:-1 4 16 64 100 128 144 200 255 256 272 383 512 1000 1024 2047 2048 3000 4096 8192 65536} | sed "s/^/$b@$s /" >> levels.txt
    done
  done
done
wc -l levels.txt

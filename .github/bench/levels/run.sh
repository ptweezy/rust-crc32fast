#!/usr/bin/env bash
# Builds the program for each profile, at opt-level 3 with its code at four places, and runs the
# builds in turn. Each line of levels.txt: <profile>@<pad> <row> <bytes> <crate> <ns>.
set -euo pipefail
cd "$(dirname "$0")"
build() {
  PAD=$2 CARGO_TARGET_DIR=$PWD/t-$1-$2 cargo build --profile "$1" 2>&1 | { grep -E '^(warning|error)' -A8 || true; }
}
for p in o3 o2 o1 os oz dev mix0; do build $p 0; done
for pad in 16 32 48; do build o3 $pad; done
exe=; [ "${RUNNER_OS:-}" = Windows ] && exe=.exe
: > levels.txt
for _ in 1 2 3 4 5 6; do
  for d in t-*; do
    p=${d#t-} pad=${d##*-}; p=${p%-*} dir=$p
    [ "$p" = dev ] && dir=debug
    "$d/$dir/levels$exe" | sed "s/^/$p@$pad /" >> levels.txt
  done
done
wc -l levels.txt

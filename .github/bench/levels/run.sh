#!/usr/bin/env bash
# Builds the program for each compiler and profile, each with its code at several places, and runs
# the builds in turn. Each line of levels.txt: <profile>[-<compiler>]@<pad> <row> <bytes>
# <crate> <ns>.
set -euo pipefail
cd "$(dirname "$0")"
build() { # <name> <profile> <pad> [compiler]
  PAD=$3 CARGO_TARGET_DIR=$PWD/t-$1@$3 cargo ${4:++$4} build --profile "$2" 2>&1 | { grep -E '^(warning|error)' -A8 || true; }
}
older=${OLDER:-1.87.0} # `OLDER`: for a run with what is installed
[ -n "${OLDER:-}" ] || rustup toolchain install $older --profile minimal --no-self-update >/dev/null 2>&1
for pad in 0 16 32 48; do
  for p in o1 o2 o3 os; do build $p $p $pad; done
  case "$(uname -sm)" in
    "Linux aarch64") build oz oz $pad; RUSTFLAGS="-C target-cpu=native" build o3-native o3 $pad ;;
  esac
done
for pad in 0 32; do build o3-1.87 o3 $pad $older; done
exe=; [ "${RUNNER_OS:-}" = Windows ] && exe=.exe
: > levels.txt
for _ in 1 2 3 4 5; do
  for d in t-*; do
    n=${d#t-}; p=${n%@*}; "$d/${p%%-*}/levels$exe" | sed "s/^/$n /" >> levels.txt
  done
done
wc -l levels.txt

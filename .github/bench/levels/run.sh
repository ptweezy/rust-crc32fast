#!/usr/bin/env bash
# Builds the program for each compiler and profile, each with its code at several places, and runs
# the builds in turn. Each line of levels.txt: <profile>[-<compiler>]@<pad> <row> <bytes>
# <crate> <ns>.
set -euo pipefail
cd "$(dirname "$0")"
# On Linux, the functions are linked in a random order for each place: `PAD` moves no crate, as the
# linker drops the padding.
build() { # <name> <profile> <pad> [compiler]
  local flags=${RUSTFLAGS:-}
  if [ "$(uname -s)" = Linux ]; then
    local host; host=$(rustc ${4:++$4} -vV | sed -n 's/^host: //p')
    flags="$flags -C link-arg=-fuse-ld=lld -C link-arg=-B$(rustc ${4:++$4} --print sysroot)/lib/rustlib/$host/bin/gcc-ld -C link-arg=-Wl,--shuffle-sections=.text*=$(($3 / 16 + 1))"
  fi
  RUSTFLAGS="$flags" PAD=$3 CARGO_TARGET_DIR=$PWD/t-$1@$3 cargo ${4:++$4} build --profile "$2" 2>&1 | { grep -E '^(warning|error)' -A8 || true; }
}
older=${OLDER:-1.87.0} # `OLDER`: for a run with what is installed
[ -n "${OLDER:-}" ] || for v in $older 1.86.0 1.80.0; do rustup toolchain install $v --profile minimal --no-self-update >/dev/null 2>&1; done
for pad in 0 16 32; do
  for p in o0 o1 o2 o3 os oz; do build $p $p $pad; done
  case "$(uname -sm)" in
    "Linux aarch64") RUSTFLAGS="-C target-cpu=native" build o3-native o3 $pad ;;
  esac
done
for pad in 0 32; do
  build o3-1.87 o3 $pad $older
  build o3-1.80 o3 $pad 1.80.0
  for p in o1 o3 os oz; do build $p-1.86 $p $pad 1.86.0; done
done
exe=; [ "${RUNNER_OS:-}" = Windows ] && exe=.exe
: > levels.txt
for _ in 1 2 3 4 5; do
  for d in t-*; do
    n=${d#t-}; p=${n%@*}; "$d/${p%%-*}/levels$exe" | sed "s/^/$n /" >> levels.txt
  done
done
wc -l levels.txt

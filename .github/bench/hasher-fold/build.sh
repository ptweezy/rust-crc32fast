#!/bin/bash
# build.sh "<spec>..." "<pad>...": bin/<spec>@<pad>, where a spec is <profile>[+<toolchain>][,native]. SHUFFLE=1: each pad also links all functions and tables in an order of its own
cd "$(dirname "$0")"; mkdir -p bin; export RUSTUP_AUTO_INSTALL=0; C=~/.cargo/bin/cargo; exe=; [ "${RUNNER_OS:-}" = Windows ] && exe=.exe; [ -n "${RUNNER_OS:-}" ] && C=cargo; R=${C%cargo}rustc
one() { s=$1; f=; x=$s; case $x in *,native) f="-C target-cpu=native"; x=${x%,native} ;; esac; p=${x%%+*}; t=; case $x in *+*) t=+${x#*+} ;; esac
  B=; [ -n "${SHUFFLE:-}" ] && [ "$(uname -s)" = Linux ] && B=$($R $t --print sysroot)/lib/rustlib/$($R $t -vV | sed -n 's/^host: //p')/bin/gcc-ld
  for pad in $2; do a=(); [ -n "$B" ] && [ -x "$B/ld.lld" ] && a=(-- -C link-arg=-fuse-ld=lld -C "link-arg=-B$B" -C "link-arg=-Wl,--shuffle-sections=*=$((pad + 1))")
    PAD=$pad RUSTFLAGS="$f" CARGO_TARGET_DIR=$PWD/t/$s $C $t rustc --offline --profile $p "${a[@]}" 2>&1 | grep -E '^error' -A8 | sed "s/^/$s: /"
    if [ -n "${SHUFFLE:-}" ] && [ "$(uname -s)" = Darwin ]; then # link again with this program's functions and tables in another order
      nm -j t/$s/$p/levels | grep -E "crc|levels|[Ll]anon" | python3 -I -c "import sys,random; l=sorted(set(sys.stdin)); random.Random($pad+1).shuffle(l); sys.stdout.writelines(l)" > t/$s/order$pad
      PAD=$pad RUSTFLAGS="$f" CARGO_TARGET_DIR=$PWD/t/$s $C $t rustc --offline --profile $p -- -C "link-arg=-Wl,-order_file,$PWD/t/$s/order$pad" 2>&1 | grep -E '^error' -A8 | sed "s/^/$s: /"; fi
    cp t/$s/$p/levels$exe "bin/$s@$pad$exe"; done; }
n=0; for s in $1; do one $s "$2" & n=$((n+1)); [ $((n % ${JOBS:-4})) = 0 ] && wait; done; wait; ls bin | wc -l

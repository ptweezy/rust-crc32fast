#!/usr/bin/env bash
# run.sh <tag> <level> <layouts> <rounds> <subjects,comma> [lens] [tops]: builds the harness for the trees v/<subject> (subject `mst` is master) in as many random function orders, runs each and writes res/<tag>.txt
set -euo pipefail
cd "$(dirname "$0")"; [ -e v ] || ln -s ../v v; export PATH=$HOME/.cargo/bin:/opt/homebrew/bin:$PATH RUSTUP_AUTO_INSTALL=0
tag=$1 level=$2 n=$3 rounds=$4 subs=${5//,/ } lens=${6:-} tops=${7:-}; d=b/$tag; mkdir -p "$d/src" res; rm -f "$d"/lab-*
{ printf '[package]\nname = "lab"\nversion = "0.0.0"\nedition = "2021"\n[workspace]\n[profile.release]\nincremental = false\n[dependencies]\n'; for s in $subs; do echo "crc_$s = { path = \"v/$s\" }"; done; } > "$d/Cargo.toml"
for s in $subs; do mkdir -p "$d/v/$s"; rsync -ac --delete "v/$s/src/" "$d/v/$s/src/"; cp "v/$s/build.rs" "$d/v/$s/"; sed "s/crc_dev/crc_$s/" dev.toml > "$d/v/$s/Cargo.toml"; done
cp src/main.rs "$d/src/main.rs"; echo "subjects! { $(for s in $subs; do printf 'crc_%s ' "$s"; done)}" > "$d/src/subjects.rs"
cd "$d"; export CARGO_PROFILE_RELEASE_OPT_LEVEL=$level CARGO_TARGET_DIR=$PWD/target
if [ "$(uname)" = Darwin ]; then lld=(); else lld=(-C link-arg=-fuse-ld=lld -C "link-arg=-B$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/gcc-ld"); fi
cargo build --release ${OFFLINE---offline} 2>&1 | { grep -E '^error' -A12 || true; }
nm target/release/lab | awk '$2 ~ /^[tT]$/ {print $3}' | sort -u > syms.txt
for i in $(seq 1 "$n"); do
  if [ "$(uname)" = Darwin ]; then
    python3 -c "import random; l=open('syms.txt').read().split(); random.Random('$i').shuffle(l); open('order-$i.txt','w').write('\n'.join(l)+'\n')"; o="-Wl,-order_file,$PWD/order-$i.txt"
  else o="-Wl,--shuffle-sections=.text*=$i"; fi
  cargo rustc --release ${OFFLINE---offline} -- ${lld[@]+"${lld[@]}"} -C "link-arg=$o" 2>&1 | { grep -E '^(error|warning: linker)' -A8 || true; }
  cp target/release/lab "lab-$i"
done
: > "../../res/$tag.txt"
for r in $(seq 1 "$rounds"); do for i in $(seq 1 "$n"); do ./lab-$i "$lens" "$tops" | sed "s/^/$i /" >> "../../res/$tag.txt"; done; done
wc -l "../../res/$tag.txt"

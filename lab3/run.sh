#!/usr/bin/env bash
# Links one set of object files with the functions in <n> random orders, records where each function
# is, and times each order three times, in turn.
set -euo pipefail
cd "$(dirname "$0")"
n=${1:-400}; host=$(rustc -vV | sed -n 's/^host: //p'); ld="$(rustc --print sysroot)/lib/rustlib/$host/bin/gcc-ld"
cargo rustc --release --bin lab -- -C save-temps --print link-args -C link-arg=-fuse-ld=lld -C "link-arg=-B$ld" > link.txt 2> build.log || { cat build.log; exit 1; }
mkdir -p bins; rm -f bins/*
out=$(grep -oE '"-o" "[^"]*"' link.txt | tail -1)
# The folder of temporary files that the command names is gone, and holds nothing that this program needs.
sed -E 's/"[^"]*\/raw-dylibs"/"."/' link.txt | tail -1 > link.sh
[ -s link.sh ] && [ -n "$out" ]
sym=$(grep -oE '"[^"]*symbols\.o"' link.sh | head -1 | tr -d '"'); [ -f "$sym" ] || sed -i "s#\"$sym\"##" link.sh
one() { sed "s#$2#\"-o\" \"$PWD/bins/l$1\" \"-Wl,--shuffle-sections=.text*=$1\"#" link.sh | bash; }
export -f one
time seq 1 "$n" | xargs -P "$(nproc)" -I{} bash -c "one {} '$out'"
ls bins | wc -l
for i in $(seq 1 "$n"); do nm bins/l$i | grep -iE " t .*(crc_|3lab)" | sed "s/^/$i /"; done > syms.txt
: > levels.txt
time for _ in 1 2; do for i in $(seq 1 "$n"); do for o in old,dev dev,old old,old2 dev,dev2 mst,dev mst,old dev old; do ORDER=$o bins/l$i | sed "s/^/$i:$o /"; done; done; done >> levels.txt
wc -l levels.txt syms.txt

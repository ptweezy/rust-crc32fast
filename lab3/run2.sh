#!/usr/bin/env bash
# As run.sh, for the program's assembly with changes made by hand: <n> orders of each.
set -euo pipefail
cd "$(dirname "$0")"
n=${1:-100}; host=$(rustc -vV | sed -n 's/^host: //p'); ld="$(rustc --print sysroot)/lib/rustlib/$host/bin/gcc-ld"
cargo rustc --release --bin lab -- --emit=asm,link -C save-temps --print link-args -C link-arg=-fuse-ld=lld -C "link-arg=-B$ld" > link.txt 2> build.log || { cat build.log; exit 1; }
mkdir -p bins2 obj; rm -f bins2/* obj/*
python3 mods.py "$(find target -name lab.s | head -1)" obj
out=$(grep -oE '"-o" "[^"]*"' link.txt | tail -1)
sed -E 's/"[^"]*\/raw-dylibs"/"."/' link.txt | tail -1 > link.sh
sym=$(grep -oE '"[^"]*symbols\.o"' link.sh | head -1 | tr -d '"'); [ -f "$sym" ] || sed -i "s#\"$sym\"##" link.sh
main=$(grep -oE '"[^"]*cgu\.0\.rcgu\.o"' link.sh | grep '/lab\.' | head -1); [ -n "$main" ]
for s in obj/*.s; do cc -c -Wa,-mrelax-relocations=no "$s" -o "${s%.s}.o"; done
one() { sed "s#$3#\"-o\" \"$PWD/bins2/$1@$2\" \"-Wl,--shuffle-sections=.text*=$2\"#;s#$4#\"$PWD/obj/$1.o\"#" link.sh | bash; }
export -f one
for s in obj/*.s; do m=$(basename "$s" .s); seq 1 "$n" | xargs -P "$(nproc)" -I{} bash -c "one $m {} '$out' '$main'"; done
ls bins2 | wc -l
for b in bins2/*; do nm "$b" | grep -iE " t .*(crc_dev.*(fold_into|reduce|start_tiny|fold_many)|3lab4mains1_)" | sed "s/^/${b#bins2/} /"; done > syms2.txt
: > levels2.txt
time for _ in 1 2; do for b in bins2/*; do ORDER=dev "$b" | sed "s/^/${b#bins2/} /"; done; done >> levels2.txt
wc -l levels2.txt syms2.txt

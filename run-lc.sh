#!/bin/bash
# run-lc.sh [cpu]: builds where there is a cargo and no binary of its own, checks agreement, runs every mode with the branch, master, the accepted version, the combined branch and the rivals
cd "$(dirname "$0")" || exit 1; export PATH="$HOME/.cargo/bin:$PATH" LD_LIBRARY_PATH=$PWD; mkdir -p out
L=/opt/homebrew/lib/libdeflate.dylib; [ -f $L ] || L=$PWD/dy/libdeflate.dylib
if [ "$(uname)" = Darwin ]; then export LEAGUE_LIBDEFLATE=$L; cp -f $L libdeflate.0.dylib; export DYLD_LIBRARY_PATH=$PWD; cargo build --release --offline --features extra,libdeflate 2>&1 | tail -2; B=./target/release/league; else B=./league; fi
P=${1:+taskset -c $1}; O="--only dev,master,oneshot,extra,crc-fast,zlib-rs,zlib-ng,libdeflate --rounds 7 --batch-ms 1.5"
for r in 1 2; do { Z=1,4,8,9,12,16,17,24,32,33,48,64,80,100,128,200,256,384,512,1024,2048,4096,16384,65536,1048576
  echo "== oneshot"; $P $B oneshot $O --sizes $Z; echo "== chain"; $P $B chain $O --sizes $Z; echo "== stream 65536"; $P $B stream 65536 $O --sizes 1,4,8,16,17,32,64,100,200,256,1024,4096
  for m in 16 32 64 128 256 1024 4096; do echo "== random $m"; $P $B random $m $O; done; } > out/r$r.txt 2>&1; done

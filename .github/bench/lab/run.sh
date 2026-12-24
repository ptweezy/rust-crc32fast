#!/bin/bash
# run.sh: times the short-hasher programs (out-short.txt), then the long-input ones (out-long.txt), each once
cd "$(dirname "$0")"
go() { mkdir -p b; tar -C b -xJf $1.tar.xz; for p in b/l5-*; do echo "# $p"; ./$p; done > out-$1.txt; rm -r b; }
( export ROWS=fed,one,hash,f4 KINDS=0 LENS=64,80,128,192,256,512,1024,2048,2064,3000,4096,4112,8192,8208,16384 TOPS=128,4096,204804095,204808192,409616384 ITEMS=512 ROUNDS=9; go long )
date > out.txt

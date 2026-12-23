#!/bin/bash
# run.sh: times the short-hasher programs (out-short.txt), then the long-input ones (out-long.txt), each once
cd "$(dirname "$0")"
go() { mkdir -p b; tar -C b -xJf $1.tar.xz; for p in b/l5-*; do echo "# $p"; ./$p; done > out-$1.txt; rm -r b; }
( export ROWS=hash,one,f1,f2,f3,f4,f8,two,four,m2,m4 KINDS=0,3 LENS=1,2,3,4,5,8,9,12,16,17,32,48,64,80,100,128,200,256 TOPS=8,16,64,128,1700064,6400256,500016 ITEMS=512 ROUNDS=11; go short )
( export ROWS=fed,one,hash,f4 LENS=300,512,1024,2048,2064,3000,4096,4112,8192,8208,16384,32768 TOPS=4096,204804095,204808192,409616384 ITEMS=512 ROUNDS=9; go long )
date > out.txt

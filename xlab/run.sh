#!/bin/bash
# run.sh: times each prebuilt program once
export LENS=3,5,8,9,16,17,32,64,100,200,256,300,512,1024,2048,3000,4096,8192 TOPS=8,16,64,128,256,1024,4096 ROUNDS=11; cd "$(dirname "$0")"; mkdir -p b; tar -C b -xJf programs.tar.xz; for p in b/l5-*; do echo "# $p"; ROUNDS=${ROUNDS:-15} ./$p; done > out.txt; rm -r b

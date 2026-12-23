#!/bin/bash
# run.sh: times each prebuilt program once
cd "$(dirname "$0")"; export LENS=200,300,512,1024,2048,3000,4096,6000,8192,16000 TOPS=256,1024,4096,16384; mkdir -p b; tar -C b -xJf programs.tar.xz; for p in b/l5-*; do echo "# $p"; ROUNDS=${ROUNDS:-15} ./$p; done > out.txt; rm -r b

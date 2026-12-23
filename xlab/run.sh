#!/bin/bash
# run.sh: times each prebuilt program once
export ROWS=fed,one,hash,f4 LENS=200,1024,2048,2064,3000,4096,4112,8192,8208 TOPS=4096,204804095,204808192 ITEMS=512 ROUNDS=9; if ! grep -q "8370C\|8380\|8375C" /proc/cpuinfo && [ $((RANDOM % 4)) != 0 ]; then echo skipped > "$(dirname "$0")/out.txt"; exit 0; fi; cd "$(dirname "$0")"; mkdir -p b; tar -C b -xJf programs.tar.xz; for p in b/l5-*; do echo "# $p"; ROUNDS=${ROUNDS:-15} ./$p; done > out.txt; rm -r b

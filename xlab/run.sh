#!/bin/bash
# run.sh: times each prebuilt program once
cd "$(dirname "$0")"; mkdir -p b; tar -C b -xJf programs.tar.xz; for p in b/l5-*; do echo "# $p"; ROUNDS=${ROUNDS:-15} ./$p; done > out.txt; rm -r b

#!/bin/bash
# run.sh: times each prebuilt program three times
cd "$(dirname "$0")"; for i in 1 2 3; do for p in l4-*; do echo "# $p $i"; ROUNDS=30 ./$p; done; done > out.txt

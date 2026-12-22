#!/bin/bash
# run.sh <times> [cpu]: every program in bin in turn, into levels.txt
cd "$(dirname "$0")"; : > levels.txt; pin=; [ -n "${2:-}" ] && pin="taskset -c $2"
for i in $(seq $1); do for x in bin/*; do n=${x#bin/}; n=${n%.exe}; $pin $x | sed "s/^/$n /" >> levels.txt; done; done; wc -l levels.txt

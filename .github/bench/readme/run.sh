#!/usr/bin/env bash
# Checks the harness, runs it in N processes (default 7) with the sides' order rotated, saves the raw
# rows to OUT (default raw.txt), and prints each cell's median over the processes, in ns and GB/s.
# Usage: run.sh <binary> [N]
set -euo pipefail
bin=$1; n=${2:-7}; out=${OUT:-raw.txt}
here=$(cd "$(dirname "$0")" && pwd)
"$bin" | grep -E 'cases match|panicked'
: > "$out"
for r in $(seq 1 "$n"); do "$bin" q "$r" >> "$out"; done
awk -f "$here/median.awk" "$out"

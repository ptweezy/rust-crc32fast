#!/usr/bin/env bash
# Runs the harness three times, keeps every row in raw.txt, and prints the best time per cell.
# Usage: run.sh <command...>
set -uo pipefail
: > raw.txt
for process in 1 2 3; do "$@" | tee -a raw.txt > /dev/null || echo "process $process failed"; done
grep -m1 '^machine' raw.txt
awk '
  $1 == "machine" || NF != 4 { next }
  { k = $1 " " $2; if (!(k in m)) { order[++n] = k; m[k] = $3; b[k] = $4 }
    if ($3 < m[k]) m[k] = $3; if ($4 < b[k]) b[k] = $4 }
  END {
    printf "%-8s %6s %10s %10s %7s\n", "table", "size", "master ns", "branch ns", "change"
    for (i = 1; i <= n; i++) { k = order[i]; split(k, p, " ")
      printf "%-8s %6s %10.2f %10.2f %+6.0f%%\n", p[1], p[2], m[k], b[k], 100 * (b[k] / m[k] - 1) }
  }' raw.txt

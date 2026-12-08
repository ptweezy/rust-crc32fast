#!/usr/bin/env bash
# Runs the harness three times and keeps the best time per cell.
# Usage: run.sh <label> <command...>
set -uo pipefail
label=$1; shift
here=$(cd "$(dirname "$0")" && pwd)
echo "=== $label"
"$@" | grep -E 'cases match|panicked|mismatch' || true
for r in 1 2 3; do "$@" q; done | grep -E '^ *[0-9]+ ' | awk -v hdr="$COLUMNS_HDR" -f "$here/best.awk"

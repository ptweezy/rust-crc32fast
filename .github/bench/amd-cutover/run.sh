#!/bin/bash
# Interleaves $ROUNDS rounds of every program, layout and variant into out/<program>/L<layout>/.
set -uo pipefail
names=$(for spec in $VARIANTS; do printf '%s ' "${spec%%=*}"; done)
for r in $ROUNDS; do
  for L in 0 1 2 3; do
    for p in cold random sweep short; do mkdir -p "out/$p/L$L"; done
    for v in $names; do
      for p in cold random sweep short; do
        "$HOME/bin/$v-L$L-$p" > "out/$p/L$L/$r.$v.txt" 2>/dev/null
      done
    done
  done
  echo "round $r done"
done

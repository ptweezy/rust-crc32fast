#!/bin/bash
# Builds every variant in $VARIANTS (name=branch@commit) in four code layouts, as
# $HOME/bin/<name>-L<layout>-<program>, after running its tests.
set -euo pipefail
bench="$GITHUB_WORKSPACE/.github/bench"
layouts=(
  ""
  "-C llvm-args=-align-all-functions=6"
  "-C llvm-args=-align-all-functions=6 -C llvm-args=-align-all-nofallthru-blocks=5"
  "-C llvm-args=-align-all-blocks=4"
)
mkdir -p "$HOME/bin"
for spec in $VARIANTS; do
  name=${spec%%=*}; ref=${spec#*=}; branch=${ref%@*}; sha=${ref#*@}
  git fetch -q origin "$branch"
  git worktree add -q --detach "$RUNNER_TEMP/$name" "$sha"
  echo "== $name ($(git -C "$RUNNER_TEMP/$name" log --oneline -1))"
  (cd "$RUNNER_TEMP/$name" && cargo test --release 2>&1 | grep -E '^test result|FAILED|panicked')
  h="$RUNNER_TEMP/h-$name"
  mkdir -p "$h"
  {
    printf '[package]\nname = "h"\nversion = "0.0.0"\nedition = "2021"\npublish = false\n\n'
    printf '[dependencies]\ncrc32fast = { path = "%s" }\n' "$RUNNER_TEMP/$name"
    for b in cold:amd-cutover/cold.rs random:random.rs sweep:sweep.rs short:short.rs; do
      printf '\n[[bin]]\nname = "%s"\npath = "%s/%s"\n' "${b%%:*}" "$bench" "${b#*:}"
    done
  } > "$h/Cargo.toml"
  for L in 0 1 2 3; do
    CARGO_TARGET_DIR="$RUNNER_TEMP/t-$name-$L" RUSTFLAGS="${layouts[$L]}" \
      cargo build -q --release --manifest-path "$h/Cargo.toml"
    for b in cold random sweep short; do
      cp "$RUNNER_TEMP/t-$name-$L/release/$b" "$HOME/bin/$name-L$L-$b"
    done
  done
done

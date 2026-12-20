#!/usr/bin/env bash
# Lays out the crates to compare under variants/. Usage: prepare.sh <master rev> <pull request rev> <old rev>
set -euo pipefail
cd "$(dirname "$0")"
root=$(git rev-parse --show-toplevel)
mkdir variants

put() { # <name> <rev>
  mkdir "variants/$1"
  git -C "$root" archive "$2" src build.rs Cargo.toml | tar -x -C "variants/$1"
  sed -i.bak -e '/^\[\[bench\]\]/,$d' -e '/^\[dev-dependencies\]/,/^$/d' \
    -e "s/^name = \"crc32fast\"/name = \"crc32fast_$1\"/" "variants/$1/Cargo.toml"
}

force() { # <from> <name>: a copy whose detection never finds VPCLMULQDQ
  cp -r "variants/$1" "variants/$2"
  sed -i.bak -e "s/^name = \"crc32fast_$1\"/name = \"crc32fast_$2\"/" "variants/$2/Cargo.toml"
  sed -i.bak -e 's/is_x86_feature_detected!("vpclmulqdq")/false/g' \
    "variants/$2/src/specialized/pclmulqdq.rs"
  echo "$2: $(grep -c '&& false' "variants/$2/src/specialized/pclmulqdq.rs") checks forced off"
}

copy() { # <from> <name>: the same crate under another name, so that its code lands elsewhere
  cp -r "variants/$1" "variants/$2"
  sed -i.bak -e "s/^name = \"crc32fast_$1\"/name = \"crc32fast_$2\"/" "variants/$2/Cargo.toml"
}

put master "$1"
put pr "$2"
put dev HEAD
force master m128
force dev dev128
copy master mb
copy master mc
copy pr pb
copy dev db
copy dev dc
# od: the version before this one.
put od "$3"
# Arm diagnostics: the stream folds out of line (x1); no 16-stream instance, so no saved registers (x2).
for x in x1 x2; do put $x HEAD; cp "patches/$x-aarch64.rs" "variants/$x/src/specialized/aarch64.rs"; done

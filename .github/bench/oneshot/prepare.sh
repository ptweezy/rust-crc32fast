#!/usr/bin/env bash
# Lays out the crates to compare under variants/. Usage: prepare.sh <master rev> <pull request rev> <old rev>
set -euo pipefail
cd "$(dirname "$0")"
root=$(git rev-parse --show-toplevel)
mkdir variants

put() { # <name> <rev>
  mkdir "variants/$1"
  # macOS's tar stops before the end of its input, which fails a pipe.
  git -C "$root" archive -o "$PWD/variants/$1.tar" "$2" src build.rs Cargo.toml
  tar -xf "variants/$1.tar" -C "variants/$1"
  rm "variants/$1.tar"
  sed -i.bak -e '/^\[\[bench\]\]/,$d' -e '/^\[dev-dependencies\]/,/^$/d' \
    -e "s/^name = \"crc32fast\"/name = \"crc32fast_$1\"/" "variants/$1/Cargo.toml"
}

force() { # <from> <name>: a copy whose detection never finds VPCLMULQDQ
  cp -r "variants/$1" "variants/$2"
  sed -i.bak -e "s/^name = \"crc32fast_$1\"/name = \"crc32fast_$2\"/" "variants/$2/Cargo.toml"
  sed -i.bak -e 's/is_x86_feature_detected!("vpclmulqdq")/false/g' -e 's/has!("vpclmulqdq")/false/g' \
    "variants/$2/src/specialized/pclmulqdq.rs"
  echo "$2: $(grep -c '&& false' "variants/$2/src/specialized/pclmulqdq.rs") checks forced off"
}

copy() { # <from> <name>: the same crate under another name, so that its code lands elsewhere
  cp -r "variants/$1" "variants/$2"
  sed -i.bak -e "s/^name = \"crc32fast_$1\"/name = \"crc32fast_$2\"/" "variants/$2/Cargo.toml"
}

put master "$1"
put dev HEAD
force dev dev128
# Other forms of this version's kernels, as sources: pr is the one before.
for x in extra/*; do
  n=${x#extra/}
  put "$n" HEAD
  rm -r "variants/$n/src"
  cp -r "$x/src" "variants/$n/src"
  [ ! -f "$x/build.rs" ] || cp "$x/build.rs" "variants/$n/build.rs"
done
[ -d variants/pr ] || put pr "$2"
force pr mc
copy master mb
copy master pb
[ -d variants/db ] || copy dev db
[ -d variants/dc ] || copy dev dc
# od: the version before, then with 128-bit vectors only.
[ -d variants/od ] || put od "$3"
force od m128

#!/bin/bash
# ci.sh: builds libdeflate from its release tag and the comparison, then runs every mode twice on one CPU
set -e
cd "$(dirname "$0")"
git clone -q --depth 1 --branch v1.27 https://github.com/ebiggers/libdeflate ld
cmake -S ld -B ldb -DCMAKE_BUILD_TYPE=Release -DLIBDEFLATE_BUILD_GZIP=OFF > cmake.log 2>&1
cmake --build ldb -j4 >> cmake.log 2>&1
cp -L ldb/libdeflate.so.0 .
LEAGUE_LIBDEFLATE=$PWD/libdeflate.so.0 cargo build --release --locked --features extra,zlibng,libdeflate 2>&1 | tail -3
cp target/release/league league
./run-lc.sh 1

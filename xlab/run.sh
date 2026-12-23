#!/bin/bash
# run.sh: builds the lab and runs it three times
cd "$(dirname "$0")" && export PATH=$HOME/.cargo/bin:$PATH RUSTUP_AUTO_INSTALL=0 && cargo build --release ${OFFLINE---offline} 2>&1 | grep -E "^(error|warning: unus)" -A9; for i in 1 2 3; do echo "# run $i"; ./target/release/xlab; done > out.txt

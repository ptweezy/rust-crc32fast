#!/usr/bin/env bash
# Prints the runner's CPU.
case "$(uname -s)" in
  Linux) lscpu | grep -E 'Model name|Architecture|^CPU\(s\)|Vendor ID|L2 cache' ;;
  Darwin) sysctl -n machdep.cpu.brand_string; uname -m; sysctl -n hw.ncpu ;;
  *) powershell -NoProfile -Command "(Get-CimInstance Win32_Processor).Name; \$env:PROCESSOR_ARCHITECTURE" ;;
esac
rustc --version
node --version 2>/dev/null || true

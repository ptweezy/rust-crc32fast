#!/bin/bash
# run.sh: times the prebuilt list loops three times
cd "$(dirname "$0")"; for i in 1 2 3; do echo "# run $i"; ./ll3s; done > out.txt

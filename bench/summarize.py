"""Summarizes `chorba bench` passes: GB/s of crc32fast, and each variant's speedup over it.

Usage: summarize.py <dir of pass TSVs>. Each cell takes the fastest of all passes (each pass
already reports the fastest of its rounds), so one undisturbed round is enough.
"""

import collections
import glob
import os
import sys


def size_name(n):
    return f"{n >> 20} MiB" if n >= 1 << 20 else f"{n >> 10} KiB"


best = collections.defaultdict(dict)
names = []
for path in sorted(glob.glob(os.path.join(sys.argv[1], "*.tsv"))):
    for line in open(path):
        f = line.rstrip("\n").split("\t")
        if len(f) < 4 or f[0] == "size":
            continue
        n, v, ns = int(f[0]), f[1], float(f[2])
        if v not in names:
            names.append(v)
        best[n][v] = min(ns, best[n].get(v, ns))

others = [v for v in names if v != "up"]
print("size      crc32fast  " + " ".join(f"{v:>7}" for v in others))
print("          GB/s       " + " ".join(f"{'x':>7}" for v in others))
for n in sorted(best):
    row = best[n]
    up = row.get("up")
    cells = [f"{up and row[v] and up / row[v]:7.2f}" if v in row and up else f"{'-':>7}" for v in others]
    print(f"{size_name(n):>8}  {n / up:9.1f}  " + " ".join(cells))

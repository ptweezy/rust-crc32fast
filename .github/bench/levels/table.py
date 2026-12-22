"""Prints Markdown tables of levels.txt: ns per call for master -> the pull request, and for how far
apart two copies of master are. Each figure is the mean over the function orders of the best of 3
runs. Usage: table.py [<row>...]"""
import statistics as st
import sys
from collections import defaultdict

runs = defaultdict(lambda: defaultdict(list))
for line in open("levels.txt"):
    build, row, n, crate, ns = line.split()
    level, _, order = build.partition("@")
    runs[row, level, int(n), crate][order].append(float(ns))
ns = {k: st.mean(min(r) for r in v.values()) for k, v in runs.items()}
lengths = sorted({k[2] for k in ns})
levels = list(dict.fromkeys(k[1] for k in ns))


def show(x):
    return f"{x:,.0f}" if x >= 100 else f"{x:.1f}"


for row in sys.argv[1:] or ["new", "update"]:
    print(f"\n`{row}`, ns\n\n| opt-level | " + " | ".join(f"{n:,} B" for n in lengths) + " |")
    print("|---" * (len(lengths) + 1) + "|")
    for level in levels:
        old, new, ctl = ([ns[row, level, n, c] for n in lengths] for c in ("mst", "new", "ctl"))
        print(f"| `{level}` | " + " | ".join(f"{show(a)} → {show(b)}" for a, b in zip(old, new)) + " |")
        print("| two copies of master | " + " | ".join(f"{c / a - 1:+.0%}" for a, c in zip(old, ctl)) + " |")

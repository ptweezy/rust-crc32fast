"""Summarize run.sh output: per size and offset, speedup (master/port) by layout and rep; random lines."""
import collections, re, sys
rows = collections.defaultdict(list)   # (offset, size) -> [(rep, layout, smin, smed, port_gbs, mmin, pmin)]
rnd = collections.defaultdict(list)
rep = layout = None
offset = None
for line in open(sys.argv[1]):
    m = re.match(r"### rep (\d+) layout (\w+)", line)
    if m:
        rep, layout = m.groups(); continue
    m = re.match(r"offset (\d+)", line)
    if m:
        offset = int(m.group(1)); continue
    if line.startswith("random"):
        m = re.search(r"random (\S+)\s.*min master ([\d.]+) port ([\d.]+) \(([\d.]+)x\).*median master ([\d.]+) port ([\d.]+) \(([\d.]+)x\)", line)
        rnd[m.group(1)].append((rep, layout, float(m.group(2)), float(m.group(3)), float(m.group(4)), float(m.group(7))))
        continue
    f = line.split("\t")
    if len(f) == 8 and f[0].isdigit() and layout:
        size = int(f[0])
        rows[(offset, size)].append((rep, layout, float(f[5]), float(f[6]), float(f[7]), float(f[1]), float(f[2])))
print("offset size     master_ns  port_ns   speedup(min) per pass                                range   port GB/s")
for (off, size), v in sorted(rows.items()):
    sp = [x[2] for x in v]
    mn = min(x[5] for x in v); pn = min(x[6] for x in v)
    by = " ".join(f"{x[2]:.3f}" for x in v)
    print(f"{off:6} {size:8} {mn:9.1f} {pn:9.1f}   {by}   {min(sp):.3f}-{max(sp):.3f}  {size/pn:6.1f}")
print()
for k, v in rnd.items():
    sp = [x[4] for x in v]; md = [x[5] for x in v]
    print(f"random {k:14} master {min(x[2] for x in v):8.2f} ns  port {min(x[3] for x in v):8.2f} ns  speedup(min) {min(sp):.3f}-{max(sp):.3f}  (median {min(md):.3f}-{max(md):.3f})")

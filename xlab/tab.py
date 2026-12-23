# tab.py <out.txt>...: cycles per update, a row for each loop and kernel, a column for each length
import sys
from collections import defaultdict
for f in sys.argv[1:]:
    R=defaultdict(dict); L=[]
    for l in open(f):
        w=l.split()
        if len(w)!=4: print(l.strip()); continue
        n,lo,k,v=w; R[(lo,k)][n]=v
        if n not in L: L.append(n)
    print("%-9s"%f.split("/")[-1][:9]+"".join("%8s"%n for n in L))
    for r in R: print("%-9s"%" ".join(r)+"".join("%8s"%R[r].get(n,"") for n in L))

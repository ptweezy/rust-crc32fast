# mods.py <lab.s> <out dir>: copies of the program's assembly with the merged version's loop changed by hand
import re,sys,os
src,out=open(sys.argv[1]).read(),sys.argv[2]
src=re.sub(r"\t\.prefalign\t(\d+).*",r"\t.p2align\t4",src) # GNU as doesn't know it
i=re.search(r"^_RNCNv\w+4mains1_0B3_:",src,re.M).start(); j=src.index("\t.size\t",i); F=src[i:j]
m=re.search(r"\tcmpb\t\$5, %al\n\tjae\t(\.LBB\w+)\n\tcallq\t\*(\S+@GOTPCREL\(%rip\))\n\tjmp\t(\.LBB\w+)\n\t\.p2align\t4\n\1:\n\tcallq\t\*%rbx\n\3:\n",F)
wide=re.search(r"\tmovq\t(\S+fold_into_avx2@GOTPCREL\(%rip\)), %rbx\n",F).group(1)
t,sse,end=m.groups(); old=m.group(0)
head="\tcmpb\t$5, %al\n"
V={
 "same": old,
 # the call through memory, as in most other places
 "mem": old.replace("callq\t*%rbx","callq\t*"+wide),
 # the wide kernel's call falls through, the narrow one's is behind the jump
 "turn": head+"\tjb\t"+t+"\n\tcallq\t*%rbx\n\tjmp\t"+end+"\n\t.p2align\t4\n"+t+":\n\tcallq\t*"+sse+"\n"+end+":\n",
 "turnmem": head+"\tjb\t"+t+"\n\tcallq\t*"+wide+"\n\tjmp\t"+end+"\n\t.p2align\t4\n"+t+":\n\tcallq\t*"+sse+"\n"+end+":\n",
 # the jump's target in the next 64 bytes, or not first in its 16 bytes
 "line": old.replace("\t.p2align\t4\n","\t.p2align\t6\n"),
 "nop": old.replace(t+":\n",t+":\n\tnop\n"),
 # nothing between: the narrow kernel's call is far away
 "through": head+"\tjb\t"+t+"\n\tcallq\t*%rbx\n"+end+":\n",
}
os.makedirs(out,exist_ok=True)
for k,v in V.items():
    G=F.replace(old,v)
    if k=="through": G=G.rstrip("\n")+"\n"+t+":\n\tcallq\t*"+sse+"\n\tjmp\t"+end+"\n"
    open("%s/%s.s"%(out,k),"w").write(src[:i]+G+src[j:])
# without the test of the length before that of the kind
k=re.search(r"\tcmpq\t\$256, %rdx\n\tjae\t\.LBB\w+\n(?=\.LBB\w+:\n\tmovq\t%rdx, %rsi\n\tcmpb\t\$5, %al)",F); assert k
open(out+"/short.s","w").write(src[:i]+F.replace(k.group(0),"",1)+src[j:])
print(sorted(os.listdir(out)))

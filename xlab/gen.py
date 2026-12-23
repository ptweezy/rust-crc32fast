# gen.py: writes src/k.s: the exact kernels of both versions (from the timed binary) with their tables, and loops that call them
import re,subprocess,struct
S="/tmp/claude-1000/s/049942775388/scratchpad/"; B=S+"late/hfin-pb/t-0/release/oneshot-bench"
raw=open(B,"rb").read(); dis=open(S+"fix/dis.txt").read()
# file offset of a virtual address
segs=[]
for l in subprocess.run(["readelf","-lW",B],capture_output=True,text=True).stdout.split("\n"):
    m=re.match(r"\s+LOAD\s+(0x\w+)\s+(0x\w+)\s+0x\w+\s+(0x\w+)",l)
    if m: segs.append(tuple(int(x,16) for x in m.groups()))
def data(v,n):
    for o,a,s in segs:
        if a<=v<a+s: return raw[o+v-a:o+v-a+n]
def fn(name):
    m=re.search(r"^[0-9a-f]+ <[^>]*%s>:\n(.*?)\n\n"%re.escape(name),dis,re.S|re.M); out=[]
    for l in m.group(1).split("\n"):
        a,_,i=l.partition(":\t"); out.append((int(a,16),i.strip()))
    return out
TAB={0x40e00:("TDEV",0x2c00+0x100,256),0xdda0:("TPR",0x400,64),0x47d30:("KPR",0x1520,64),0x49240:("GPR",0x100,64)}
def sym(v):
    for b,(n,s,_) in TAB.items():
        if b<=v<b+s: return "%s+%d"%(n,v-b)
    raise SystemExit("no table for %x"%v)
def body(ins,pre,start=None,end=None,edit=None):
    """the instructions as text, with labels for the jumps inside and `ud2` for those that leave"""
    ins=[(a,i) for a,i in ins if (start is None or a>=start) and (end is None or a<=end)]; at={a for a,_ in ins}; r=[]
    for a,i in ins:
        t=re.search(r"#\s+([0-9a-f]+)",i); i=re.sub(r"\s+#.*","",i); i=re.sub(r"\s+"," ",i)
        if i.startswith("int3"): continue
        m=re.match(r"(j[a-z]+) ([0-9a-f]+)",i)
        if m: v=int(m.group(2),16); i="%s %s"%(m.group(1),"%s_%x"%(pre,v) if v in at else "bad")
        elif "[rip" in i:
            v=int(t.group(1),16); i=re.sub(r"\[rip\+0x[0-9a-f]+\]","[rip+%s]"%sym(v),i)
        i=i.replace("vpclmullqlqdq","VL").replace("vpclmulhqhqdq","VH").replace("pclmullqlqdq","SL").replace("pclmulhqhqdq","SH")
        for k,(op,im) in {"VL":("vpclmulqdq","0"),"VH":("vpclmulqdq","17"),"SL":("pclmulqdq","0"),"SH":("pclmulqdq","17")}.items():
            if i.startswith(k+" "): i=op+i[2:]+", "+im
        r.append("%s_%x: %s"%(pre,a,i))
    return r
k={}
k["kp"]=body(fn("crc32fast_pr11specialized9pclmulqdq4fold14fold_into_avx2"),"kp")
k["kd"]=body(fn("crc32fast_dev11specialized9pclmulqdqNtB4_5State8fold_ymm"),"kd",None,0x970d2)
k["kd16"]=body(fn("crc32fast_dev11specialized9pclmulqdq4fold7fold_16"),"kd16")
out=[".intel_syntax noprefix",".section .rodata"]
for b,(n,s,al) in TAB.items():
    out+=[".balign %d"%al,"%s:"%n]+[".byte "+",".join(map(str,data(b,s)[i:i+32])) for i in range(0,s,32)]
out+=[".text","bad: ud2"]
# x first: the accumulator's multiplies move in front of all others
def text(n): return [x.split(": ",1)[1] for x in k[n]]
L=k["kd"]; i0=next(i for i,x in enumerate(L) if "imul" in x)
def short(lines):
    """the 17 to 64 byte path of kd alone, up to its first ret"""
    e=next(i for i,x in enumerate(lines) if x.endswith(": ret")); return lines[:e+1]
kd=short(L)
def move(lines,pick,before):
    a=[x for x in lines if any(p in x for p in pick)]; r=[x for x in lines if x not in a]
    i=next(i for i,x in enumerate(r) if before in x); return r[:i]+a+r[i:]
def ren(lines,p): return [re.sub(r"\bkd_","%s_"%p,x) for x in lines]
def strip(lines): return [x.split(": ",1)[1] for x in lines]
# kx: x's multiplies first, then their XOR; the rest joins at the end
kx=strip(kd); 
kx=[x for x in kx if x not in ("vpclmulqdq xmm6,xmm0,xmm5, 0","vpxor xmm4,xmm4,xmm6","vpclmulqdq xmm0,xmm0,xmm5, 17","vpxor xmm0,xmm4,xmm0")]
j=next(i for i,x in enumerate(kx) if "0xfc0" in x); key=kx.pop(j)
j=next(i for i,x in enumerate(kx) if "0xfd0" in x)
kx=kx[:j]+[key,"vpclmulqdq xmm6,xmm0,xmm5, 0","vpclmulqdq xmm0,xmm0,xmm5, 17","vpxor xmm0,xmm0,xmm6"]+kx[j:]
j=next(i for i,x in enumerate(kx) if x=="vpxor xmm0,xmm1,xmm0"); kx=kx[:j]+["vpxor xmm1,xmm1,xmm4"]+kx[j:]
kv={"kp":text("kp"),"kd":text("kd"),"kd16":text("kd16"),"kds":strip(kd),"kx":kx}
def emit(name,lines,src=None):
    if src: L=[re.sub(r"\b%s_"%src,name+"_",x) for x in k[src]]
    else: L=["  "+x for x in lines]
    return [".balign 64",".zero PAD%s"%"", "%s:"%name]+L
defs={}
out+=[x for x in emit("kp",None,"kp")]+emit("kd",None,"kd")+emit("kd16",None,"kd16")+emit("kds",[x.replace("jae kd_970d3","jae bad") if x.startswith("j") else x for x in kv["kds"]])+emit("kx",[("jae bad" if x.startswith("jae") else x) for x in kx])
# loops: rdi = first slice, rsi = past the last one, rdx = kernel for more than 16 bytes, rcx = kernel for up to 16, xmm0 = accumulator
SAVE="push rbp; push r15; push r14; push r13; push r12; push rbx; sub rsp,56"; REST="add rsp,56; pop rbx; pop r12; pop r13; pop r14; pop r15; pop rbp; ret"
loops={}
loops["lp"]="""mov rbp,rdi; mov r13,rsi; mov rbx,rdx; mov r15,256; .balign 32; 1: mov rdi,[rbp]; mov rdx,[rbp+8]; add rbp,16; mov rsi,rdx; cmp rdx,r15; jae bad; call rbx; cmp rbp,r13; jne 1b"""
loops["ld"]="""mov r15,rdi; mov rbx,rsi; mov [rsp+8],rdx; mov [rsp+16],rcx; mov r12b,6; mov r14b,6; .balign 32
 jmp 1f; .balign 16
 3: mov rdi,rsi; mov rsi,rax; call [rsp+16]
 4: add r15,16; cmp r15,rbx; je 9f
 1: mov rsi,[r15]; mov rax,[r15+8]; cmp r12b,0xff; je bad; cmp rax,17; jb 3b; movzx edx,r12b; mov rdi,rsi; mov rsi,rax; cmp r12b,4; jbe bad; call [rsp+8]; jmp 4b
 9:"""
loops["ln"]="""mov rbp,rdi; mov r13,rsi; mov rbx,rdx; .balign 32; 1: mov rdi,[rbp]; mov rsi,[rbp+8]; add rbp,16; call rbx; cmp rbp,r13; jne 1b"""
# ld with the likely path falling through: one taken jump less
loops["lf"]="""mov r15,rdi; mov rbx,rsi; mov [rsp+8],rdx; mov [rsp+16],rcx; mov r12b,6; .balign 32
 1: mov rsi,[r15]; mov rax,[r15+8]; cmp r12b,0xff; je bad; cmp rax,17; jb 3f; movzx edx,r12b; mov rdi,rsi; mov rsi,rax; cmp r12b,4; jbe bad; call [rsp+8]
 4: add r15,16; cmp r15,rbx; jne 1b; jmp 9f
 3: mov rdi,rsi; mov rsi,rax; call [rsp+16]; jmp 4b
 9:"""
# ld without the tests of the kind and the length: one kernel for all, with the kind as an argument
loops["lo"]="""mov r15,rdi; mov rbx,rsi; mov [rsp+8],rdx; mov r12b,6; .balign 32
 1: mov rdi,[r15]; mov rsi,[r15+8]; cmp r12b,0xff; je bad; movzx edx,r12b; call [rsp+8]; add r15,16; cmp r15,rbx; jne 1b"""
for n,b in loops.items(): out+=[".balign 64",".globl %s"%n,"%s: %s; %s; %s"%(n,SAVE,b.replace("\n",";").replace(":;",":"),REST)]
for n in ("kp","kd","kd16","kds","kx"): out.append(".globl %s"%n)
t="\n".join(out).replace(".zero PAD","")
open("src/k.s","w").write(t+"\n.att_syntax prefix\n"); print(len(t))
print("\n".join(kx))

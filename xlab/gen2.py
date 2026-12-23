# gen2.py: gen.py's kernels and loops plus the candidates of round 2 -> src/k.s
import re
src=open("gen.py").read().replace('open("src/k.s","w").write(t+"\\n.att_syntax prefix\\n"); print(len(t))\nprint("\\n".join(kx))','')
exec(src)
# the pull requests' fold for 65 to 256 bytes, and the jump to it
k["kpm"]=body(fn("crc32fast_pr11specialized9pclmulqdq4fold14fold_many_avx2"),"kpm")
def jm(l): return l
new=[]
kp2=[re.sub(r"jb bad","jb kpm",x) if "9a638" in x else x for x in k["kp"]]
new+=[".balign 64","kpb:"]+[re.sub(r"\bkp_","kpb_",x) for x in kp2]+[".balign 64","kpm:"]+k["kpm"]
# kxb: ours for 17 to 256 bytes with the accumulator's multiplies first in both ranges
L=strip(k["kd"]); 
lab=[x.split(": ",1)[0] for x in k["kd"]]
cut=next(i for i,x in enumerate(lab) if x=="kd_96eec")
first=[x.replace("jae kd_96eec","jae kxb_96eec") for x in kx]
sec=[(lab[i],L[i]) for i in range(cut,len(L))]
drop={"vmovdqu xmm7,XMMWORD PTR [rax+0x140]","vpclmulqdq xmm8,xmm0,xmm7, 0","vpxor xmm4,xmm8,xmm4","vpclmulqdq xmm0,xmm0,xmm7, 17","vpxor xmm0,xmm4,xmm0"}
seen4=[i for i,(a,x) in enumerate(sec) if x in ("vpxor xmm4,xmm8,xmm4",)]
o=[]
for i,(a,x) in enumerate(sec):
    if x in drop and not (x=="vpxor xmm4,xmm8,xmm4" and i==seen4[0]): 
        o.append((a,"nop")) if False else o.append((a,None)); continue
    o.append((a,x))
    if x=="add rax,0xe80": o+=[(None,"vmovdqu xmm9,XMMWORD PTR [rax+0x140]"),(None,"vpclmulqdq xmm10,xmm0,xmm9, 0"),(None,"vpclmulqdq xmm0,xmm0,xmm9, 17"),(None,"vpxor xmm0,xmm0,xmm10")]
j=max(i for i,(a,x) in enumerate(o) if x=="vpxor xmm0,xmm1,xmm0"); o.insert(j,(None,"vpxor xmm1,xmm1,xmm4"))
sect=[]
for a,x in o:
    if a: sect.append(a.replace("kd_","kxb_")+":")
    if x: sect.append(re.sub(r"\bkd_","kxb_",x))
new+=[".balign 64","kxb:"]+first+sect
# kz: 17 to 64 bytes with the three whole vectors in one of 512 bits
kz="""lea rax,[rsi-0x11]; cmp rax,0x30; jae bad; mov eax,esi; and eax,0xf; imul rax,rax,0x171; sub rax,rsi; lea ecx,[rsi-1]; and ecx,0xf; lea rdx,[rip+TDEV]
vmovdqu xmm5,[rax+rdx+0xfc0]; vpclmulqdq xmm6,xmm0,xmm5,0; vpclmulqdq xmm0,xmm0,xmm5,17; vmovdqu xmm1,[rdi+rsi-0x10]; vpand xmm1,xmm1,[rcx+rdx+0x51]; vpternlogq xmm0,xmm6,xmm1,0x96
add rsi,-16; vmovdqu xmm2,[rdi]; cmp rsi,16; mov r8d,16; cmovb r8,rsi; cmp rsi,32; mov r9d,32; cmovb r9,rsi; vinserti128 ymm2,ymm2,[rdi+r8],1; vinserti32x4 zmm2,zmm2,[rdi+r9],2; vmovdqu64 zmm3,[rax+rdx+0xfd0]
vpclmulqdq zmm4,zmm2,zmm3,17; vpclmulqdq zmm2,zmm2,zmm3,0; vpxorq zmm2,zmm2,zmm4; vextracti64x4 ymm3,zmm2,1; vpxor ymm2,ymm2,ymm3; vextracti128 xmm3,ymm2,1; vpternlogq xmm0,xmm2,xmm3,0x96; vzeroupper; ret"""
# kw: the same with the accumulator in the fourth lane: two multiplies in all
kw="""lea rax,[rsi-0x11]; cmp rax,0x30; jae bad; mov eax,esi; and eax,0xf; imul rax,rax,0x171; sub rax,rsi; lea ecx,[rsi-1]; and ecx,0xf; lea rdx,[rip+TDEV]
vmovdqu xmm1,[rdi+rsi-0x10]; vpand xmm1,xmm1,[rcx+rdx+0x51]
add rsi,-16; cmp rsi,16; mov r8d,16; cmovb r8,rsi; cmp rsi,32; mov r9d,32; cmovb r9,rsi; vmovdqu xmm2,[rdi+r8]; vinserti128 ymm2,ymm2,[rdi+r9],1; vinserti128 ymm0,ymm0,[rdi],1; vinserti64x4 zmm2,zmm0,ymm2,1; vmovdqu64 zmm3,[rax+rdx+0xfc0]
vpclmulqdq zmm4,zmm2,zmm3,17; vpclmulqdq zmm2,zmm2,zmm3,0; vpternlogq zmm2,zmm4,zmm1,0x96; vextracti64x4 ymm3,zmm2,1; vpxor ymm2,ymm2,ymm3; vextracti128 xmm3,ymm2,1; vpxor xmm0,xmm2,xmm3; vzeroupper; ret"""
S16="movabs rax,0x1751997d0; movq xmm1,rax; pclmulqdq xmm1,xmm0,0; pclmulqdq xmm0,[rip+TPR+832],17; movdqu xmm2,[rdi]; pxor xmm1,xmm2; pxor xmm0,xmm1; ret"
V16="movabs rax,0x1751997d0; vmovq xmm1,rax; vpclmulqdq xmm1,xmm0,xmm1,0; vpclmulqdq xmm0,xmm0,[rip+TPR+832],17; vpxor xmm1,xmm1,[rdi]; vpxor xmm0,xmm0,xmm1; ret"
D16="movdqu xmm1,[rdi]; movabs rax,0x1751997d0; movq xmm2,rax; pclmulqdq xmm2,xmm0,0; pxor xmm2,xmm1; pclmulqdq xmm0,[rip+TPR+832],17; pxor xmm0,xmm2; ret"
D16v="vmovdqu xmm1,[rdi]; movabs rax,0x1751997d0; vmovq xmm2,rax; vpclmulqdq xmm2,xmm2,xmm0,0; vpxor xmm2,xmm2,xmm1; vpclmulqdq xmm0,xmm0,[rip+TPR+832],17; vpxor xmm0,xmm0,xmm2; ret"
A="lea rax,[rsi-1]; cmp rax,15; jae 1f; ud2; .zero 140; 1: cmp rsi,16; jne bad; "   # as compiled: the short path in between
T="cmp rsi,16; jne bad; "                                                              # 16 bytes tested first
N="cmp rsi,17; jae bad; test rsi,rsi; je bad; cmp rsi,16; jne bad; "                  # as in the pull requests
KM="movdqa xmm1,[rip+TPR+1008]; pclmulqdq xmm1,xmm0,0; pclmulqdq xmm0,[rip+TPR+832],17; movdqu xmm2,[rdi]; pxor xmm1,xmm2; pxor xmm0,xmm1; ret" # the first key from memory too
cand={"s0":A+D16,"s1":A+D16v,"s2":A+S16,"s3":A+V16,"s4":T+D16,"s5":T+S16,"s6":T+V16,"s7":N+S16,"s8":N+D16,"kz":kz,"kw":kw}
# all lengths in one function: up to 16 bytes behind a jump, or in line
cand["ka"]="cmp rsi,16; jbe 5f; "+";".join(x for x in kx).replace("jae bad","jae bad")+"; 5: jne bad; "+V16
for n,b in cand.items(): new+=[".balign 64","%s: %s"%(n,b.replace("\n","; "))]
loops={}
loops["ldr"]="""mov r15,rdi; mov rbx,rsi; mov rbp,rdx; mov r13,rcx; mov r12b,6; .balign 32
 jmp 1f; .balign 16
 3: mov rdi,rsi; mov rsi,rax; call r13
 4: add r15,16; cmp r15,rbx; je 9f
 1: mov rsi,[r15]; mov rax,[r15+8]; cmp r12b,0xff; je bad; cmp rax,17; jb 3b; movzx edx,r12b; mov rdi,rsi; mov rsi,rax; cmp r12b,4; jbe bad; call rbp; jmp 4b
 9:"""
loops["lfp"]="""mov r15,rdi; mov rbx,rsi; mov rbp,rdx; .balign 32
 1: mov rdi,[r15]; mov rsi,[r15+8]; test rbp,rbp; je bad; call rbp; add r15,16; cmp r15,rbx; jne 1b"""
loops["lfm"]="""mov r15,rdi; mov rbx,rsi; mov [rsp+8],rdx; .balign 32
 1: mov rdi,[r15]; mov rsi,[r15+8]; cmp qword ptr [rsp+8],0; je bad; call [rsp+8]; add r15,16; cmp r15,rbx; jne 1b"""
for n,b in loops.items(): new+=[".balign 64",".globl %s"%n,"%s: %s; %s; %s"%(n,SAVE,b.replace("\n",";").replace(":;",":"),REST)]
names=["kpb","kpm","kxb"]+list(cand); new+=[".globl %s"%n for n in names]
t=t+"\n"+"\n".join(new); open("src/k.s","w").write(t+"\n.att_syntax prefix\n"); print(len(t),names)

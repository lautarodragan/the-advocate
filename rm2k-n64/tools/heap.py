"""heap.py <elf> <ram dump>: the C library's memory, block by block, and its lists of free ones; says what does not agree."""
import os,struct,subprocess,sys
elf,ram=sys.argv[1:3]; R=open(ram,'rb').read(); M=len(R)-1; H=os.environ['N64_INST']+'/bin/mips64-elf-'
sy={l.split()[2]:int(l.split()[0],16)&0xffffffff for l in subprocess.run([H+'nm',elf],capture_output=True,text=True).stdout.split('\n') if len(l.split())==3}
w=lambda a: struct.unpack('>I',R[a&M:(a&M)+4])[0]
av=sy['__malloc_av_']; top=w(av+8); base=w(sy['__malloc_sbrk_base']); print('base %08x top %08x of %d'%(base,top,w(top+4)&~3)); B={}; c=base; L=[]
while c<top:
    n=w(c+4)&~3
    if n<16 or n&7: print('BROKEN block at %08x size %x'%(c,n)); break
    used=w(c+n+4)&1; B[c]=(n,used); L.append(c)
    if not used and w(c+n)!=n: print('free block %08x of %d: the size at its end says %d'%(c,n,w(c+n)))
    c+=n
if c!=top: print('the walk ends at %08x, not at the top'%c)
listed=set()
for i in range(1,128):
    b=av+8*i; p=w(b+12); k=0; prev=b
    if i==1: continue
    while p!=b and k<5000:
        if p not in B: print('list %d: %08x, after %08x, is no block'%(i,p,prev)); break
        if B[p][1]: print('list %d: %08x of %d is in use'%(i,p,B[p][0]))
        if w(p+8)!=prev: print('list %d: %08x points forward to %08x, not %08x'%(i,p,w(p+8),prev))
        listed.add(p); prev=p; p=w(p+12); k+=1
f=[c for c in L if not B[c][1]]; print(len(L),'blocks',len(f),'free',len(set(f)-listed),'free and in no list:',['%08x of %d'%(c,B[c][0]) for c in f if c not in listed][:6])
if len(sys.argv)>3:
    a=int(sys.argv[3],16)
    for i,c in enumerate(L):
        if c<=a<c+B[c][0]:
            for q in L[max(0,i-3):i+4]: print('  %08x of %d %s: %s'%(q,B[q][0],'used' if B[q][1] else 'free',R[(q+8)&M:((q+8)&M)+32].hex(' ',4)))

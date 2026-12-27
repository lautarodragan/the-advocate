"""frees.py <elf> <log>: every block asked for and given back, from N64_BREAK's lines; says what is given back twice."""
import os,re,subprocess,sys
elf,log=sys.argv[1:3]; H=os.environ['N64_INST']+'/bin/mips64-elf-'
nm=[(int(l.split()[0],16)&0xffffffff,l.split()[2]) for l in subprocess.run([H+'nm',elf],capture_output=True,text=True).stdout.split('\n') if len(l.split())==3]; at={a:n for a,n in nm}
def where(a): return subprocess.run([H+'addr2line','-fpe',elf,'0x%x'%a],capture_output=True,text=True).stdout.strip()[:110]
gone={}; stop=''; n=0
for i,l in enumerate(open(log,errors='replace')):
    if l.startswith('stop '): stop=l.split(' heap')[0]
    m=re.match(r'BREAK (\w+) a0 (\w+) a1 (\w+) a2 (\w+) v0 (\w+) ra (\w+)',l)
    if not m: continue
    b,a0,a1,a2,v0,ra=(int(x,16) for x in m.groups()); f=at.get(b)
    if f=='_free_r' and a1:
        n+=1; p=a1&0x1fffffff
        if p in gone: print('TWICE %08x: now by %s, after %s; before by %s, after %s'%(a1,where(ra),stop,where(gone[p][0]),gone[p][1]))
        gone[p]=(ra,stop)
    elif f is None: gone.pop(v0&0x1fffffff,None)       # a return: that block is somebody's again
print(n,'given back')

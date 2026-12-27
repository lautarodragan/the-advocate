"""fit_recordings.py <work> <fs>: a game's recorded songs and movies' sounds, in what is left of the cartridge once everything else is in.

As good as they fit: the mixer plays 32,000 samples a second, and more than
that is not heard. If they do not fit at 22,050, the movies go out before any
song is made worse; and then the longest songs, one by one. What goes out is
said. NNN.rec: "REC1", samples a second, sides, how many; and WAV's blocks of
IMA ADPCM, src/record.c's."""
import sys,os,json,struct,subprocess,hashlib
from concurrent.futures import ThreadPoolExecutor
WORK,OUT=[a.rstrip('/')+'/' for a in sys.argv[1:3]]; J=json.load(open(WORK+'files.json')); R=J['recorded']
CARTRIDGE=64<<20; ENGINE=3<<20                       # what the ROM is besides its files, with room to spare; build.sh looks at the whole
probe=lambda p: json.loads(subprocess.run(['ffprobe','-v','error','-of','json','-show_streams','-show_format',p],check=True,capture_output=True,text=True).stdout)
def about(p):
    d=probe(p); s=next(s for s in d['streams'] if s['codec_type']=='audio'); return float(s.get('duration') or d['format']['duration']),min(2,int(s['channels'])),int(s['sample_rate'])
A={p:about(p) for p,_,_ in R}; size=lambda p,rate: int(A[p][0]*min(rate,A[p][2])*A[p][1]/2*1024/1016)+2048
files=lambda pre='': sum(os.path.getsize(OUT+f) for f in os.listdir(OUT) if f.startswith(pre))
def left(): return CARTRIDGE-ENGINE-files()
def best(L,rates): return next((r for r in rates if sum(size(p,r) for p,_,_ in L)<=left()),None)
L=list(R); rate=best(L,(32000,24000,22050))
if rate is None and any(f.startswith('movie') for f in os.listdir(OUT)):
    print('  the movies are LEFT OUT: %.1f MB, and the songs come first'%(files('movie')/1e6)); [os.remove(OUT+f) for f in os.listdir(OUT) if f.startswith('movie')]; L=[x for x in L if not x[2]]; rate=best(L,(32000,24000,22050))
while rate is None: x=max(L,key=lambda x: A[x[0]][0]); L.remove(x); print('  the song %s is LEFT OUT: %d s, and there is no room'%(os.path.basename(x[0]),A[x[0]][0])); rate=best(L,(22050,))
def make(x):
    p,name,_=x; r=min(rate,A[p][2]); c=A[p][1]; w=WORK+'snd/%s.rec'%hashlib.sha1((p+str(os.path.getmtime(p))+'%d %d'%(r,c)).encode()).hexdigest()[:16]
    if not os.path.exists(w):
        t=w+'.wav'; subprocess.run(['ffmpeg','-v','error','-y','-i',p,'-vn','-ar',str(r),'-ac',str(c),'-c:a','adpcm_ima_wav','-block_size','1024','-trellis','3',t],check=True); b=open(t,'rb').read(); i=12; n=0
        while i<len(b):
            k,z=b[i:i+4],struct.unpack('<I',b[i+4:i+8])[0]
            if k==b'fact': n=struct.unpack('<I',b[i+8:i+12])[0]
            if k==b'data': d=b[i+8:i+8+z]
            i+=8+z+(z&1)
        per=(1024-4*c)*2//c+1; d=d[:len(d)//1024*1024]; n=min(n or len(d)//1024*per,len(d)//1024*per); open(w+'.part','wb').write(struct.pack('>4sIII',b'REC1',r,c,n)+d); os.rename(w+'.part',w); os.remove(t)
    open(OUT+name+'.rec','wb').write(open(w,'rb').read())
list(ThreadPoolExecutor(8).map(make,L))
if R: print(len(L),'recordings at %d, %.0f s; %.1f MB in all'%(rate,sum(A[p][0] for p,_,_ in L),files()/1e6))

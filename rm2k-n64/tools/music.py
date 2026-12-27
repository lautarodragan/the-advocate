"""music.py <files.json> <soundfont.sf2> <out>: a SoundFont's instruments as the
console plays them, and each MIDI as a list of what happens and when.

bank.bin: u32 where the 256 programs are (0 to 127, then the drum kits), each
u16 first zone and u16 how many; u32 the zones; u32 the samples. samples.raw:
the sound itself, 16 bits, big-endian. songNNN.bin: u32 events, u32 where it
goes back to, u32 its length in ms, 0; and 8 bytes an event: ms, what, channel, a, b."""
import sys,struct,json,math,os
import numpy as np
files,sf,OUT=json.load(open(sys.argv[1])),open(sys.argv[2],'rb').read(),sys.argv[3].rstrip('/')+'/'
def chunks(b):
    i=0
    while i+8<=len(b): n=struct.unpack('<I',b[i+4:i+8])[0]; yield b[i:i+4].decode('latin1'),b[i+8:i+8+n]; i+=8+n+(n&1)
C={}
for k,b in chunks(sf[12:]):
    if k=='LIST': C.update({kk:bb for kk,bb in chunks(b[4:])})
rows=lambda k,f: [struct.unpack(f,C[k][i:i+struct.calcsize(f)]) for i in range(0,len(C[k]),struct.calcsize(f))]
phdr,pbag,pgen,inst,ibag,igen,shdr=rows('phdr','<20sHHHIII'),rows('pbag','<HH'),rows('pgen','<HH'),rows('inst','<20sH'),rows('ibag','<HH'),rows('igen','<HH'),rows('shdr','<20sIIIIIBbHH')
signed=lambda v: v-65536 if v>32767 else v
def zones(bags,gens,a,b,last):
    """A preset's or an instrument's zones: its generators, over its global ones."""
    base={}; out=[]
    for k,z in enumerate(range(a,b)):
        g=dict(gens[bags[z][0]:bags[z+1][0]])
        if last not in g:
            if k==0: base=g
            continue
        out.append({**base,**g})
    return out
ms=lambda tc: 0 if tc<=-12000 else 1000*2**(tc/1200)
def midi(path):
    b=open(path,'rb').read(); i=b.find(b'MThd'); n,div=struct.unpack('>HH',b[i+10:i+14]); i+=8+struct.unpack('>I',b[i+4:i+8])[0]; ev=[]
    for tr in range(n):
        if b[i:i+4]!=b'MTrk': break
        end=i+8+struct.unpack('>I',b[i+4:i+8])[0]; i+=8; t=0; st=0
        def var():
            nonlocal i
            v=0
            while True:
                x=b[i]; i+=1; v=v<<7|x&127
                if not x&128: return v if v<1<<31 else 0        # some editor wrote a time below nothing, in 32 bits
        try:
            while i<end:
                t+=var(); x=b[i]
                if x&128: st=x; i+=1
                else: x=st
                if x==0xff:
                    k=b[i]; i+=1; l=var(); d=b[i:i+l]; i+=l
                    if k==0x51 and l==3: ev.append((t,0,0,int.from_bytes(d,'big'),0))
                    if k==0x2f: ev.append((t,1,0,0,0)); break
                elif x in(0xf0,0xf7): i+=var()
                else:
                    k=x>>4; a=b[i]; i+=1; c=0
                    if k not in(12,13): c=b[i]; i+=1
                    ev.append((t,k,x&15,a,c))
        except IndexError: pass
        i=end
    ev.sort(key=lambda e: (e[0],{0:0,1:9,8:2,11:3,12:4,14:5,9:6}.get(e[1],7))); tempo=500000; now=0.; was=0; out=[]; back=0; length=0
    for t,k,ch,a,c in ev:
        now+=(t-was)*tempo/div/1000 if not div&0x8000 else (t-was)*1000/((256-(div>>8))*(div&255)); was=t
        if k==0: tempo=a; continue
        length=max(length,now)
        if k==1: continue
        if k==9 and c==0: k=8
        if k==11 and a==111: back=len(out); continue
        if k==11 and a not in(0,1,6,7,10,11,38,64,100,101,120,121,123): continue
        if k in(10,13): continue
        if k==14: a,c=c,a                            # the high part first
        out.append((int(now),k,ch,a,c))
    return out,back,int(length)
# What the songs play, and only that is packed: each channel's instruments, the tenth's kits, and the two a song that asks for none has.
SONGS={}; WANT={0,128}
for k,f in enumerate(files['songs']):
    if not f.lower().endswith(('.mid','.midi')): continue
    try: SONGS[k]=midi(f)
    except Exception as e: print('  cannot read',f,e); continue
    WANT|={a+(128 if ch==9 else 0) for t,q,ch,a,c in SONGS[k][0] if q==12}
used={}; Z=[]; table=[(0,0)]*256; S=[]; raw=bytearray(); smpl=np.frombuffer(C['smpl'],'<i2')
def halve(x,p,loop):
    """A sample at half its rate, its loop from `p` on whole: played twice over if it has to be, it stays in tune."""
    x=x.astype(float); k=np.sinc((np.arange(-16,17))/2)*np.hamming(33); k/=k.sum()
    if loop:
        l=len(x)-p; tail=x[p:]; x=np.concatenate([x[:p+p%2],np.resize(np.roll(tail,-(p%2)),2*l*(1+15//l))]) if p%2 else np.concatenate([x[:p],np.resize(tail,2*l*(1+15//l))])
        p+=p%2; m=len(x)-p; y=np.concatenate([x,np.resize(x[p:],16)]); y=np.convolve(np.concatenate([np.zeros(16),y]),k,'valid')[:len(x)]; return np.clip(np.round(y[::2]),-32768,32767),m//2
    y=np.convolve(np.pad(x,16),k,'valid'); return np.clip(np.round(y[::2]),-32768,32767),0
def sample(n,start,end,ls,le,loop,half=0):
    key=(n,start,end,ls,le,loop,half)
    if key not in used:
        used[key]=len(S); e=le if loop else end; at=len(raw); x=smpl[start:e]; l=le-ls if loop else 0
        for _ in range(half): x,l=halve(x,len(x)-l,bool(l))
        raw.extend(x.astype('>i2').tobytes()); raw.extend(bytes(-len(raw)%8)); S.append((at,len(x),l,shdr[n][5]>>half))
    return used[key]
for p in range(len(phdr)-1):
    name,prog,bank,bag=phdr[p][:4]
    if bank not in(0,128) or prog>127 or prog+(128 if bank==128 else 0) not in WANT: continue
    first=len(Z)
    for pz in zones(pbag,pgen,bag,phdr[p+1][3],41):
        i=pz[41]
        for z in zones(ibag,igen,inst[i][1],inst[i+1][1],53):
            n=z[53]; h=shdr[n]; add=lambda g,d=0: signed(z.get(g,d&65535))+signed(pz.get(g,0))
            kr=z.get(43,0x7f00); vr=z.get(44,0x7f00); pk=pz.get(43,0x7f00); pv=pz.get(44,0x7f00)
            lo,hi=max(kr&255,pk&255),min(kr>>8,pk>>8); vl,vh=max(vr&255,pv&255),min(vr>>8,pv>>8)
            if lo>hi or vl>vh: continue
            start=h[1]+signed(z.get(0,0))+32768*signed(z.get(4,0)); end=h[2]+signed(z.get(1,0))+32768*signed(z.get(12,0)); ls=h[3]+signed(z.get(2,0))+32768*signed(z.get(45,0)); le=h[4]+signed(z.get(3,0))+32768*signed(z.get(50,0))
            loop=z.get(54,0)&1 and le-ls>8; root=signed(z.get(58,65535)); root=h[6] if root<0 else root
            tune=add(51)*100+add(52)+h[7]; scale=z.get(56,100)+signed(pz.get(56,0))
            rel=ms(add(38,-12000)); most=lambda q: h[5]*2**(((q*100-(root*100-tune))*scale/100+200)/1200)   # and a whole tone more, for a bend
            need=lambda q: next(j for j in range(6) if most(q)/2**j<=48000 or j==5); cut=[]
            for q in range(lo,hi+1):
                if cut and cut[-1][2]==need(q): cut[-1][1]=q
                else: cut.append([q,q,need(q)])
            for a,b,half in cut:
                Z.append(struct.pack('>4BHhhBBHhHHHHHH',a,b,vl,vh,sample(n,start,end,ls,le,loop,half),root*100-tune,add(48),min(255,z.get(57,0)),128 if z.get(54,0)&3==1 else 0,max(0,min(1000,500+add(17))),scale,min(65535,int(ms(add(33,-12000))+ms(add(34,-12000)))),min(65535,int(ms(add(35,-12000)))),min(65535,int(ms(add(36,-12000)))),max(0,min(1440,add(37))),min(65535,int(rel)),0))
    if len(Z)>first: table[prog+(128 if bank==128 else 0)]=(first,len(Z)-first)
size=struct.calcsize('>4BHhhBBHhHHHHHH'); assert size==28,size
t=b''.join(struct.pack('>HH',*x) for x in table); z=b''.join(Z); s=b''.join(struct.pack('>IIII',*x) for x in S)
open(OUT+'bank.bin','wb').write(struct.pack('>IIII',16,16+len(t),16+len(t)+len(z),len(S))+t+z+s); open(OUT+'samples.raw','wb').write(raw)
print(len(Z),'zones',len(S),'samples %.1f MB'%(len(raw)/1e6))

total=0
for k,(ev,back,length) in SONGS.items():
    d=struct.pack('>IIII',len(ev),back,length,ev[back][0] if ev and back<len(ev) else 0)+b''.join(struct.pack('>I4B',t,q<<4|ch,a,c,0) for t,q,ch,a,c in ev); open(OUT+'song%03d.bin'%k,'wb').write(d); total+=len(d)
print(len(SONGS),'songs of MIDI %.1f MB'%(total/1e6))

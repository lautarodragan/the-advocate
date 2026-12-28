"""pack.py <project: the folder of its advocate.toml> <out: the ROM's file system> <work dir> [images' other folders…]
A dump of an RPG Maker 2000 game, as Ditto writes it, into what the console
reads: big-endian, in place, with offsets from the start of each file. The
event commands go with RM2k's own numbers and parameters."""
import sys,os,re,json,struct,subprocess,collections,hashlib,tomllib
import numpy as np
from PIL import Image
ROOT,OUT,WORK=[a.rstrip('/')+'/' for a in sys.argv[1:4]]; D=os.environ.get('GAME_DATA',ROOT+'data').rstrip('/')+'/'; PROJECT=tomllib.load(open(ROOT+'advocate.toml','rb')); N64=tomllib.load(open(ROOT+'n64.toml','rb')) if os.path.exists(ROOT+'n64.toml') else {}; MORE=[a.rstrip('/')+'/' for a in sys.argv[4:]]
HERE=os.path.dirname(os.path.abspath(__file__)); REPO=HERE+'/../../'; os.makedirs(OUT,exist_ok=True); os.makedirs(WORK,exist_ok=True)
J=lambda f: json.load(open(D+f))
# RM2k's numbers, by the names Ditto gives them: from its schema, not from memory.
src=open(REPO+'rm2k/ditto/src/schema/description.rs').read(); ENUM={}
for name,body in re.findall(r'\("(\w+)", &\[\n((?:\s*\("[^"]*", -?\d+\),\n)+)\s*\]\)',src): ENUM[name]={k:int(v) for k,v in re.findall(r'\("([^"]*)", (-?\d+)\)',body)}
CODE=next(v for v in ENUM.values() if 'ShowMessage_2' in v); MOVE=ENUM['MoveCommandCode']; TRIG=ENUM['EventPageTrigger']; ANIM=ENUM['EventPageAnimType']; MTYPE=ENUM['EventPageMoveType']; CMP=ENUM['EventPageConditionComparison']
LAYER={'below':0,'same':1,'above':2}; DIR={'up':0,'right':1,'down':2,'left':3}; PAT={'left':0,'middle':1,'right':2,'middle2':3}
SPEED={k:v for v in ENUM.values() if 'fourfold' in v for k,v in v.items()}
said=collections.Counter()
def warn(k): said[k]+=1
def image_path(folder,name):
    if not name: return None
    for d in [D]+MORE:
        p=d+folder
        if not os.path.isdir(p): continue
        for f in os.listdir(p):
            if os.path.splitext(f)[0].lower()==name.lower(): return p+'/'+f
    warn('no image %s/%s'%(folder,name)); return None
def img(w,h,pal,pix,out):
    s=(w+7)//8*8; a=np.zeros((h,s),'u1'); a[:,:w]=np.frombuffer(bytes(pix),'u1').reshape(h,w)
    open(OUT+out,'wb').write(struct.pack('>HHHHII',w,h,s,0,0,0)+(bytes(pal)+bytes(768))[:768]+a.tobytes())
def turned(pal,degrees):
    """A palette with its hue turned, as RM2k does with a monster's: EasyRPG's integers (bitmap_hslrgb.h), whose divisions cut towards zero."""
    by=int(degrees/60*256); by=by+(-by+0x5ff)//0x600*0x600 if by<0 else by-by//0x600*0x600 if by>0x600 else by; out=[]
    cut=lambda a,b: (abs(a)//b)*(1 if a>=0 else -1)
    for i in range(0,len(pal),3):
        r,g,b=pal[i:i+3]
        if r>g: c,n,at,l2=((r-g,g-b,0x600,r+g) if g<b else (r-b,g-b,0,r+b)) if r>b else (b-g,r-g,0x400,b+g)
        elif r<b: c,n,at,l2=(g-r,b-r,0x200,g+r) if g>b else (b-r,r-g,0x400,b+r)
        else: c,n,at,l2=g-b,b-r,0x200,g+b
        h=0 if c==0 else cut(256*n,c)+at; s=0 if l2==0 else 256*c//(0x1ff-l2 if l2>255 else l2); l=l2//2
        h+=by; h-=0x600 if h>=0x600 else 0; s=min(s,255); l2=2*l; c=s*(0x1ff-l2 if l2>255 else l2)//256; m=(l2-c)//2; h0=h&255; h1=255-h0; k=h>>8
        if 0<=k<6: r,g,b=[(m+c,m+h0*c//256,m),(m+h1*c//256,m+c,m),(m,m+c,m+h0*c//256),(m,m+h1*c//256,m+c),(m+h0*c//256,m,m+c),(m+c,m,m+h1*c//256)][k]
        out+=[r&255,g&255,b&255]
    return out
class Images:
    """A folder's images, each once, by number."""
    def __init__(s,folder,kind): s.folder,s.kind,s.at=folder,kind,{}
    def __call__(s,name,hue=0):
        k=(name or '').lower(); k=(k,hue) if hue else k
        if k not in s.at:
            p=image_path(s.folder,name)
            if not p: s.at[k]=-1; return -1
            i=Image.open(p); i=i if i.mode=='P' else i.convert('RGB').quantize(256)
            n=sum(v>=0 for v in s.at.values()); img(*i.size,turned(i.getpalette(),hue) if hue else i.getpalette(),i.tobytes(),'%s%03d.img'%(s.kind,n)); s.at[k]=n
        return s.at[k]
class Characters(Images):
    """The CharSets, a file for each of their eight characters, CharSet * 8 + character: src/screen.c. One with nothing drawn has no size."""
    def __call__(s,name,hue=0):
        k=(name or '').lower()
        if k not in s.at:
            p=image_path(s.folder,name)
            if not p: s.at[k]=-1; return -1
            i=Image.open(p); i=i if i.mode=='P' else i.convert('RGB').quantize(256); pal=i.getpalette(); a=np.zeros((256,288),'u1'); g=np.array(i)[:256,:288]; a[:g.shape[0],:g.shape[1]]=g; n=sum(v>=0 for v in s.at.values()); s.at[k]=n
            n<256 or sys.exit('more than 256 CharSets: src/screen.c, `SHEETS`')
            for c in range(8):
                b=a[c//4*128:c//4*128+128,c%4*72:c%4*72+72]; img(72,128,pal,b.tobytes(),'char%04d.img'%(8*n+c)) if b.any() else img(0,0,pal,b'','char%04d.img'%(8*n+c))
        return s.at[k]
chars=Characters('CharSet','char'); panos=Images('Panorama','pano'); systems=Images('System','sys'); faces=Images('FaceSet','face'); pictures=Images('Picture','pic'); battles=Images('Battle','anim')
def linked(p):
    """What a `<name>.link.wav` stands for: a line of text, Ineluki's MP3 patch for RM2k, with the file it plays, from the folder it is in; a "loop" at its end asks for what a song does here anyway."""
    if not p.lower().endswith('.link.wav') or os.path.getsize(p)>=500: return p
    line=open(p,encoding='cp1252').readline().strip().replace('\\','/'); line=line[:-4] if line.lower().endswith('loop') else line; at=os.path.dirname(p)
    for part in line.split('/'):
        if part=='..': at=os.path.dirname(at.rstrip('/')); continue
        f=next((f for f in os.listdir(at) if f.lower()==part.lower()),None)
        if not f: warn('%s links to %s, which is not there'%(os.path.basename(p),line)); return None
        at+='/'+f
    return at
class Files:
    """Sounds or songs, by number; OFF is none."""
    def __init__(s,folder,ends): s.folder,s.ends,s.at,s.path=folder,ends,{},[]
    def __call__(s,name):
        k=(name or '').lower()
        if k in('','(off)'): return -1
        if k not in s.at:
            s.at[k]=-1
            for d in GAMES+MORE:
                p=d+s.folder
                for f in (os.listdir(p) if os.path.isdir(p) else ()):
                    if os.path.splitext(f)[0].lower()==k and f.lower().endswith(s.ends) and s.at[k]<0:
                        q=linked(p+'/'+f)
                        if q: s.at[k]=len(s.path); s.path.append(q)
            if s.at[k]<0: warn('no file %s/%s'%(s.folder,name))
        return s.at[k]
GAMES=[os.environ['GAME'].rstrip('/')+'/'] if 'GAME' in os.environ else []; sounds=Files('Sound',('.wav',)); songs=Files('Music',('.mid','.midi','.wav','.mp3'))
NOISES={}
def noise(name,volume,tempo,balance):
    """What a route, an animation or a skill sounds, by one number: the file and how it is played."""
    n=sounds(name)
    return -1 if n<0 else NOISES.setdefault((n,min(255,volume),min(255,tempo),min(255,balance)),len(NOISES))
def inline_route(p):
    """A MoveEvent's route, packed in its parameters: one word per order, its number and its argument."""
    out=[]; i=0
    def number():
        nonlocal i
        v=0
        while True:
            x=p[i]; i+=1; v=v<<7|x&127
            if not x&128: return v
    def text():
        nonlocal i
        n=number(); t=bytes(x&255 for x in p[i:i+n]).decode('cp1252','replace'); i+=n; return t
    while i<len(p):
        k=p[i]; i+=1; a=0
        if k in(32,33): a=number()
        elif k==34: t=text(); a=number()|(chars(t)&0xffff)<<8
        elif k==35: t=text(); v=number(); q=number(); w=number(); a=noise(t,v,q,w)&0xffff
        out.append(k<<24|a&0xffffff)
    return [v-2**32 if v>=2**31 else v for v in out]
backdrops=Images('Backdrop','back')                    # a fight that an event starts may name its own
fallback=PROJECT.get('battle',{}).get('fallback_backdrop')         # what the project says to fight on where the game names a drawing it does not have
if fallback: backdrops=type('Backdrops',(Images,),{'__call__':lambda s,name,hue=0: Images.__call__(s,name if not name or image_path(s.folder,name) else fallback,hue)})('Backdrop','back')
MOVIES={}
def movie(name): return MOVIES.setdefault(name.lower(),len(MOVIES)) if name else -1
WORDS=N64.get('words',{})                             # what a text says otherwise here: the name of a button
def said_here(t):
    for was,now in WORDS.items(): t=t.replace(was,now)
    return t
EXTRA={11560:movie,13210:backdrops,10640:faces,10710:backdrops,11110:pictures,11550:sounds,11510:songs,10130:faces,11720:panos,10680:systems,10660:songs,10670:sounds}
class Blob:
    """A file: a header, and after it what the header points to."""
    def __init__(s): s.b=bytearray(); s.strings={}
    def align(s,n=4): s.b+=bytes(-len(s.b)%n)
    def add(s,data,n=4): s.align(n); at=len(s.b); s.b+=data; return at
    def text(s,t):
        if t not in s.strings: s.strings[t]=s.add(t.encode('cp1252','replace')+b'\0',1)
        return s.strings[t]
    def commands(s,cmds):
        """12 bytes each: the code, the indent, how many parameters, where they are, where its text."""
        rows=b''
        for c in cmds:
            p=[max(-2**31,min(2**31-1,int(v))) for v in c['parameters']]
            code=CODE[c['code']] if isinstance(c['code'],str) else c['code']
            if code==11330: p=p[:4]+inline_route(p[4:])
            if code in EXTRA: p=p+[EXTRA[code](c['string'])]
            if code==10630: p=(p+[0]*4)[:4]+[chars(c['string'])]
            rows+=struct.pack('>HBBII',code,min(c['indent'],255),len(p),s.add(struct.pack('>%di'%len(p),*p)) if p else 0,s.text(said_here(c['string'])) if c['string'] else 0)
        return s.add(rows+struct.pack('>HBBII',0,0,0,0,0)),len(cmds)
    def route(s,r):
        rows=b''
        for c in r['move_commands']:
            k=c['command_id']; k=MOVE[k] if isinstance(k,str) else k; a=c['parameter_a']
            if k==34: a=a|(chars(c['parameter_string'])&0xffff)<<8
            if k==35: a=noise(c['parameter_string'],c['parameter_a'],c['parameter_b'],c['parameter_c'])&0xffff
            rows+=struct.pack('>I',k<<24|a&0xffffff)
        return s.add(rows) if rows else 0,len(r['move_commands'])
def tiles_of(f): return [int(x) for l in open(f) if not l.startswith('#') for x in l.split()]
# What the engine has room for. Past any of these it would lose something without a word: better to stop here.
ROOM=[('variables',5000,'src/rm2k.h, `vars`'),('switches',5000,'src/rm2k.h, `switches`'),('items',999,'src/rm2k.h, `items`'),('actors',63,'src/db.h, `men`'),('skills',415,'src/db.h, man_t.skills'),('states',62,'src/db.h, man_t.states'),('attributes',31,'src/db.h, `attrs`')]
over=[]
for name,room,where in ROOM:
    n=max((x['id'] for x in J('db/%s.json'%name)),default=0)
    if n>room: over.append('  %s go up to %d and there is room for %d: %s. If the last ones are not used, take them out of %sdb/%s.json; if they are, make room there'%(name,n,room,where,D,name))
if over: sys.exit('this game does not fit the engine as it is:\n'+'\n'.join(over))
chipsets=J('db/chipsets.json'); byid={c['id']:c for c in chipsets}; tree=J('maps.json'); maps={}
for f in sorted(os.listdir(D+'maps')):
    if f.endswith('.json'): maps[int(f[3:7])]=(J('maps/'+f),tiles_of(D+'maps/'+f[:-5]+'.tiles'))
# The tiles each ChipSet's drawing is asked for, and their drawings.
used=collections.defaultdict(set)
def swapped(events):
    """The tiles a TileSubstitution puts where another was: no map may have them as it comes."""
    return {(10000 if c['parameters'][0] else 5000)+c['parameters'][2] for c in events if c['code'] in('TileSubstitution',11750)}
anywhere=swapped(c for x in J('db/commonevents.json') for c in x['event_commands'])
def dressed(events):
    """The ChipSets a map is given while it is played."""
    return {c['parameters'][0] for c in events if c['code'] in('ChangeMapTileset',11710)}
everywhere=dressed(c for x in J('db/commonevents.json') for c in x['event_commands'])
for m,t in maps.values():
    s=byid[m['chipset_id']]['chipset_name'].lower(); used[s]|=set(t)|anywhere
    for o in everywhere|dressed(c for e in m['events'] for p in e['pages'] for c in p['event_commands']):
        if o in byid: used[byid[o]['chipset_name'].lower()]|=set(t)|anywhere|{10000}|{10000+p['character_index'] for e in m['events'] for p in e['pages'] if not p['character_name']}
    for e in m['events']:
        for p in e['pages']:
            used[s]|=swapped(p['event_commands'])
            if not p['character_name']: used[s].add(10000+p['character_index'])
sheets=sorted(used); path={s:image_path('ChipSet',s) for s in sheets}; jobs=''
for k,s in enumerate(sheets):
    if path[s]: open(WORK+'%d.ids'%k,'w').write(' '.join(map(str,sorted(used[s])))); jobs+='%s\t%s%d.ids\t%s%d\n'%(path[s],WORK,k,WORK,k)
open(WORK+'jobs','w').write(jobs); subprocess.run([os.environ['TILES'],WORK+'jobs'],check=True)
kind={}
for k,s in enumerate(sheets):
    if not path[s]: kind[s]={}; continue
    pal=Image.open(path[s]).convert('P').getpalette() if Image.open(path[s]).mode!='P' else Image.open(path[s]).getpalette()
    raw=np.fromfile(WORK+'%d.rgba'%k,'u1').reshape(-1,4); n=len(raw)//256; P=np.array((pal+[0]*768)[:768]).reshape(256,3)
    look=np.full(1<<24,-1,'i4')
    for i in range(255,0,-1): look[P[i][0]<<16|P[i][1]<<8|P[i][2]]=i
    ix=look[raw[:,0].astype('i4')<<16|raw[:,1].astype('i4')<<8|raw[:,2]]; ix[raw[:,3]==0]=0; bad=(ix<0).sum(); ix[ix<0]=0
    if bad: warn('%s: %d pixels of the key colour'%(s,bad))
    img(16,16*n,pal,ix.astype('u1').tobytes(),'chip%03d.img'%k)
    rows=[list(map(int,l.split())) for l in open(WORK+'%d.txt'%k)]; len(rows)<=1024 or sys.exit('%s is drawn in %d ways and src/screen.c, `looks`, has room for 1024'%(s,len(rows))); kind[s]={r[0]:i for i,r in enumerate(rows)}
    open(OUT+'chip%03d.tab'%k,'wb').write(struct.pack('>I',len(rows))+b''.join(struct.pack('>5H',*r) for r in rows))
b=Blob(); b.b+=struct.pack('>I',max(byid)+1)
for i in range(max(byid)+1):
    c=byid.get(i); lo,up,te=([0]*162,[0]*144,[1]*162) if not c else (c['passable_data_lower'],c['passable_data_upper'],c['terrain_data'])
    s=c['chipset_name'].lower() if c else None
    b.b+=struct.pack('>hBB',sheets.index(s) if s in kind and kind[s] else -1,1 if c and c['animation_type']=='cyclic' else 0,c['animation_speed'] if c else 0)+bytes(lo[:162])+bytes(up[:144])+struct.pack('>162H',*te[:162])
open(OUT+'chipsets.bin','wb').write(b.b)
def page(b,p,tiles):
    f=p['condition']['flags']; c=p['condition']; fl=sum(1<<i for i,k in enumerate(('switch_a','switch_b','variable','item','actor','timer','timer2')) if f.get(k))
    ro,rn=b.route(p['move_route']); co,cn=b.commands(p['event_commands']); r=p['move_route']
    char=chars(p['character_name']) if p['character_name'] else -1
    ix=p['character_index'] if p['character_name'] else tiles.get(10000+p['character_index'],0)
    has=1 if p['character_name'] else (2 if p['character_index'] else 0)
    if char<0 and has==1: has=0
    return struct.pack('>HHHHiHHHBB',fl,c['switch_a_id'],c['switch_b_id'],c['variable_id'],c['variable_value'],c['item_id'],c['actor_id'],c['timer_sec'],CMP[c['compare_operator']],has)+\
     struct.pack('>hH8B',char,ix,DIR[p['character_direction']],PAT[p['character_pattern']],LAYER[p['layer']],TRIG[p['trigger']],ANIM[p['animation_type']],MTYPE[p['move_type']],SPEED[p['move_speed']] if isinstance(p['move_speed'],str) else p['move_speed'],p['move_frequency'])+\
     struct.pack('>4BIIHHHH',p['translucent'],p['overlap_forbidden'],r['repeat'],r['skippable'],co,ro,cn,rn,p['character_index'] if has==2 else 0,c.get('timer2_sec',0))
node={x['id']:x for x in tree['maps']}
def music(n):
    """Whether entering the map plays a song, and which: its own, or the one of the map above it."""
    while n in node:
        x=node[n]; k=x['music_type']
        if k=='parent' and n: n=x['parent_map']; continue
        if k=='specific' or k=='specify': return 1,songs(x['music']['name']),x['music']['volume'],min(255,x['music']['tempo'])
        break
    return 0,-1,0,0
total=0
for n,(m,t) in maps.items():
    W,H=m['width'],m['height']; s=byid[m['chipset_id']]['chipset_name'].lower(); K=kind[s]; b=Blob(); b.b+=bytes(64)
    cells=b.add(struct.pack('>%dH'%(2*W*H),*[K.get(x,0) for x in t]))
    evs=b''
    for e in m['events']:
        pages=b''.join(page(b,p,K) for p in e['pages']); evs+=struct.pack('>HHHHII',e['id'],e['x'],e['y'],len(e['pages']),b.add(pages),b.text(e['name']))
    eo=b.add(evs); pf=m['parallax_flag']
    b.b[:64]=struct.pack('>4sHHHHIIHhBBBBbbBBhBB',b'MAP1',n,W,H,m['chipset_id'],cells,eo,len(m['events']),panos(m['parallax_name']) if pf else -1,m['parallax_loop_x'],m['parallax_loop_y'],m['parallax_auto_loop_x'],m['parallax_auto_loop_y'],m['parallax_sx'],m['parallax_sy'],{'none':0,'vertical':1,'horizontal':2,'both':3}[m['scroll_type']],*music(n)).ljust(64,b'\0')
    open(OUT+'map%04d.bin'%n,'wb').write(b.b); total+=len(b.b)
# Where the game itself takes the hero: a door of each map, for looking around.
doors={}
for n,(m,_) in maps.items():
    for e in m['events']:
        for p in e['pages']:
            for c in p['event_commands']:
                if c['code'] in('Teleport',10810):
                    a=c['parameters']; w,h=(maps[a[0]][0]['width'],maps[a[0]][0]['height']) if a[0] in maps else (0,0)
                    if a[1]<w and a[2]<h: doors.setdefault(a[0],[]).append((a[1],a[2]))
rows=[(n,*max(sorted(set(v)),key=v.count)) if v else (n,maps[n][0]['width']//2,maps[n][0]['height']//2) for n,v in ((n,doors.get(n,[])) for n in sorted(maps))]
open(OUT+'doors.bin','wb').write(struct.pack('>I',len(rows))+b''.join(struct.pack('>3H',*r) for r in rows))
# The common events, the actors' looks, and where the game starts.
b=Blob(); b.b+=bytes(64); rows=b''; ce=J('db/commonevents.json'); by={c['id']:c for c in ce}
for i in range(1,max(by or [0])+1):
    c=by.get(i)
    if c: o,k=b.commands(c['event_commands']); rows+=struct.pack('>IHBBHH',o,k,{'automatic':3,'parallel':4,'call':5}[c['trigger']],c['switch_flag'],c['switch_id'],0)
    else: rows+=bytes(12)
co=b.add(rows); act=J('db/actors.json'); ab={a['id']:a for a in act}; rows=b''
for i in range(max(ab)+1):
    a=ab.get(i); rows+=struct.pack('>hBBHHI',chars(a['character_name']) if a else -1,a['character_index'] if a else 0,a['transparent'] if a else 0,a['initial_level'] if a else 1,0,b.text(a['name'] if a else ''))
ao=b.add(rows); st=tree['start']; sy=J('db/system.json'); party=(sy['party']+[0]*4)[:4]
# Where a [Debug] game starts, and who walks when nobody would be seen: the first with a CharSet, or n64.toml's `walker`.
de=PROJECT.get('maps',{}).get('debug_start') or {}; walker=int(N64.get('walker') or next((i for i in sorted(ab) if ab[i]['character_name']),1))
b.b[:64]=struct.pack('>4sHHHHIIHH4H4H',b'GAM1',st['party_map_id'],st['party_x'],st['party_y'],max(by or [0]),co,ao,max(ab)+1,2 if sy.get('ldb_id')==2003 else 1 if N64.get('newer') else 0,*party,de.get('map',0),de.get('x',0),de.get('y',0),walker).ljust(64,b'\0')
open(OUT+'game.bin','wb').write(b.b)
# The boat and the ship: where each is, and how it looks.
open(OUT+'boats.bin','wb').write(b''.join(struct.pack('>HHHhH',st[k+'_map_id'],st[k+'_x'],st[k+'_y'],chars(sy[k+'_name']) if st[k+'_map_id'] else -1,sy[k+'_index']) for k in('boat','ship')))
# The database: a table per kind, by RM2k's numbers, row 0 unused.
exec(open(HERE+'/pack_db.py').read())
exec(open(HERE+'/pack_gauge.py').read())
# RM2k's letters, as EasyRPG draws them, and the game's System. They are in
# rm2k-snes/, though they are no console's: the one thing taken from there.
g=re.search(r'pub const %s: \[\[u8; 12\]; 95\] = \[(.*?)\n\];'%('MINCHO' if sy['font_id']=='mincho' else 'GOTHIC'),open(REPO+'rm2k-snes/text/src/glyphs.rs').read(),re.S)[1]
rows=[int(x,0) for x in re.findall(r'0x[0-9a-fA-F]+|0b[01_]+|\b\d+\b',re.sub(r'//.*','',g))]; assert len(rows)==95*12,len(rows)
rows+=[int(x) for l in open(HERE+'/latin/%s.txt'%sy['font_id']) if not l.startswith('#') for x in l.split()[1:]]; assert len(rows)==(95+96)*12; open(OUT+'font.bin','wb').write(bytes(rows))
# The game's icons, a `$` and a letter in a text: 52 of 12 by 12, a row in 16 bits.
p=PROJECT.get('text',{}).get('exfont'); ic=np.array(Image.open(ROOT+p).convert('L'))>127 if p else None
if ic is None: warn('no [text] exfont in the project: a `$` and a letter draw nothing'); open(OUT+'icons.bin','wb').write(bytes(52*24))
else: open(OUT+'icons.bin','wb').write(b''.join(struct.pack('>12H',*(sum(int(ic[k//13*12+j,k%13*12+i])<<i for i in range(12)) for j in range(12))) for k in range(52)))
# The battle animations: their sheet, and each frame's cells and what it sounds and flashes.
b=Blob(); b.b+=bytes(8); an=J('db/animations.json'); by={a['id']:a for a in an}; rows=b''
for i in range(max(by)+1):
    a=by.get(i)
    if not a: rows+=bytes(16); continue
    fr=b''.join(struct.pack('>II',b.add(b''.join(struct.pack('>hhhHBBBBBx',c['x'],c['y'],c['cell_id'],c['zoom'],c['transparency'],min(c['tone_red'],200),min(c['tone_green'],200),min(c['tone_blue'],200),min(c['tone_gray'],200)) for c in f['cells'] if c['valid']) or b'\0'),sum(1 for c in f['cells'] if c['valid'])) for f in a['frames'])
    tm=b''.join(struct.pack('>HhBBBBBBBB',t['frame'],noise(t['se']['name'],t['se']['volume'],t['se']['tempo'],t['se']['balance']),0,{'nothing':0,'target':1,'screen':2}[t['flash_scope']],t['flash_red'],t['flash_green'],t['flash_blue'],t['flash_power'],{'nothing':0,'target':1,'screen':2}[t['screen_shake']],0) for t in a['timings'])
    rows+=struct.pack('>hBBHHII',battles(a['animation_name']) if a['animation_name'] else -1,1 if a['scope']=='screen' else 0,{'up':0,'middle':1,'down':2}[a['position']],len(a['frames']),len(a['timings']),b.add(fr),b.add(tm) if tm else 0)
at=b.add(rows); b.b[:8]=struct.pack('>II',at,max(by)+1); open(OUT+'animations.bin','wb').write(b.b)
# What the game sounds like: its System's own noises, by RM2k's order.
SE=['cursor_se','decision_se','cancel_se','buzzer_se','battle_se','escape_se','enemy_attack_se','enemy_damaged_se','actor_damaged_se','dodge_se','enemy_death_se','item_se']
FADES=['transition_out','transition_in','battle_start_fadeout','battle_start_fadein','battle_end_fadeout','battle_end_fadein']; E_=lambda kind,v: v if isinstance(v,int) else ENUM[kind][v]   # RM2k's own numbers are one less: 0 is the default, a fade
MU=['title_music','battle_music','battle_end_music','inn_music','boat_music','ship_music','airship_music','gameover_music']
open(OUT+'system.bin','wb').write(struct.pack('>hBB',systems(sy['system_name']),sy['message_stretch']=='stretch',0)+b''.join(struct.pack('>hBB',sounds(sy[k]['name']),sy[k]['volume'],sy[k]['tempo']) for k in SE)+b''.join(struct.pack('>hBB',songs(sy[k]['name']),sy[k]['volume'],sy[k]['tempo']) for k in MU)+bytes(max(0,E_('SystemFadeOut' if i%2==0 else 'SystemFadeIn',sy[k])-1) for i,k in enumerate(FADES)))
open(OUT+'noises.bin','wb').write(b''.join(struct.pack('>hBBBB',*k,0) for k in NOISES) or bytes(6))
# The sounds as they are: 16 bits, one channel, 22 kHz at most. Not compressed:
# libdragon's VADPCM leaves its tables in the CPU's cache as it opens a sound,
# the sound chip reads what was in memory before, and on the console that is
# noise as loud as it can be (heard on one, 2026-12-26).
def raw_sound(p):
    w=WORK+'snd/%s.raw'%hashlib.sha1((p+str(os.path.getmtime(p))).encode()).hexdigest()[:16]
    if not os.path.exists(w): subprocess.run(['ffmpeg','-v','error','-y','-i',p,'-ac','1','-ar','22050','-c:a','pcm_s16be','-f','s16be',w+'.part'],check=True); os.rename(w+'.part',w)
    return open(w,'rb').read()
RECORDED=[]                                         # what fit_recordings.py makes once the rest's size is known: the file, the name it goes by, whether it is a movie's
os.makedirs(WORK+'snd',exist_ok=True); head=b''; body=bytearray()
def with_ends(r):
    """Many a noise was cut out of a longer one half way up a wave, at either end: a pop each time it plays. A millisecond and a half to come in, and three to go."""
    x=np.frombuffer(r,'>i2').astype(float); a,b=min(33,len(x)//2),min(66,len(x)//2)
    if a: x[:a]*=np.arange(1,a+1)/(a+1)
    if b: x[len(x)-b:]*=np.arange(b,0,-1)/(b+1)
    return x.round().astype('>i2').tobytes()
for p in sounds.path: r=with_ends(raw_sound(p)); head+=struct.pack('>II',len(body),len(r)//2); body+=r+bytes(-len(r)%8+64)
open(OUT+'sounds.bin','wb').write(head or bytes(8)); open(OUT+'sounds.raw','wb').write(body)
for i,p in enumerate(songs.path):
    if not p.lower().endswith(('.mid','.midi')): RECORDED.append((p,'song%03d'%i,False))
exec(open(HERE+'/pack_movie.py').read())
import zlib
n=zlib.crc32(json.dumps([[os.path.basename(p) for p in songs.path]]+[sorted((k,v) for k,v in x.at.items() if k) for x in(chars,panos,pictures,faces,systems)]).encode()); g=bytearray(open(OUT+'game.bin','rb').read())
for f in [bytes(g[:22])+bytes(2)+bytes(g[24:])]+[open(OUT+'map%04d.bin'%k,'rb').read() for k in sorted(maps)]: n=zlib.crc32(f,n)
g[40:44]=struct.pack('>I',n); open(OUT+'game.bin','wb').write(g)   # a saved game of other data keeps no scene halfway, nor where anybody stands
json.dump({'songs':songs.path,'sounds':sounds.path,'recorded':RECORDED},open(WORK+'files.json','w'))
print(len(maps),'maps, %.1f MB;'%(total/1e6),len(sheets),'ChipSets',sum(v>=0 for v in chars.at.values()),'CharSets',sum(v>=0 for v in panos.at.values()),'panoramas; %.1f MB in all'%(sum(os.path.getsize(OUT+f) for f in os.listdir(OUT))/1e6))
for k,v in said.most_common(): print(' ',v,'x',k)

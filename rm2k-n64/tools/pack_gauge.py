# Part of pack.py: gauge.bin, what RPG Maker 2003's fight of gauges needs. Its C side is src/gauge.h. A game whose fights are of another kind has none, and fights as RPG Maker 2000 does.
class Battlers(Images):
    """A BattleCharSet's eight poses, a file for each: three steps of 48x48."""
    def __call__(s,name,index=0):
        k=(name.lower(),index)
        if k not in s.at:
            p=image_path(s.folder,name)
            if not p: s.at[k]=-1; return -1
            i=Image.open(p); i=i if i.mode=='P' else i.convert('RGB').quantize(256); n=sum(v>=0 for v in s.at.values()); s.at[k]=n
            img(144,48,i.getpalette(),i.crop((0,48*index,144,48*index+48)).tobytes(),'%s%03d.img'%(s.kind,n))
        return s.at[k]
def gauge():
    rows=lambda name: {x['id']:x for x in J('db/%s.json'%name)}
    if ORIGIN!=2003 or not os.path.exists(D+'db/battlecommands.json'): return
    how=J('db/battlecommands.json')
    if how['battle_type']!='gauge': print('  fights of RPG Maker 2003 that are not of gauges: fought as RPG Maker 2000 does'); return
    b=Blob(); b.b+=bytes(64); actors,anims,states,terrains,items,skills=map(rows,('actors','battleranimations','states','terrains','items','skills')); n=lambda t: max(t or [0])+1
    party={i for i,a in actors.items() if a['name']}; seen={actors[i]['battler_animation'] for i in party}; poses=Battlers('BattleCharSet','pose')
    def pose(a,k):
        q=anims[a]['poses'] if a in seen and a in anims else []
        if k>=len(q): return -1
        return 0x4000|q[k]['battle_animation_id'] if q[k]['animation_type']!='character' else poses(q[k]['battler_name'],q[k]['battler_index']) if q[k]['battler_name'] else -1
    MOVE,POSE=ENUM['BattlerAnimationItemSkillMovement'],10
    def moves(table,key,kind):
        out=b''
        for i in range(n(table)):
            l=table[i].get(key,[]) if i in table else []
            for k in range(POSE):
                q=l[k] if k<len(l) else None; m=q['movement'] if q else 0
                if q and q['ranged'] and k+1 in party: print('  a weapon that is thrown is not seen flying: %s %d'%(kind,i))
                out+=struct.pack('>BB',m if isinstance(m,int) else MOVE[m],(q['attacks'] if kind=='item' else q['pose']) if q else 0 if kind=='item' else 3)
        return b.add(out)
    off=[b.add(b''.join(struct.pack('>12h',*(pose(a,k) for k in range(12))) for a in range(n(anims)))),
     b.add(bytes(min(12,7 if states[i]['battler_animation_id']==100 else states[i]['battler_animation_id']+1) if i in states else 1 for i in range(n(states)))),
     b.add(b''.join(struct.pack('>h',actors[i]['battler_animation'] if i in actors else 0) for i in range(n(actors)))),
     b.add(b''.join(struct.pack('>hHi',terrains[i]['grid_top_y'],terrains[i]['grid_elongation'],terrains[i]['grid_inclination']) if i in terrains else struct.pack('>hHi',112,392,16000) for i in range(n(terrains)))),
     moves(items,'animation_data','item'),moves(skills,'battler_animation_data','skill')]
    troops=rows('troops'); off.append(b.add(bytes(troops[i].get('auto_alignment',False) if i in troops else 0 for i in range(n(troops)))))
    head=struct.pack('>hBB6H',Images('System2','gauge')(J('db/system.json').get('system2_name') or ''),how['window_size']=='small',how['transparency']=='transparent',n(anims),n(states),n(actors),n(terrains),n(items),n(skills))+struct.pack('>7I',*off)+struct.pack('>I',b.text(W.get('miss') or ''))
    b.b[:len(head)]=head; open(OUT+'gauge.bin','wb').write(b.b)
if os.path.exists(OUT+'gauge.bin'): os.remove(OUT+'gauge.bin')
gauge()

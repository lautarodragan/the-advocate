"""skills.py <project's data/> <log>: what every skill, thing and weapon did on the console, against RM2k's rules worked out here from the game's data (EasyRPG's algo.cpp)."""
import json,re,sys
D=sys.argv[1].rstrip('/')+'/db/'
def L(n): d=json.load(open(D+n+'.json')); d=d if isinstance(d,list) else d[n]; return {x['id']:x for x in d}
S,I,ST,AT,EN,AC=L('skills'),L('items'),L('states'),L('attributes'),L('enemies'),L('actors'); foe=None
log=open(sys.argv[2],errors='replace').read().split('\n'); men={}; F=None; bad=[]; n=[0,0,0,0]
RK={'a':0,'b':1,'c':2,'d':3,'e':4}
def rate(who,k):
    r=who['attribute_ranks'][k-1] if k<=len(who['attribute_ranks']) else 2; return AT[k]['abcde'[r]+'_rate']
def attrs(v,who,l):
    ph=[rate(who,i+1) for i,q in enumerate(l) if q and AT[i+1]['type']=='physical']; mg=[rate(who,i+1) for i,q in enumerate(l) if q and AT[i+1]['type']!='physical']
    if ph: v=int(v*max(ph)/100)
    if mg: v=int(v*max(mg)/100)
    return v
def span(e,var): 
    if var<=0 or e<=0: return e,e
    a=max(1,var*e//10); return e-a//2,e+a-a//2
bits=lambda l: sum(1<<i for i,q in enumerate(l) if q)
for l in log:
    m=re.match(r'MAN (\d+) hp (\d+) sp (\d+) atk (\d+) def (\d+) spi (\d+) agi (\d+)',l)
    if m: v=list(map(int,m.groups())); men[len(men)]=v
    m=re.match(r'FOE id (\d+) hp (\d+) sp (\d+) atk (\d+) def (\d+) spi (\d+) agi (\d+)',l)
    if m: F=list(map(int,m.groups())); foe=EN[F.pop(0)]
    m=re.match(r'SWITCH (\d+) (\d+) (\d+)',l)
    if m: n[1]+=1; (m[3]=='1') or bad.append('switch skill %s'%m[1])
    m=re.match(r'SKILL (\d+) hits (\d+) hp (-?\d+) (-?\d+) sp (-?\d+) (-?\d+) mods (.*) got (\w+) cured (\w+) up (\w+) down (\w+) drained (-?\d+)',l)
    if m:
        n[0]+=1; s=S[int(m[1])]; hits,h0,h1,p0,p1=(int(m[i]) for i in range(2,7)); mod=list(map(int,m[7].split())); got,cured,up,down=(int(m[i],16) for i in range(8,12)); why=[]
        src=list(men[0]); self=s['scope']=='self'
        if self:                                     # on themselves, with all it cures still on them as it is worked out
            on=[ST[i+1] for i,q in enumerate(s['state_effects']) if q and i]
            for k,f in((3,'affect_attack'),(5,'affect_spirit')):
                how={x['affect_type'] for x in on if x[f]}
                if how&{'half'} and not how&{'double'}: src[k]=max(1,src[k]//2)
        mine=s['scope'] in('self','ally','party'); dead=mine and s['state_effects'][:1]==[True] and not self
        e=s['power']+s['physical_rate']*src[3]//20+s['magical_rate']*src[5]//40
        if not mine and not s['ignore_defense']: e-=s['physical_rate']*F[3]//40+s['magical_rate']*F[4]//80
        e=max(0,e); who=AC[men[0 if self else 1][0]] if mine else foe
        lo,hi=span(attrs(e,who,s['attribute_effects']),s['variance']); aim=s['hit']
        if s['affect_hp']:
            top=(men[0 if self else 1][1]-(0 if dead else 1)) if mine else 999
            a,b=(min(lo,top),min(hi,top)) if mine else (-min(hi,999),-min(lo,999))
            if hits and h0<99999 and not(a<=h0 and h1<=b) and not (bits(s['state_effects'])&1 and not mine): why.append('hp %d..%d, not %d..%d'%(h0,h1,a,b))
            if aim==100 and s['failure_message']!=3 and max(abs(a),abs(b))>0 and min(abs(a),abs(b))>0 and hits<40: why.append('hit %d of 40'%hits)
        elif h0<99999 and not dead and not bits(s['state_effects'])&1: why.append('hp moved %d'%h0)
        if s['affect_sp']:
            a,b=(min(lo,men[0 if self else 1][2]),min(hi,men[0 if self else 1][2])) if mine else (-hi,-lo)
            if p0<99999 and not(a<=p0 and p1<=b): why.append('sp %d..%d, not %d..%d'%(p0,p1,a,b))
            if p0==99999 and lo>0 and aim>=50 and not(not mine and False): why.append('sp never moved')
        for k,q in enumerate(('affect_attack','affect_defense','affect_spirit','affect_agility')):
            moved=mod[2*k] or mod[2*k+1]
            if bool(moved)!=bool(s[q] and hi>0): why.append('%s %d %d'%(q,mod[2*k],mod[2*k+1]))
        want=bits(s['state_effects'])
        if mine: 
            w=want&~(1 if self else 0); w=1 if w&1 else w
            if w!=cured and aim>=40: why.append('cured %x, not %x'%(cured,w))
        else:
            can=sum(1<<i for i,q in enumerate(s['state_effects']) if q and ST[i+1]['abcde'[foe['state_ranks'][i] if i<len(foe['state_ranks']) else 2]+'_rate']>0)
            if got&~can: why.append('gives %x, may %x'%(got,can))
            sure=sum(1<<i for i,q in enumerate(s['state_effects']) if q and ST[i+1]['abcde'[foe['state_ranks'][i] if i<len(foe['state_ranks']) else 2]+'_rate']*aim>=2500)
            if sure&~got and not got&1: why.append('never gives %x'%(sure&~got))
        if s['affect_attr_defence']:
            w=bits(s['attribute_effects']); r=up if mine else down
            if r!=w: why.append('resistance %x, not %x'%(r,w))
        if s['absorb_damage'] and not mine and s['affect_hp'] and hi>0 and int(m[12])<=0: why.append('drains nothing')
        if why: bad.append('skill %d %s (%s): %s'%(s['id'],s['name'],s['scope'],'; '.join(why)))
    m=re.match(r'ITEM (\d+) type (\d+) usable (\d) did (\d) hp (-?\d+) sp (-?\d+) cured (\w+) learnt (\d) mods (.*) wears (\d)',l)
    if m:
        i=I[int(m[1])]; n[2]+=1; why=[]; T=men[0]; hp,sp=int(m[5]),int(m[6]); cured=int(m[7],16); wears=m[10]=='1'; mods=list(map(int,m[9].split()))
        if i['type']=='medicine' and wears:
            ko=i['ko_only']; st=bits(i['state_set']); 
            if ko and not st&1: want=(0,0)
            else: h=i['recover_hp']+T[1]*i['recover_hp_rate']//100; q=i['recover_sp']+T[2]*i['recover_sp_rate']//100; start=0 if st&1 else 1; want=(min(T[1]-start,h+(1 if False else 0)),min(T[2],q))
            if abs(hp-want[0])>1 or sp!=want[1]: why.append('hp %+d sp %+d, not %+d %+d'%(hp,sp,*want))
            if cured!=(0 if ko and not st&1 else st): why.append('cured %x, not %x'%(cured,st))
        if i['type']=='book' and wears and m[8]!='1' : why.append('teaches nothing')
        if i['type']=='material' and wears and mods!=[i['max_hp_points'],i['max_sp_points'],i['atk_points2'],i['def_points2'],i['spi_points2'],i['agi_points2']]: why.append('raises %s'%mods)
        if why: bad.append('thing %d %s (%s): %s'%(i['id'],i['name'],i['type'],'; '.join(why)))
    m=re.match(r'WEAPON (\d+) atk (\d+) hits (\d+) of 60 (\d+) (\d+) cost (\d+) got (\w+)',l)
    if m:
        i=I[int(m[1])]; n[3]+=1; why=[]; atk,h,lo,hi,cost,got=int(m[2]),int(m[3]),int(m[4]),int(m[5]),int(m[6]),int(m[7],16)
        e=attrs(max(0,atk//2-F[3]//4),foe,i['attribute_set']); a,b=span(e,4); k=2 if i['dual_attack'] else 1
        most=max(b*k*3+0,span(3*e,4)[1]*k)
        if h and (lo<a or hi>min(most,999*k)): why.append('hurts %d..%d, not %d..%d'%(lo,hi,a,most))
        if cost!=i['sp_cost']: why.append('costs %d, not %d'%(cost,i['sp_cost']))
        if h<20: why.append('hits %d of 60'%h)
        if got&~bits(i['state_set']): why.append('gives %x'%got)
        if why: bad.append('weapon %d %s: %s'%(i['id'],i['name'],'; '.join(why)))
print('tried: %d skills, %d that turn a switch on, %d things, %d weapons; not as the rules say: %d'%(*n,len(bad)))
for b in bad: print(' ',b)

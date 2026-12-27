ORIGIN=J('db/system.json').get('ldb_id')
# Part of pack.py: db.bin. Its C side is db.h, and the two go together.
E=lambda kind,v: v if isinstance(v,int) else v['Other'] if isinstance(v,dict) else ENUM[kind][v]   # Other: a number RM2k has no name for, as RM2k3's kinds of skill
def mask(l): return sum(1<<i for i,x in enumerate(l[:32]) if x)
def mask64(l): return sum(1<<i for i,x in enumerate((list(l)+[True]*64)[:64]) if x)
def many(l): return sum(1<<i for i,x in enumerate(l[:62]) if x)   # the states
def ranks(l,n): return bytes((list(l)+[2]*n)[:n])
b=Blob(); b.b+=bytes(256); T=lambda s: b.text(s or '')
def table(name,size,row):
    a={x['id']:x for x in J('db/%s.json'%name)}; n=max(a or [0])+1; out=b''
    for i in range(n):
        r=row(a[i]) if i in a else bytes(size); assert len(r)==size,(name,len(r),size); out+=r
    return b.add(out,8),n
def item(x):
    return struct.pack('>IIHBB4h4h2h4hHHhBBBBIIQHBB',T(x['name']),T(x['description']),x['price'],E('ItemType',x['type']),x['uses'],x['atk_points1'],x['def_points1'],x['spi_points1'],x['agi_points1'],x['atk_points2'],x['def_points2'],x['spi_points2'],x['agi_points2'],x['max_hp_points'],x['max_sp_points'],
     x['recover_hp'],x['recover_hp_rate'],x['recover_sp'],x['recover_sp_rate'],x['skill_id'],x['switch_id'],x['animation_id'],x['hit'],x['critical_hit'],x['state_chance'],x['using_message'] if isinstance(x['using_message'],int) else 0,
     sum(1<<i for i,k in enumerate(('two_handed','dual_attack','attack_all','ignore_evasion','preemptive','prevent_critical','raise_evasion','half_sp_cost','no_terrain_damage','cursed','entire_party','ko_only','occasion_battle','occasion_field1','occasion_field2','use_skill','reverse_state_effect')) if x[k]),mask(x['attribute_set']),mask64(x['actor_set']),x['sp_cost'],0,0)+struct.pack('>Q',many(x['state_set']))
def skill(x):
    q=x['sound_effect']
    return struct.pack('>IIIIHBBhBBhhHhBBII',T(x['name']),T(x['description']),T(x['using_message1']),T(x['using_message2']),x['sp_cost'],E('SkillType',x['type']),E('SkillScope',x['scope']),x['animation_id'],x['physical_rate'],x['magical_rate'],x['power'],x['hit'],x['switch_id'],noise(q['name'],q['volume'],q['tempo'],q['balance']),x['variance'],x['failure_message'] if isinstance(x['failure_message'],int) else 0,
     sum(1<<i for i,k in enumerate(('affect_hp','affect_sp','affect_attack','affect_defense','affect_spirit','affect_agility','absorb_damage','ignore_defense','affect_attr_defence','reverse_state_effect','occasion_field','occasion_battle')) if x[k]),mask(x['attribute_effects']))+struct.pack('>QHH',many(x['state_effects']),q['volume'],0)
def state(x):
    m=lambda k: T(x[k])
    return struct.pack('>IIIIIIBBBBBBBBhhhhhhHH',T(x['name']),m('message_actor'),m('message_enemy'),m('message_already'),m('message_affected'),m('message_recovery'),x['color'],x['priority'],E('StateRestriction',x['restriction']),x['a_rate'],x['b_rate'],x['c_rate'],x['d_rate'],x['e_rate'],
     x['hold_turn'],x['auto_release_prob'],x['release_by_damage'],x['hp_change_max'],x['hp_change_val'],x['hp_change_map_steps'],x['hp_change_map_val'],x['reduce_hit_ratio'])+\
     struct.pack('>hhhhBBBB',x['sp_change_max'],x['sp_change_val'],x['sp_change_map_steps'],x['sp_change_map_val'],1 if x['type']=='persists' else 0,sum(1<<i for i,k in enumerate(('affect_attack','affect_defense','affect_spirit','affect_agility','avoid_attacks','reflect_magic','cursed')) if x[k]),E('StateAffectType',x['affect_type']),(1 if x['restrict_skill'] else 0)|(2 if x['restrict_magic'] else 0))+struct.pack('>BBBB',x['restrict_skill_level'],x['restrict_magic_level'],E('StateChangeType',x['hp_change_type']),E('StateChangeType',x['sp_change_type']))
def attribute(x): return struct.pack('>IBxhhhhh',T(x['name']),0 if x['type']=='physical' else 1,x['a_rate'],x['b_rate'],x['c_rate'],x['d_rate'],x['e_rate'])
monsters=Images('Monster','mon')
def enemy(x):
    len(x['actions'])<=64 or sys.exit('enemy %d has more than 64 actions: src/battle.c, think'%x['id'])
    acts=b''.join(struct.pack('>BBBBHHhhHHHBB',E('EnemyActionKind',a['kind']),E('EnemyActionBasic',a['basic']),E('EnemyActionConditionType',a['condition_type']),a['rating'],a['skill_id'],a['enemy_id'],a['condition_param1'],a['condition_param2'],a['switch_id'],a['switch_on_id'] if a['switch_on'] else 0,a['switch_off_id'] if a['switch_off'] else 0,0,0) for a in x['actions'])
    return struct.pack('>IhHHHHHHHIIHBBBBHI',T(x['name']),monsters(x['battler_name'],x['battler_hue']%360),x['max_hp'],x['max_sp'],x['attack'],x['defense'],x['spirit'],x['agility'],0,x['exp'],x['gold'],x['drop_id'],x['drop_prob'],x['critical_hit_chance'] if x['critical_hit'] else 0,x['transparent'],(1 if x['miss'] else 0)|(2 if x['levitate'] else 0),len(x['actions']),b.add(acts) if acts else 0)+ranks(x['attribute_ranks'],32)+ranks(x['state_ranks'],64)
def troop(x):
    if not x['members'] and not x['pages']: return
    b=Blob(); b.b+=bytes(20); T=lambda s: b.text(s or '')
    mem=b''.join(struct.pack('>HHHBB',m['enemy_id'],m['x'],m['y'],m['invisible'],0) for m in x['members']); pg=b''
    for p in x['pages']:
        c=p['condition']; f=c['flags']; o,n=b.commands(p['event_commands'])
        pg+=struct.pack('>HHHHiHHHHHHHHHH',sum(1<<i for i,k in enumerate(('switch_a','switch_b','variable','turn','fatigue','enemy_hp','actor_hp','turn_enemy','turn_actor','command_actor')) if f.get(k)),c['switch_a_id'],c['switch_b_id'],c['variable_id'],c['variable_value'],c['turn_a'],c['turn_b'],c['fatigue_min'],c['fatigue_max'],c['enemy_id'],c['enemy_hp_min'],c['enemy_hp_max'],c['actor_id'],c['actor_hp_min'],c['actor_hp_max'])+struct.pack('>II',o,n)+struct.pack('>8H',*(c.get(k,0) for k in('turn_enemy_id','turn_enemy_a','turn_enemy_b','turn_actor_id','turn_actor_a','turn_actor_b','command_actor_id','command_id')))
    head=struct.pack('>IIIHH',T(x['name']),b.add(mem) if mem else 0,b.add(pg) if pg else 0,len(x['members']),len(x['pages'])); b.b[:len(head)]=head; open(OUT+'troop%03d.bin'%x['id'],'wb').write(b.b)
# RPG Maker 2003 gives each actor their own list of commands: a word, a kind and a number each. A subskill's kind is 8 and up, by which of them it is.
COMMANDS={}; CLASSES={c['id']:c['name'] for c in J('db/classes.json')} if os.path.exists(D+'db/classes.json') else {}
if os.path.exists(D+'db/battlecommands.json'):
    subs=0
    for c in J('db/battlecommands.json')['commands']:
        k=ENUM['BattleCommandType'][c['type']]; COMMANDS[c['id']]=(c['name'],8+subs if c['type']=='subskill' else k,c['id']); subs+=c['type']=='subskill'
def commands_of(x):
    l=[COMMANDS[i] for i in x.get('battle_commands',[]) if i in COMMANDS]
    return b.add(b''.join(struct.pack('>IBBH',T(n),k,i,0) for n,k,i in l)+bytes(8)) if l and ORIGIN==2003 else 0
def actor(x):
    P=x['parameters']; n=x['final_level']; q=b.add(b''.join(struct.pack('>%dH'%n,*(P[k]+[P[k][-1]]*n)[:n]) for k in('maxhp','maxsp','attack','defense','spirit','agility')),2)
    sk=b.add(b''.join(struct.pack('>HH',s['level'],s['skill_id']) for s in x['skills'])) if x['skills'] else 0; e=x['initial_equipment']
    return struct.pack('>IIIhBBhBBHHhhh5HIIHHII',T(x['name']),T(x['title']),T(x['skill_name'] if x['rename_skill'] else ''),faces(x['face_name']),x['face_index'],x['initial_level'],chars(x['character_name']),x['character_index'],x['final_level'],x['critical_hit_chance'] if x['critical_hit'] else 0,sum(1<<i for i,k in enumerate(('two_weapon','lock_equipment','auto_battle','super_guard')) if x[k]),x['exp_base'],x['exp_inflation'],x['exp_correction'],
     e['weapon_id'],e['shield_id'],e['armor_id'],e['helmet_id'],e['accessory_id'],q,sk,len(x['skills']),x['unarmed_animation'],commands_of(x),T(CLASSES.get(x.get('class_id'),'')))+ranks(x['attribute_ranks'],32)+ranks(x['state_ranks'],64)
def terrain(x):
    return struct.pack('>hhBBH',backdrops(x['background_name']),x['damage'],min(255,x['encounter_rate']),ENUM['TerrainBushDepth'].get(x['bush_depth'],0) if 'TerrainBushDepth' in ENUM else 0,x['boat_pass']|x['ship_pass']<<1)
size={'items':struct.calcsize('>IIHBB4h4h2h4hHHhBBBBIIQHBB')+8,'skills':struct.calcsize('>IIIIHBBhBBhhHhBBII')+12,'states':struct.calcsize('>IIIIIIBBBBBBBBhhhhhhHH')+16,'attributes':16,'enemies':struct.calcsize('>IhHHHHHHHIIHBBBBHI')+96,'actors':struct.calcsize('>IIIhBBhBBHHhhh5HIIHHII')+96,'terrains':8}
heads=[table(k,size[k],f) for k,f in(('items',item),('skills',skill),('states',state),('attributes',attribute),('enemies',enemy),('actors',actor),('terrains',terrain))]
for x in J('db/troops.json'): troop(x)
TERMS='menu_save menu_equipment menu_quit new_game load_game exit_game command_item command_skill level health_points spirit_points normal_status exp_short lvl_short hp_short sp_short sp_cost attack defense spirit agility weapon shield armor helmet accessory save_game_message load_game_message file exit_game_message yes no gold possessed_items equipped_items '\
 'shop_greeting1 shop_regreeting1 shop_buy1 shop_sell1 shop_leave1 shop_buy_select1 shop_buy_number1 shop_purchased1 shop_sell_select1 shop_sell_number1 shop_sold1 shop_greeting2 shop_regreeting2 shop_buy2 shop_sell2 shop_leave2 shop_buy_select2 shop_buy_number2 shop_purchased2 shop_sell_select2 shop_sell_number2 shop_sold2 shop_greeting3 shop_regreeting3 shop_buy3 shop_sell3 shop_leave3 shop_buy_select3 shop_buy_number3 shop_purchased3 shop_sell_select3 shop_sell_number3 shop_sold3 '\
 'inn_a_greeting_1 inn_a_greeting_2 inn_a_greeting_3 inn_a_accept inn_a_cancel inn_b_greeting_1 inn_b_greeting_2 inn_b_greeting_3 inn_b_accept inn_b_cancel battle_fight battle_auto battle_escape command_attack command_defend encounter special_combat escape_success escape_failure victory defeat exp_received gold_recieved_a gold_recieved_b item_recieved attacking enemy_critical actor_critical defending observing focus autodestruction enemy_escape enemy_transform enemy_damaged enemy_undamaged actor_damaged actor_undamaged skill_failure_a skill_failure_b skill_failure_c dodge use_item hp_recovery parameter_increase parameter_decrease enemy_hp_absorbed actor_hp_absorbed resistance_increase resistance_decrease level_up skill_learned'.split()
W=J('db/terms.json'); W.update({k:v for k,v in PROJECT.get('battle',{}).get('terms',{}).items() if not W.get(k)}); to=b.add(struct.pack('>%dI'%len(TERMS),*[T(W.get(k,'')) for k in TERMS]))
# Each map's fights, and whether one may save, by what it says or the maps above it say.
def up(n,key,none):
    while n in node:
        v=node[n][key]
        if v!='parent' or not n: return v
        n=node[n]['parent_map']
    return none
rows=b''; top=max(maps)+1; BG={}
def back_of(n):
    while n in node:
        v=node[n]['background_type']
        if v in('specific','specify'): return backdrops(node[n]['background_name'])
        if v!='parent' or not n: return -2
        n=node[n]['parent_map']
    return -2
# Fights at random: a map's own, and those of the areas drawn on it, each with
# where it is and on which terrains (a bit each, those not said are allowed).
tr_=J('db/troops.json'); tr_=tr_ if isinstance(tr_,list) else tr_['troops']; TERR={x['id']:x.get('terrain_set') or [] for x in tr_}
def fight(t,r): s=TERR.get(t,[]); assert len(s)<=64; return struct.pack('>5H2xQ',t,*r,sum(1<<i for i in range(64) if i>=len(s) or s[i]))
for n in range(top):
    x=node.get(n); en=[]
    if x and n in maps:
        en=[fight(e['troop_id'],(0,0,65535,65535)) for e in x['encounters']]
        for a in node.values():
            if a['type']=='area' and a['parent_map']==n: q=a['area_rect']; en+=[fight(e['troop_id'],(q['l'],q['t'],q['r'],q['b'])) for e in a['encounters']]
    b.b+=bytes(-len(b.b)%8) if en else b''
    rows+=struct.pack('>IHHhBB',b.add(b''.join(en)) if en else 0,len(en),x['encounter_steps'] if x else 0,back_of(n),up(n,'save','allow')!='forbid',0)
mo=b.add(rows); sy_=J('db/system.json')
title=Images('Title','title')(sy_['title_name']); over=Images('GameOver','over')(sy_['gameover_name'])
b.b[:4]=b'DB01'; at=4
for o,n in heads+[(to,len(TERMS)),(mo,top)]: b.b[at:at+8]=struct.pack('>II',o,n); at+=8
b.b[at:at+4]=struct.pack('>hh',title,over); at+=4
# What the menu has: RPG Maker 2003 lets a game choose. 1 to 4 are items, skills, equipment and save; 5, a screen with all that one of them is; 8, whether a fight waits while one chooses. The rows and the order, 6 and 7, are not in this engine.
menu=[k for k in sy_['menu_commands'] if k in(1,2,3,4,5,8)] if ORIGIN==2003 else [1,2,3,4]; b.b[at:at+24]=bytes(menu[:8]+[0]*(8-len(menu[:8])))+struct.pack('>4I',*(T(W.get(k)) for k in('status','wait_on','wait_off','easyrpg_status_scene_class')))
open(OUT+'db.bin','wb').write(b.b)
names=' '.join('T_%s,'%k.upper() for k in TERMS); open(HERE+'/../src/terms.h','w').write('/* By pack_db.py: the words of the game, by RM2k\'s names. */\nenum { %s };\n'%names)

# The names of the switches, the variables and the maps, for the debug menu.
def names_(l): return {(x['id'] if isinstance(x,dict) else i):((x['name'] if isinstance(x,dict) else x) or '') for i,x in enumerate(l,1)}
sw_=J('db/switches.json'); sw_=names_(sw_ if isinstance(sw_,list) else sw_['switches']); va_=J('db/variables.json'); va_=names_(va_ if isinstance(va_,list) else va_['variables'])
blob=b''; tabs=[]
for d in(sw_,va_,{n:node[n]['name'] for n in node if n in maps}):
    t=[0]*(max(d)+1)
    for k,v in d.items(): t[k]=len(blob); blob+=v.encode('latin1','replace')[:26]+b'\0'
    tabs.append(t)
head=struct.pack('>6I',*sum(([len(t),0] for t in tabs),[])); at=len(head); h=[]
for t in tabs: h+=[len(t),at]; at+=4*len(t)
open(OUT+'debug.bin','wb').write(struct.pack('>6I',*h)+b''.join(struct.pack('>%dI'%len(t),*[x+at for x in t]) for t in tabs)+blob)

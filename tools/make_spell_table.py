"""gamedata/spells.jsonl (Census download) -> data/spells.tsv, the small table built into the app.
One line per spell name without its rank: name, icon, backdrop, duration in tenths of a second, cooldown in seconds, classes,
and whom a helpful one is cast on: s(elf), o(ne person), g(roup), r(aid). Empty if it helps nobody.
Each name keeps the entry most ranks agree on for its icon, so one odd rank cannot change the picture.
Four more columns for what weakens an enemy (texts from fetch_debuffs.py): what it does, how long in seconds, its cooldown, and seconds from tick to tick, 0 if it has none.
They are of the newest and best one of that name that is cast on enemies: a name can also be of something else, as Crippling Strike is."""
import json,re,collections,os,sys
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from fetch_debuffs import best
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')); R=re.compile(r' [IVXL]+$'); G=collections.defaultdict(list)
for l in open('gamedata/spells.jsonl',encoding='utf8'): s=json.loads(l); G[R.sub('',s['name'])].append(s)
def does(texts):
    """What it does to the enemy, in a few plain words, what helps the group most first. Empty if it does not weaken it."""
    v=[[],[],[]]; what=lambda x:x.replace(', ',' and ',1) if x.count(', ')==1 and ' and ' not in x else x
    def add(k,w):
        if w not in v[k]: v[k].append(w)
    for t in texts:
        # Only what is done to an enemy, and nothing about hate or power.
        if not re.search(r"\b(target|targets|encounter)\b",t) or re.search(r'hreat|Hate|power of',t): continue
        if m:=re.match(r'Increases (.+?) damage done to targets?\b.*? by (?:up to )?(\d[\d,]*(?:\.\d+)?)(%?)',t):
            if not m[3]: continue        # a few points more, not percent: nobody would notice
            n=f"{float(m[2].replace(',','')):.1f}".rstrip('0').rstrip('.'); k='' if m[1]=='all' else f' {what(m[1])}'; add(0,f'takes up to {n}% more{k} damage')
        elif not re.match(r'(Decreases|Reduces|Slows)\b',t): continue
        elif 'Combat Mitigation' in t or 'vs all damage' in t: add(0,'less protected')
        elif m:=re.search(r'(?:Mitigation of targets?.*?|worn armor) vs (.+?) damage',t): add(0,'less protected against '+what(m[1]))
        elif re.search(r'(Defense|Parry|Deflection)\b.* of target',t): add(0,'easier to hit')
        elif re.search(r'(Fervor|Potency|DPS|Ability Mod|Multi Attack|Crit Chance|Crit Bonus|Strikethrough|Weapon Damage|Melee Multiplier)\b.* of target',t): add(1,'hits softer')
        elif re.search(r'(Haste|Casting Speed|Reuse Speed)\b.* of target',t): add(1,'attacks slower')
        elif re.search(r'(Crushing|Slashing|Piercing|Accuracy|Disruption|Subjugation|Ordination)\b.* of target',t): add(1,'misses more')
        elif re.search(r'(WIS|INT|AGI|STR|Max Health)\b.* of target',t): add(1,'weaker')
        elif t.startswith('Slows'): add(2,'walks slower')
    v=sum(v,[]); return ', '.join(x for x in v if not(x.startswith('less protected against') and 'less protected' in v))
def beat(texts): return min([float(m[1] or 1) for t in texts if t.startswith('Inflicts') and (m:=re.search(r'every (?:([\d.]+) )?second',t))],default=0)
T=json.load(open('gamedata/enemy_texts.json',encoding='utf8')); W={k:(d,s,T[str(s['id'])]) for k,s in best().items() if (d:=does(T[str(s['id'])]))}
with open('data/spells.tsv','w',encoding='utf8',newline='\n') as f:
    for k in sorted(G):
        L=G[k]; top=max(L,key=lambda s:s.get('level',0)); ic=collections.Counter((s['icon']['id'],s['icon']['backdrop']) for s in L if s.get('level',0)==top.get('level',0)).most_common(1)[0][0]
        c=sorted({c for s in L for c in s['classes'] if c!='commoner'}); rc=float(top.get('recast_secs',0))
        f.write('\t'.join([k,str(ic[0]),str(ic[1]),str(top['duration']['max_sec_tenths']),f'{rc:g}',','.join(c),top['target_type'][:1] if top.get('beneficial') and top.get('target_type') in('self','other','group','raid') else '',*([W[k][0],f"{W[k][1]['duration']['max_sec_tenths']/10:g}",f"{float(W[k][1].get('recast_secs',0)):g}",f'{beat(W[k][2]):g}'] if k in W else [])])+'\n')
print(len(G),'names,',len(W),'weaken an enemy,',os.path.getsize('data/spells.tsv')//1024,'KB')

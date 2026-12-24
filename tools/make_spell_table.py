"""gamedata/spells.jsonl (Census download) -> data/spells.tsv, the small table built into the app.
One line per spell name without its rank: name, icon, backdrop, duration in tenths of a second, cooldown in seconds, classes,
and whom a helpful one is cast on: s(elf), o(ne person), g(roup), r(aid). Empty if it helps nobody.
Each name keeps the entry most ranks agree on for its icon, so one odd rank cannot change the picture."""
import json,re,collections,os
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')); R=re.compile(r' [IVXL]+$'); G=collections.defaultdict(list)
for l in open('gamedata/spells.jsonl',encoding='utf8'): s=json.loads(l); G[R.sub('',s['name'])].append(s)
with open('data/spells.tsv','w',encoding='utf8',newline='\n') as f:
    for k in sorted(G):
        L=G[k]; top=max(L,key=lambda s:s.get('level',0)); ic=collections.Counter((s['icon']['id'],s['icon']['backdrop']) for s in L if s.get('level',0)==top.get('level',0)).most_common(1)[0][0]
        c=sorted({c for s in L for c in s['classes'] if c!='commoner'}); rc=float(top.get('recast_secs',0))
        f.write('\t'.join([k,str(ic[0]),str(ic[1]),str(top['duration']['max_sec_tenths']),f'{rc:g}',','.join(c),top['target_type'][:1] if top.get('beneficial') and top.get('target_type') in('self','other','group','raid') else ''])+'\n')
print(len(G),'names,',os.path.getsize('data/spells.tsv')//1024,'KB')

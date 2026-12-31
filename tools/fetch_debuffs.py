"""Reads from Census what the spells cast on enemies do, for those that last 5 seconds to 10 minutes. Of each name the newest and best one.
Input: ../gamedata/spells.jsonl (fetch_spells.py). Output: ../gamedata/enemy_texts.json {id: [lines]}. Safe to stop and run again: it resumes. Prints PASS when none is missing."""
import collections,json,os,re,sys,time,urllib.request
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')); R=re.compile(r' [IVXL]+$'); O='gamedata/enemy_texts.json'
def enemy(s): return not (s.get('beneficial') and s.get('target_type') in('self','other','group','raid')) and 50<=s['duration']['max_sec_tenths']<=6000
def best():
    """name -> the spell of the highest level, and of those the one of the best tier"""
    G=collections.defaultdict(list)
    for l in open('gamedata/spells.jsonl',encoding='utf8'):
        s=json.loads(l)
        if enemy(s): G[R.sub('',s['name'])].append(s)
    return {k:max(L,key=lambda s:(s.get('level',0),s.get('tier',0),s['id'])) for k,L in G.items()}
if __name__=='__main__':
    T=json.load(open(O,encoding='utf8')) if os.path.exists(O) else {}; ids=[str(s['id']) for s in best().values()]; todo=[i for i in ids if i not in T]; fails=0
    while todo:
        some=todo[:60]
        try: d=json.load(urllib.request.urlopen('https://census.daybreakgames.com/s:example/json/get/eq2/spell/?id='+','.join(some)+'&c:show=id,effect_list&c:limit=100',timeout=40)).get('spell_list')
        except (OSError,ValueError): d=None
        if d is None:
            fails+=1; print('retry',fails,flush=True)
            if fails>25: sys.exit('FAIL: Census kept refusing; run again later to resume')
            time.sleep(min(60,10*fails)); continue
        fails=0; got={str(x['id']):[e.get('description','').strip() for e in x.get('effect_list') or []] for x in d}
        for i in some: T[i]=got.get(i,[])
        json.dump(T,open(O,'w',encoding='utf8'),ensure_ascii=False); todo=todo[60:]; print(len(todo),'left',flush=True); time.sleep(7 if todo else 0)
    print('PASS' if all(i in T for i in ids) else 'FAIL',len(ids),'spells,',sum(1 for i in ids if not T[i]),'without a text')

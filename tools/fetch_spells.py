"""Download every EQ2 spell's name, icon and timing from Census once, 2,500 at a time in id order. Safe to stop and re-run: it resumes.
Output: ../gamedata/spells.jsonl (one spell per line). Prints PASS only if the saved count matches Census's own count."""
import json,os,sys,time,urllib.request
B="https://census.daybreakgames.com/s:example/json/"; H=os.path.dirname(os.path.abspath(__file__)); O=os.path.join(H,'..','gamedata','spells.jsonl')
SHOW="id,name,icon,level,tier,type,beneficial,duration,recast_secs,cast_secs_hundredths,given_by,target_type,classes"
def get(u,to=40):
    try: return json.load(urllib.request.urlopen(B+u,timeout=to))
    except Exception as e: return {'error':repr(e)[:80]}
last=0;n=0
if os.path.exists(O):
    good=[]
    for l in open(O,encoding='utf8'):
        try: last=json.loads(l)['id']; good.append(l)
        except Exception: break                       # half-written last line from a stop
    open(O,'w',encoding='utf8').writelines(good); n=len(good); last=int(last)
size=2500; wait=12; fails=0; f=open(O,'a',encoding='utf8')
while True:
    d=get(f"get/eq2/spell/?id=%5D{last+1}&c:sort=id&c:show={SHOW}&c:limit={size}")
    L=d.get('spell_list')
    if L is None:
        fails+=1; print('retry',fails,str(d)[:90],flush=True)
        if fails>25: sys.exit('FAIL: Census kept refusing; run again later to resume')
        time.sleep(min(60,10*fails)); continue
    fails=0
    if not L: break
    ids=[int(x['id']) for x in L]
    if ids!=sorted(ids) or ids[0]<=last: sys.exit('FAIL: Census sent spells out of order')
    for x in L: x['id']=int(x['id']); x['classes']=list(x.get('classes') or {}); f.write(json.dumps(x,ensure_ascii=False,separators=(',',':'))+'\n')
    f.flush(); n+=len(L); last=ids[-1]; print(n,last,flush=True); time.sleep(wait)
for _ in range(6):
    c=get("count/eq2/spell/").get('count')
    if c is not None: break
    time.sleep(15)
print('PASS' if n==int(c or -1) else 'FAIL','saved',n,'Census says',c)

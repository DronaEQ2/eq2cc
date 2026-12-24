"""Asks Census for the effect texts of every damage spell that lasts 2 seconds to 2 minutes, its newest version, into gamedata/dots.json. tools/find_ticks.py reads them.
   python -I tools/fetch_dots.py      Stops after about a minute; run it again until it says it has them all."""
import json, os, re, time, urllib.request
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); out = os.path.join(ROOT, 'gamedata/dots.json'); roman = re.compile(r' [IVXLC]+$'); best = {}
for l in open(os.path.join(ROOT, 'gamedata/spells.jsonl'), encoding='utf8'):
    x = json.loads(l); n = roman.sub('', x['name']); k = (x.get('level', 0), x.get('tier', 0))
    if not x.get('beneficial') and k[0] <= 200 and (n not in best or k > best[n][0]): best[n] = (k, str(x['id']), x['duration']['max_sec_tenths'])
want = [i for _, i, d in best.values() if 20 <= d <= 1200]; got = json.load(open(out, encoding='utf8')) if os.path.exists(out) else {}; t0 = time.time()
while (todo := [i for i in want if i not in got][:100]) and time.time() - t0 < 60:
    try: L = json.load(urllib.request.urlopen('https://census.daybreakgames.com/s:example/json/get/eq2/spell/?id=' + ','.join(todo) + '&c:show=id,name,level,tier,duration,effect_list,classes&c:limit=120', timeout=25)).get('spell_list')
    except Exception as e: L = None; print(repr(e)[:80], flush=True)
    if L is None: time.sleep(10); continue          # refused: too many questions in a minute
    got.update({str(x['id']): x for x in L}); [got.setdefault(i, None) for i in todo]; json.dump(got, open(out, 'w', encoding='utf8')); time.sleep(6)
print('PASS' if all(i in got for i in want) else 'run it again:', sum(i in got for i in want), 'of', len(want))

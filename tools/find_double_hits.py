"""Finds the abilities that write a double cast as more plain "hits" lines instead of "multi attacks", and how many lines one normal cast has.
   python -I tools/find_double_hits.py <log file> [--write]      --write renews data/double_hits.tsv
   Two proofs are wanted for each ability:
   1. Its rate follows the certain double casts ("multi attacks") of the same person on the same day, on days when those are well below 100%.
      Without that last part Massacre got in: it always lands two hits, which looks like 98% next to somebody who doubles 98% of the time.
   2. Census describes it as a direct attack: "Inflicts 1 - 2 melee damage on target", without a full stop. Lines with a full stop are spell damage
      and ticks, and double as "multi attacks". The descriptions are kept in gamedata/effects.json (not in git). It only asks Census for new names."""
import collections, json, os, re, subprocess, sys, time, urllib.request
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); LOG = os.path.abspath(sys.argv[1]); ME = re.search(r'eq2log_(\w+)', LOG)[1]
P = {p['name']: p['class'] for l in subprocess.run([os.path.join(ROOT, 'target/release/examples/dump.exe'), LOG, 'all'], capture_output=True, cwd=ROOT, check=True).stdout.decode('utf8').splitlines() for p in json.loads(l)['players']}
HIT = re.compile(r"^(YOUR|\S+?(?: \S+)??'s?) (.+?) (hits|multi attacks) (.+?) for (?:a (?:\w+ )?critical of )?[\d,.]+[KMBTQ]?"); KILL = re.compile(r'^.+ killed (.+)\.$')
use = collections.defaultdict(lambda: [0, 0]); dead = set()
for raw in open(LOG, 'rb'):
    if raw[:1] != b'(' or not raw[1:11].isdigit(): continue
    s = raw[raw.find(b'] ') + 2:].rstrip().decode('utf8', 'replace'); t = int(raw[1:11])
    if s[:1] == '\\': continue
    if m := HIT.match(s):
        who = ME if m[1] == 'YOUR' else re.sub(r"'s?$", '', m[1])
        if who in P and not m[2].startswith(('shadow', 'puppet')): use[who, m[2], m[4], t][m[3] != 'hits'] += 1
    elif k := KILL.match(s): dead.update((k[1], t + i) for i in range(-2, 2))
by = collections.defaultdict(lambda: collections.defaultdict(collections.Counter)); allm = collections.Counter(); seen = collections.Counter()
for (w, a, d, t), (h, m) in use.items():
    if (d, t) in dead: continue
    by[w, a][t // 86400][h, m] += 1; seen[w, a] += 1; allm[w, a] += m > 0
# Certain: abilities whose uses are nearly all exactly 1+0 or 1+1 or 0+1, with doubles seen.
sure = collections.defaultdict(lambda: [0, 0])
for (w, a), days in by.items():
    c = sum(days.values(), collections.Counter()); n = sum(c.values())
    if n >= 30 and c[1, 1] > n * .2 and c[1, 0] + c[1, 1] + c[0, 1] > n * .95:
        for d, k in days.items(): sure[w, d][0] += k[1, 1]; sure[w, d][1] += sum(k.values())
rows = []
for (w, a), days in by.items():
    if seen[w, a] < 20: continue
    for n in (1, 2, 3):
        got = exp = N = fit = 0; lo = [0, 0, 0]; hi = [0, 0, 0]
        for d, k in days.items():
            D, S = sure.get((w, d), (0, 0))
            if S < 15: continue
            r = D / S; c = {x: v for x, v in k.items() if x[1] == 0}; u = sum(c.values()); dbl = sum(v for (h, _), v in c.items() if h > n)
            got += dbl; exp += r * u; N += u; fit += sum(v for (h, _), v in c.items() if h in (n, 2 * n))
            side = lo if r < .7 else hi; side[0] += dbl; side[1] += u; side[2] += r * u
        if N >= 20 and fit > N * .8 and got > N * .2: rows.append((abs(got - exp) / N, P[w], a, n, N, got / N, exp / N, lo, hi, allm[w, a], fit / N))
FILE = os.path.join(ROOT, 'gamedata/effects.json'); known = {s['name']: s for s in json.load(open(FILE))} if os.path.exists(FILE) else {}
plain = lambda n: re.sub(r' [IVXL]+$', '', n); need = {r[2] for r in rows if r[0] < .2} - {plain(n) for n in known}; best = {}
if need:
    for l in open(os.path.join(ROOT, 'gamedata/spells.jsonl'), encoding='utf8'):
        d = json.loads(l); n = plain(d.get('name', '')); k = (bool(d.get('classes')), d.get('level', 0), d.get('tier', 0))
        if n in need and (n not in best or k > best[n][0]): best[n] = (k, d['id'])
ids = [str(i) for _, i in best.values()]
for i in range(0, len(ids), 45):
    for _ in range(6):
        try: L = json.load(urllib.request.urlopen('https://census.daybreakgames.com/s:example/json/get/eq2/spell/?id=' + ','.join(ids[i:i + 45]) + '&c:limit=60&c:show=id,name,level,type,effect_list,recast_secs', timeout=25)).get('spell_list')
        except OSError: L = None
        if L is not None: known.update((s['name'], s) for s in L); break
        time.sleep(8)
if ids: json.dump(list(known.values()), open(FILE, 'w'))
direct = {plain(n) for n, s in known.items() if any(re.search(r'Inflicts .* damage on (target|targets in Area of Effect|target encounter)$', e['description']) for e in s.get('effect_list', []))}
direct |= {'Shadow Step'}       # Census lists it without any description; 1,029 uses follow the certain ones on every day
yes = collections.defaultdict(list)
print('ability | class | lines per cast | on days with a certain rate below 70%: doubled, uses, expected | on other days | verdict')
for gap, cl, a, n, N, got, exp, lo, hi, multi, fit in sorted(rows, key=lambda r: (r[1], r[2], r[3])):
    if gap > .2: continue
    why = 'no direct attack in Census' if a not in direct else 'every double also writes a multi attack' if multi > N * 2 else 'never seen at a rate below 70%' if lo[1] < 8 else 'does not follow' if abs(lo[0] - lo[2]) > lo[1] * .2 + 1 else ''
    if not why: yes[a].append((N, n))
    print(f"{a:28}{cl:12}{n}  {lo[0]:4} {lo[1]:4} {lo[2]:6.0f}   {hi[0]:4} {hi[1]:4} {hi[2]:6.0f}   {why or 'YES'}")
print(len(yes), 'abilities')
if '--write' in sys.argv:
    with open(os.path.join(ROOT, 'data/double_hits.tsv'), 'w', encoding='utf8', newline='\n') as f: f.writelines(f'{a}\t{max(v)[1]}\n' for a, v in sorted(yes.items()))

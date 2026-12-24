"""Counts ticks and casts again straight from the raw log, of damage and of heals, and compares every number with the meter's.
   What does damage and heals with the same ticks must also have about as many casts on both sides.
   python -I tools/check_ticks.py <log file> [fights of at least so many seconds, 60]      Prints PASS or FAIL, or that the log holds too little."""
import bisect, collections, json, os, re, subprocess, sys
LOG = os.path.abspath(sys.argv[1]); LEAST = int(sys.argv[2]) if len(sys.argv) > 2 else 60; ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); ME = re.search(r'eq2log_(\w+)', LOG)[1]
F = [f for f in map(json.loads, subprocess.run([os.path.join(ROOT, 'target/release/examples/dump.exe'), LOG, 'all'], capture_output=True, cwd=ROOT, check=True).stdout.decode('utf8').splitlines()) if f['secs'] >= LEAST]
# How long a spell works comes from the meter, which learned it: here only the counting is checked. What it learned is checked by crates/parser/tests/learn.rs.
OVER = [{a: (s, n) for a, s, n in f['over']} for f in F]; over = set().union(*OVER)
start = [f['start'] for f in F]; HIT = re.compile(r"^(YOUR|[A-Z][a-z]+(?:'s|')) (.+?) (hits?|multi attacks?) (.+?) (?:for|but fail)"); MISS = re.compile(r"^(YOU|[A-Z][a-z]+) (?:try|tries) to \w+ (.+?) with (.+?), but "); DEAD = re.compile(r'^(.+?) (?:has|have) killed (.+)\.$')
who = lambda s: ME if s in ('YOU', 'YOUR') else re.sub("'s?$", '', s)
sec = [collections.defaultdict(dict) for _ in F]; lost = [set() for _ in F]; dead = [set() for _ in F]
for raw in open(LOG, 'rb'):
    if not (b'hit' in raw or b'multi attack' in raw or b', but ' in raw or b' killed ' in raw): continue
    t = int(raw[1:11]) if raw[:1] == b'(' and raw[1:11].isdigit() else 0; i = bisect.bisect_right(start, t) - 1
    if i < 0 or t >= start[i] + F[i]['secs'] + 1: continue
    s = raw[raw.find(b'] ') + 2:].rstrip().decode('utf8', 'replace'); m = HIT.match(s)
    if m and m[2] in over: x = sec[i][who(m[1]), m[2], m[4]]; x[t] = x.get(t, False) or m[3][0] == 'm'; continue
    m = MISS.match(s)
    if m and m[3] in over: lost[i].add((who(m[1]), m[3], m[2], t)); continue
    m = DEAD.match(s)
    if m: dead[i].add((m[2], t))
same = collections.Counter(); bad = []; seen = collections.Counter()
for i, f in enumerate(F):
    ours = {(d['player']['name'], r['name']): r for d in f['details'] for r in d['damage_out'] if r['name'] in OVER[i]}; runs = collections.defaultdict(list); foes = collections.defaultdict(set)
    for (w, a, x), ts in sec[i].items():
        if (w, a) not in ours: continue
        last = None
        for t in sorted(ts):
            state = None if (w, a, x, t) in lost[i] or (x, t) in dead[i] else ts[t]
            if last and t - last[2] <= 7 and t - last[0] <= OVER[i][a][0] and (state is None or last[3] is None or last[3] == state): last[1] += 1; last[2] = t; last[3] = state if last[3] is None else last[3]
            else: last = [t, 1, t, state]; runs[w, a].append(last)
    for k, r in ours.items():
        if not OVER[i][k[1]][1]:
            if r['ticks']: bad.append((k, 'shown, but not known well enough'))
            continue
        R = sorted(runs[k], key=lambda x: x[0]); at = -9; casts = 0
        for x in R: casts += x[0] - at > 1; at = x[0]
        mine = (sum(x[1] for x in R), casts, sorted(x[1] for x in R)); t = r['ticks']; its = (t['ticks'], t['casts'], sorted(n for _, n in t['each'])) if t else (0, 0, [])
        seen[k[1]] += its[0]
        if mine == its: same['same'] += 1
        else: bad.append((f['title'], f['start'], k, 'log', mine[:2], 'meter', its[:2]))
print('damage:', len(F), 'fights,', same['same'], 'numbers of ticks and casts the same,', len(bad), 'not;', sum(seen.values()), 'ticks of', sum(1 for a in seen if seen[a]), 'abilities'); [print('  ', b) for b in bad[:12]]
ok = same['same'] > 100 and len(bad) <= .01 * same['same']
mend = {f[0]: (int(f[1]), int(f[2]), f[3]) for f in (l.rstrip('\n').split('\t') for l in open(os.path.join(ROOT, 'data/heal_ticks.tsv'), encoding='utf8'))}; HEAL = re.compile(r"^(YOUR|[A-Z][a-z]+(?:'s|')) (.+?) heals (.+?) for ")
got = [collections.defaultdict(list) for _ in F]
# A heal can also put up a ward (Torpor, from 23 Dec 2026): what that takes is in the same row of the meter, but it is no tick.
WARD = re.compile(r"^(YOUR|[A-Z][a-z]+(?:'s|')) (.+?) absorbs .+? points? of damage "); wards = [collections.Counter() for _ in F]
for raw in open(LOG, 'rb'):
    if b' absorbs ' in raw and raw[:1] == b'(':
        t = int(raw[1:11]); i = bisect.bisect_right(start, t) - 1; m = WARD.match(raw[raw.find(b'] ') + 2:].decode('utf8', 'replace'))
        if i >= 0 and t <= start[i] + F[i]['secs'] and m and m[2] in mend: wards[i][who(m[1]), m[2]] += 1
    if b' heals ' not in raw or raw[:1] != b'(': continue
    t = int(raw[1:11]); i = bisect.bisect_right(start, t) - 1
    if i < 0 or t >= start[i] + F[i]['secs'] + 30: continue                    # heals just after the last blow still belong to the fight
    m = HEAL.match(raw[raw.find(b'] ') + 2:].decode('utf8', 'replace'))
    if m and m[2] in mend: got[i][who(m[1]), m[2]].append((t, '' if mend[m[2]][2] == 'all' else m[3]))
good, wrong, both, off, late, seen = 0, [], [0, 0], 0, 0, collections.Counter()
for i, f in enumerate(F):
    for d in f['details']:
        for r in d['heal_out']:
            if r['name'] not in mend or r['pet']: continue
            l = OVER[i].get(r['name'], (0, 0)); secs = l[0] if l[1] else 0 if r['name'] in f['wrong'] else mend[r['name']][0]
            if not secs:
                if r['ticks']: wrong.append((r['name'], 'shown, but the ticks come differently'))
                continue
            w, a = d['player']['name'], r['name']; first = []; n = 0
            heals = r['hits'] - wards[i][w, a]; mine = got[i][w, a][:max(heals, 0)]; late = max(late, mine[-1][0] - start[i] - f['secs'] if mine else 0) if len(mine) == heals else 99       # exactly the heals the meter counted
            for on in {x for _, x in mine}:
                ts = {t for t, x in mine if x == on}
                n += len(ts); begun = -999
                for t in sorted(ts):
                    if t - begun > secs: begun = t; first.append(t)
            first.sort(); casts = sum(1 for k, t in enumerate(first) if not k or t - first[k - 1] > 1); t = r['ticks']; its = (t['ticks'], t['casts']) if t else (0, 0); seen[a] += its[0]
            if its == (n, casts): good += 1
            else: wrong.append((f['title'], w, a, 'log', (n, casts), 'meter', its))
            o = next((q['ticks'] for q in d['damage_out'] if q['name'] == a and q['ticks']), None)
            if o and mend[a][2] == 'all': both[0] += o['casts']; both[1] += 1; off += abs(o['casts'] - its[1])
print('heals:', good, 'the same,', len(wrong), 'not; the last one', late, 's after the last blow;', dict(seen.most_common(9))); [print('  ', b) for b in wrong[:8]]
print('casts of what damages and heals:', both[0], 'by the damage in', both[1], 'fights, the heals are', off, 'off')
if len(bad) + same['same'] <= 100 or good + len(wrong) < 5: print('TOO LITTLE in this log to tell:', len(bad) + len(wrong), 'not the same'); sys.exit(1)
print('PASS' if ok and good >= 5 and len(wrong) <= .02 * good and late <= 12 and off <= .15 * max(both[0], 1) else 'FAIL')

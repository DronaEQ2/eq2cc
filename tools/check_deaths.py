"""Checks every death recap against a second, separate reading of the raw log.
   python -I tools/check_deaths.py <log file>
   For each death in our fights: killer, and per second what got through, was absorbed, was healed, and the number of hits. Prints PASS or FAIL."""
import bisect, collections, json, os, re, subprocess, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); LOG = os.path.abspath(sys.argv[1]); ME = re.search(r'eq2log_(\w+)', LOG)[1]
fights = [json.loads(l) for l in subprocess.run([os.path.join(ROOT, 'target/release/examples/dump.exe'), LOG, 'all'], capture_output=True, cwd=ROOT, check=True).stdout.decode('utf8').splitlines()]
U = {'': 1, 'K': 1e3, 'M': 1e6, 'B': 1e9, 'T': 1e12, 'Q': 1e15}; val = lambda a, u: float(a.replace(',', '')) * U[u]
W = []
for raw in open(LOG, 'rb'):
    if raw[:1] == b'(' and raw[1:11].isdigit():
        s = raw[raw.find(b'] ') + 2:].rstrip().decode('utf8', 'replace')
        if s[:1] != '\\': W.append((int(raw[1:11]), s))
T = [w[0] for w in W]; channelers = {}
for t, s in W:
    if ' reduces the damage from ' in s: channelers.setdefault(ME if s.startswith('YOU') else s.split(' ')[0], t)
KILL = re.compile(r'^(?:(.+) has|You have) killed (.+)\.$'); ALAS = re.compile(r'^Alas, (.+?) (?:has|have) died')
def recap(i, who, friends, floor):
    """The 11 seconds up to line i, backwards in the log no further than line `floor`: the start of the fight or their last death. The game sometimes writes your name instead of YOU."""
    me = who == ME; q = '(?:YOU|you|' + ME + ')' if me else re.escape(who); own = '(?:YOURSELF|YOU|' + ME + ')' if me else re.escape(who); out = [[0, 0, 0, 0] for _ in range(11)]; t0 = W[i][0]; pend = (0, 0.0)
    for j in range(max(bisect.bisect_left(T, t0 - 10), floor), i):
        t, s = W[j]; a = out[10 - (t0 - t)]
        m = re.search(r' absorbs ([\d,.]*\d)([KMBTQ]?) points? of damage from being done to ' + own + r'(?: with |\.)', s) or re.search(r' reduces? the damage from .* to ' + own + r' by ([\d,.]*\d)()\.$', s)
        if m: pend = (t, val(*m.groups()) + (pend[1] if pend[0] == t else 0)); continue
        if re.search(r' (?:slash(?:es)?|pierces|crushes|zaps|smites|confounds|burns|freezes|poisons|diseases) ' + q + ' draining ', s): pend = (0, 0); continue
        m = re.search(r' heals? ' + own + r' for (?:a (?:\w+ )?critical of )?([\d,.]*\d)([KMBTQ]?) hit points?', s)
        if m: a[2] += val(*m.groups()); continue
        m = re.match(r'^(.+?) (?:hits?|multi attacks?|flurr\w+|aoe attacks?) ' + q + r' (?:for (?:a (?:\w+ )?critical of )?(.+) damage\.$|but fails? to inflict)', s); area = None
        if not m: area = re.match('^' + q + r' (?:is|are) hit (?:by .+? )?for (?:a (?:\w+ )?critical of )?([\d,.]+[KMBTQ]? .+) damage\.$', s)
        if not m and not area: continue
        src, dmg = (m[1], m[2]) if m else ('', area[1]); parts = re.findall(r'([\d,.]*\d)([KMBTQ]?) ([a-z]+)', dmg or '')
        if m and [p[2] for p in parts][:1] == ['focus'] and "'s " not in src and channelers.get(who, 1e18) <= t: continue
        stop, pend = (pend[1] if pend[0] == t else 0), (0, 0)
        if src.startswith('YOU') or any(src == f or src.startswith((f + "'s ", f + "' ")) for f in friends): continue      # what a friend did does not count, but it used up the ward
        a[0] += sum(val(x, u) for x, u, _ in parts); a[1] += stop; a[3] += 1
    return out
n = collections.Counter(); bad = []; near = lambda a, b: abs(a - b) <= max(abs(a), abs(b)) * 1e-9 + .01
for f in fights:
    friends = {p['name'] for p in f['players']}; lo, hi = bisect.bisect_left(T, f['start']), bisect.bisect_right(T, f['start'] + f['secs'] + 6)
    mine = []                                                        # line, who, by whom. All lines about one of us, a second apart at most, are the same death
    for i in range(lo, hi):
        m = KILL.match(W[i][1]); a = None if m else ALAS.match(W[i][1])
        if not m and not a: continue
        who = m[2] if m else a[1]; who = ME if who in ('you', 'YOU') else who
        if who not in friends: continue
        by = (m[1] or ME) if m else 'Unknown'; twin = next((k for k in range(len(mine) - 1, -1, -1) if mine[k][1] == who), None)
        if twin is not None and W[i][0] - W[mine[twin][0]][0] <= 1:
            n['one more line for a death', ''] += 1
            if m and mine[twin][2] == 'Unknown': mine[twin] = (i, who, by)
            continue
        mine.append((i, who, by))
    ours = [dict(r, who=d['player']['name']) for d in f['details'] for r in d['recaps']]
    listed = sorted((d['at'], d['who']) for d in f['died'])
    if listed != sorted((r['at'], r['who']) for r in ours) or len(listed) != f['deaths']: bad.append(('list and recaps differ', f['title'], f['start']))
    prev = {}; log = []
    for i, who, by in mine:
        n['without a killer' if by == 'Unknown' else 'with a killer', ''] += 1; log.append((W[i][0] - f['start'], who, by, recap(i, who, friends, prev.get(who, lo)))); prev[who] = i + 1
    if sorted((a, w) for a, w, *_ in log) != listed: bad.append(('other deaths in the log', f['title'], f['start'], log and log[0][:3], listed[:3])); n['fight', 'WRONG'] += 1
    for at, who, by, secs in log:
        r = next((r for r in ours if r['who'] == who and r['at'] == at), None)
        if not r: continue
        n['deaths', 'compared'] += 1; n['killer', 'same' if r['by'] == by else 'WRONG'] += 1
        for k, (a, b) in enumerate(zip(secs, r['seconds'])):
            ok = near(a[0], b['through']) and near(a[1], b['stopped']) and near(a[2], b['healed']) and a[3] == b['hits']; n['second', 'same' if ok else 'WRONG'] += 1
            if not ok: bad.append((f['title'], who, at, k - 10, [f'{x:.4g}' for x in a], [f"{b[x]:.4g}" for x in ('through', 'stopped', 'healed', 'hits')]))
        got, stop = sum(s['through'] for s in r['seconds']), sum(s['stopped'] for s in r['seconds'])
        n['lists add up', 'same' if near(got, sum(h['through'] for h in r['hits'])) and near(stop, sum(h['total'] for h in r['help'] if h['ward'])) and near(sum(s['healed'] for s in r['seconds']), sum(h['total'] for h in r['help'] if not h['ward'])) else 'WRONG'] += 1
        n['final hit in the log' if r['last'] else 'final hit not in the log', ''] += 1
for k in sorted(n): print(f'{n[k]:7} {k[0]} {k[1]}')
for b in bad[:14]: print('  ', *b)
ok = not bad and n['deaths', 'compared'] and not any(k[1] == 'WRONG' for k in n); print('\nPASS' if ok else '\nFAIL'); sys.exit(not ok)

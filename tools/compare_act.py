"""Compares our fights with ACT's, person by person and ability by ability.
   python -I tools/compare_act.py <ACT's fights> <the same log file>
   The fights come out of ACT itself: see tools/ActDump.cs.
Every difference must have a known reason, or this prints FAIL."""
import bisect, collections, datetime, json, os, re, subprocess, sys
ACT, LOG = map(os.path.abspath, sys.argv[1:3]); ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); LEAST = int(sys.argv[3]) if len(sys.argv) > 3 else 30
UNIT = {'': 1, 'K': 1e3, 'M': 1e6, 'B': 1e9, 'T': 1e12, 'Q': 1e15}
epoch = lambda s: int(datetime.datetime.fromisoformat(s).timestamp())
near = lambda a, b: abs(a - b) <= max(abs(a), abs(b)) * 1e-6 + 1
ours = [json.loads(l) for l in subprocess.run([os.path.join(ROOT, 'target/release/examples/dump.exe'), LOG, 'all'], capture_output=True, cwd=ROOT, check=True).stdout.decode('utf8').splitlines()]
acts = [f for f in (json.loads(l) for l in open(ACT, encoding='utf8')) if f['start'] and f['end']]
n = collections.Counter(); bad = collections.defaultdict(list)
def check(kind, a, b, where, why=()):
    if near(a, b): n[kind, 'same'] += 1; return True
    for reason, ok in why:
        if ok(): n[kind, reason] += 1; return False
    n[kind, 'DIFFERENT'] += 1; bad[kind].append((abs(a - b) / max(abs(a), abs(b)), f'ours {a:.6g} ACT {b:.6g}', *where)); return False
W = []
for raw in open(LOG, 'rb'):
    if raw[:1] == b'(' and raw[1:11].isdigit(): W.append((int(raw[1:11]), raw[raw.find(b'] ') + 2:].rstrip().decode('utf8', 'replace')))
TIMES = [w[0] for w in W]; ME = re.search(r'eq2log_(\w+)', LOG)[1]
span = lambda a, b: W[bisect.bisect_left(TIMES, a):bisect.bisect_right(TIMES, b)]
def by(s): m = re.match(r"(YOU|YOUR|[A-Z][a-z]+)(?='s |s' |' | )", s); return ME if m and m[1] in ('YOU', 'YOUR') else m[1] if m else ''
def blow(s): return s[:1] != '\\' and ' is hit ' not in s and ' are hit ' not in s and (s.endswith('damage.') and bool(re.search(r' (hits?|multi attacks?|flurr\w+|aoe attacks?) ', s)) or ', but ' in s and (' tries to ' in s or ' try to ' in s) or ' hate ' in s and ' with ' in s or ' draining ' in s)
def amount(s): return sum(float(a.replace(',', '')) * UNIT[u] for a, u in re.findall(r'(?:for|of|and|,) ([\d,.]*\d)([KMBTQ]?) [a-z]+', s))
def healed(s): m = re.search(r' absorbs ([\d,.]*\d)([KMBTQ]?) point| (?:for|critical of) ([\d,.]*\d)([KMBTQ]?) hit point| by ([\d,.]*\d)()\.$', s); a, u = [g for g in m.groups() if g is not None][:2]; return float(a.replace(',', '')) * UNIT[u]
is_heal = lambda s: s[:1] != '\\' and (' heals ' in s and 'hit point' in s or ' absorbs ' in s and 'being done to' in s or ' the damage from ' in s)
HIT = re.compile(r"^(.+?) (?:hits?|multi attacks?|flurr\w+|aoe attacks?) (.*?) (?:for (.+) damage\.|but fails? to inflict)"); BY = re.compile(r'^(\w+) (?:is|are) hit (by .+?|)\s*for (.+) damage\.')
person = lambda x: ME if x in ('YOU', 'YOUR', 'YOURSELF') else x
CHANNELER = {}                                          # who, and since when we know
for t, s in W:
    if ' reduces the damage from ' in s and s[:1] != '\\': CHANNELER.setdefault(person(s.split(' ')[0]), t)
def taken(L, act, us):
    """Damage taken in full, added up from the log lines: by ACT's rule or by ours."""
    out = collections.Counter(); ward = {}; cut = {}; helper = ('', 0)
    def note(slot, who, t, v):
        old = slot.get(who, (0, 0))
        if act and who not in slot: slot.clear()        # ACT remembers one person at a time
        slot[who] = (t, v + (old[1] if old[0] == t else 0))
    def use(slot, who, t):
        x = slot.get(who, (0, 0))
        if x[0] == t: slot.pop(who); return x[1]
        return 0
    for t, s in L:
        if s[:1] == '\\': continue
        if ' absorbs ' in s and 'being done to' in s: note(ward, person(re.search(r'done to (.+?)(?: with |\.)', s)[1]), t, healed(s)); continue
        if ' the damage from ' in s: x = re.match(r'(\w+) .* to (.+) by [\d,.]+$', s.rstrip('.')); helper = (person(x[1]), t); note(cut, person(x[2]), t, healed(s)); continue
        d = re.match(r"^(.+?'s?|YOUR) .+ (?:slash(?:es)?|pierces|crushes|zaps|smites|confounds|burns|freezes|poisons|diseases) (.+?) draining ", s)
        if d: use(ward, person(d[2]), t); use(cut, person(d[2]), t); continue        # it stopped power, not a hit
        m = BY.match(s) if ' is hit ' in s or ' are hit ' in s else None
        if m:
            if act and not m[2]: continue                # "is hit for 5 falling damage": ACT has no pattern for it
            who, frm, dmg = person(m[1]), '?', m[3]
        else:
            m = HIT.match(s) if s.endswith('damage.') else None
            if not m: continue
            frm, who, dmg = by(s) if by(s) in us else m[1], person(m[2]), m[3]
        kinds = re.findall(r'\d[KMBTQ]? ([a-z]+)', dmg or '')
        if kinds == ['focus'] or (not act and kinds[:1] == ['focus'] and "'s " not in m[1]):
            if act and helper == (who, t) and any(v[0] == t and v[1] > 0 for v in cut.values()): continue
            if not act and CHANNELER.get(who, 1e18) <= t and frm != '?': continue
        if act and frm == who: continue
        if not act and frm in us: use(cut, who, t); use(ward, who, t); continue        # a ward can stop what a friend or they themselves did
        a, w = use(cut, who, t), use(ward, who, t); base = amount(' for ' + dmg) if dmg else 0
        out[who] += base + (w if act and w and dmg else a + w)        # with both, ACT's sum starts over at the ward
    return out
# Double casts: the lines with "multi attacks" of each person and ability, over the whole file. ACT has no percentage of its own to compare with.
multi = [collections.Counter(), collections.Counter()]; plain = {l.split('\t')[0] for l in open(os.path.join(ROOT, 'data/double_hits.tsv'), encoding='utf8')}; seen = set()
for f in acts:
    for p in f['people']:
        for a, x in p['kinds'].get('Skill/Ability (Out)', {}).items():
            if len(x) > 9: multi[1][person(p['name']), a] += x[9]; seen.add((person(p['name']), a))        # older files of ActDump.cs do not have it
for f in ours:
    for d in f['details']:
        for r in d['damage_out']:
            if not r['auto'] and not r['pet'] and r['name'] not in plain: multi[0][d['player']['name'], r['name']] += r['doubles']
for k in multi[0]:
    if k in seen: check('double casts', multi[0][k], multi[1][k], k)
starts = [f['start'] for f in ours]
for f in acts:
    s, e = epoch(f['start']), epoch(f['end'])
    if e - s < LEAST: continue
    n['fights', 'ACT has'] += 1
    i = bisect.bisect_left(starts, s - 600); near_by = [o for o in ours[i:] if o['start'] <= e and o['start'] + o['secs'] >= s]
    if not near_by and not any(re.match(r'YOUR? .*(hit|attack|flurr).* for ', t) and t.endswith('damage.') for _, t in span(s, e)): n['fights', 'we did no damage, so ours leaves it out'] += 1; continue
    if not near_by: n['fights', 'DIFFERENT'] += 1; bad['no fight'].append((1, f['title'], f['secs'], f['start'], [p['name'] for p in f['people']][:5])); continue
    o = max(near_by, key=lambda o: min(o['start'] + o['secs'], e) - max(o['start'], s))
    ds, de = o['start'] - s, o['start'] + o['secs'] - e
    us = {p['name'] for p in o['players']}; end = o['start'] + o['secs']; own = lambda t: by(t) in us or any(t.startswith(u) for u in us)
    mine = lambda t: any(re.search(rf'(?<![A-Za-z]){re.escape(x)}(?![a-z])', t) for x in us) or re.search(r'\bYOUR?\b', t)
    # We stop or start at a break of more than 6 s between our own blows. ACT goes on if strangers fight nearby.
    apart = (ds > 0 and not any(blow(t) and mine(t) for _, t in span(o['start'] - 6, o['start'] - 1))) or (de < 0 and not any(blow(t) and mine(t) for _, t in span(end + 1, end + 6)))
    last = de > 0 and ds == 0 and not any(blow(t) and own(t) and ' hate ' not in t for _, t in span(e + 1, end))
    if (ds or de) and last: n['times', "ACT stops at our side's last blow, we stop at anyone's"] += 1; continue
    if (ds or de) and apart: n['times', 'ACT counts strangers nearby'] += 1; continue
    # The game itself stopped: not one line for some seconds where ACT cut. We go on, because the same enemy was still alive.
    hole = lambda t, way: not span(t + 1, t + 5) if way > 0 else not span(t - 5, t - 1)
    if (ds or de) and ds <= 0 <= de and (not ds or hole(s, -1)) and (not de or hole(e, 1)): n['times', 'the game had stopped, ACT makes two fights of it'] += 1; continue
    if ds or de: n['times', 'DIFFERENT'] += 1; bad['times'].append((max(abs(ds), abs(de)), f['title'], e - s, 'start', ds, 'end', de, f['start'])); continue
    n['times', 'same'] += 1
    n['title', 'same' if o['title'] == f['title'] else 'DIFFERENT'] += 1
    if o['title'] != f['title']: bad['title'].append((0, o['title'], f['title'], f['boss'], o['secs']))
    A = {p['name']: p for p in f['people']}
    L = span(o['start'], end); first = next((i for i, (_, t) in enumerate(L) if blow(t)), 0); full = span(o['start'], end + 6)
    as_act, as_ours = taken(full[first:], True, us), taken(full, False, us)
    for p, d in zip(o['players'], o['details']):
        a = A.get(p['name']); w = (p['name'], f['title'], o['secs'], o['start'])
        if a is None: n['person', 'only in ours'] += 1; bad['person'].append((0, *w, p['damage'], p['healing'])); continue
        name = p['name']; gone = lambda ab='': sum(amount(t) for _, t in L if t.endswith('damage.') and re.search(r' (hits?|multi attacks?|flurr\w+|aoe attacks?)  for ', t) and by(t) == name and ab in t.lower())
        early = lambda ab='': sum(healed(t) for _, t in L[:first] if is_heal(t) and by(t) == name and ab in t.lower())
        to = lambda t: (lambda m: m and (ME if m[1] in ('YOU', 'YOURSELF') else m[1]))(re.search(r'(?:heals|done to|to) (\w+)(?: for| with|\.| by)', t.split(' absorbs ')[-1])) == name
        why_d = [('a hit on a vanished mob, which ACT cannot read', lambda: near(p['damage'] - gone(), a['damage']))]; why_h = [('a ward or heal written just before the first blow', lambda: near(p['healing'] - early(), a['healed']))]
        why_r = [('a ward or heal written just before the first blow', lambda: near(p['healed'] - sum(healed(t) for _, t in L[:first] if is_heal(t) and to(t)), a['heals_taken']))]
        check('damage', p['damage'], a['damage'], w, why_d); check('healing', p['healing'], a['healed'], w, why_h); check('healing received', p['healed'], a['heals_taken'], w, why_r); check('deaths', p['deaths'], a['deaths'], w)
        off = sum(1 for _, t in L if ' dispels ' in t and by(t) == name); check('cures', p['det'] + p['curse'], a['cures'], w, [('ACT adds buffs taken off mobs', lambda: p['det'] + p['curse'] + off == a['cures'])])
        if near(p['taken'], a['taken']): n['damage taken', 'same'] += 1
        else:
            k1, k2 = near(as_act[name], a['taken']), near(as_ours[name], p['taken'])
            k = 'both follow their own rule, checked against the log' if k1 and k2 else 'ours matches the log, ACT is off its own rule' if k2 else 'DIFFERENT'; n['damage taken', k] += 1
            if k == 'DIFFERENT': bad['damage taken'].append((abs(p['taken'] - as_ours[name]) / max(p['taken'], 1), f"ours {p['taken']:.6g} log {as_ours[name]:.6g} | ACT {a['taken']:.6g} log {as_act[name]:.6g}", *w))
            elif not k1: bad['ACT off its own rule'].append((abs(as_act[name] - a['taken']) / max(a['taken'], 1), f"ACT {a['taken']:.6g} log {as_act[name]:.6g}", *w))
        # Abilities. A plain attack is "auto attack" here and named after the weapon in ACT.
        for ka, rows, kind in (('Skill/Ability (Out)', d['damage_out'], 'ability'), ('Healed (Out)', d['heal_out'], 'heal')):
            T = {k.lower(): v for k, v in a['kinds'].get(ka, {}).items() if k != 'All'}
            for r in rows:
                if r['auto'] or r['total'] == 0: continue
                t = T.get({'interception': 'channeler pet'}.get(r['name'].lower(), r['name'].lower()))
                if t is None and kind == 'heal' and near(r['total'], early({'interception': 'reduces the damage'}.get(r['name'].lower(), r['name'].lower()))): n['heal in ACT', 'missing: all of it was written just before the first blow'] += 1; continue
                if t is None: n[kind + ' in ACT', 'missing'] += 1; bad[kind + ' missing'].append((r['total'], r['name'], *w)); continue
                w2 = (r['name'], *w)
                if check(kind + ' total', r['total'], t[0], w2, [('same reasons as above', lambda: near(r['total'] - (gone if kind == 'ability' else early)({'interception': 'reduces the damage'}.get(r['name'].lower(), r['name'].lower())), t[0]))]):
                    check(kind + ' crits', round(r['crit'] * r['hits'] / 100), t[3], w2); check(kind + ' max', r['max'], t[7], w2); check(kind + ' hits', r['hits'], t[2], w2)
for k in sorted(n): print(f'{n[k]:7} {k[0]}: {k[1]}')
for k, v in bad.items():
    v.sort(key=lambda x: -x[0]); print('\n' + k); [print('  ', *(f'{y:.3g}' if isinstance(y, float) else y for y in x)) for x in v[:7]]

wrong = [k for k in n if k[1] in ('DIFFERENT', 'only in ours', 'missing') and k[0] != 'title']; print('\nFAIL' if wrong else '\nPASS', *wrong); sys.exit(bool(wrong))

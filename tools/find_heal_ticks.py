"""Which heals work over time, how many seconds one cast lasts and how many ticks it has.
   python -I tools/find_heal_ticks.py <log file> [more logs] [--write]     --write renews data/heal_ticks.tsv: ability, seconds, ticks, one or all (whom it heals)
   A log cannot tell this alone: a tick on somebody at full health is not written (115,941 heals, none for 0). So it starts from the game's own words,
   "Heals ... instantly and every 4 seconds", in gamedata/heals.json: {id: spell with effect_list}, from Census, the newest version of each spell.
   What does damage with the same ticks the meter learns by itself, and then that counts: Maelstrom takes 18 seconds, not the 40 of the text.
   The log is asked whether the ticks come as often as the game says. If not, the ability is left out."""
import collections, json, os, re, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); write = '--write' in sys.argv; logs = [a for a in sys.argv[1:] if a != '--write']
roman = re.compile(r' [IVXLC]+$'); game = {}
for x in json.load(open(os.path.join(ROOT, 'gamedata/heals.json'), encoding='utf8')).values():
    for e in (x or {}).get('effect_list', []):
        m = re.match(r'Heals .+? (instantly and )?every ([\d.]+) seconds?\.', e['description']); secs = x['duration']['max_sec_tenths'] / 10
        if m and float(m[2]) >= 1 and float(m[2]) * 2 <= secs <= 120: game.setdefault(roman.sub('', x['name']), (secs, float(m[2]), bool(m[1]), 'all' if 'group' in e['description'] else 'one'))
harms = {roman.sub('', x['name']) for x in json.load(open(os.path.join(ROOT, 'gamedata/dots.json'), encoding='utf8')).values() if x and any(re.match(r'Inflicts .+ damage on .+ every ', e['description']) for e in x.get('effect_list', []))}
HEAL = re.compile(rb"^\((\d+)\)\[[^\]]*\] (YOUR|[A-Z][a-z]+(?:'s|')) (.+?) heals "); want = {a.encode() for a in game}; T = collections.defaultdict(set)
for l in logs:
    for raw in open(l, 'rb'):
        m = HEAL.match(raw) if b' heals ' in raw else None
        if m and m[3] in want: T[m[3].decode(), l, m[2]].add(int(m[1]))
gaps = collections.defaultdict(collections.Counter)
for (a, _, _), ts in T.items(): v = sorted(ts); gaps[a].update(q - p for p, q in zip(v, v[1:]) if q - p <= game[a][0] / 2 + 1)
out = {}
for a, (secs, every, at_once, _) in sorted(game.items()):
    n = sum(gaps[a].values()); fits = sum(c for g, c in gaps[a].items() if min(g % every, every - g % every) < 1) / n if n else 0; often = gaps[a].most_common(1)[0][0] if n else 0
    said = f'{a}: {secs:g} s, every {every:g}'
    if a in harms: out[a] = (round(secs) + 1, int(secs / every + .01) + at_once); how = 'also does damage, so the meter learns it from that'
    elif n < 10: out[a] = (round(secs) + 1, int(secs / every + .01) + at_once); how = 'only the game says so, too seldom in the logs to check'
    elif abs(often - every) < 1: out[a] = (round(secs) + 1, int(secs / every + .01) + at_once); how = f'the logs agree, {n} times'
    else: how = f'LEFT OUT, in the logs every {often} s: {gaps[a].most_common(4)}'
    print(f'{said:46} -> {out.get(a, "")} {how}')
print(len(out), 'heals over time')
if write:
    with open(os.path.join(ROOT, 'data/heal_ticks.tsv'), 'w', encoding='utf8', newline='\n') as f: f.writelines(f'{a}\t{s}\t{n}\t{game[a][3]}\n' for a, (s, n) in sorted(out.items()))

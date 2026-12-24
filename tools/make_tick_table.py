"""gamedata/dots.json (tools/fetch_dots.py) -> data/ticks.tsv: what does damage over time by the game's own words. Name, seconds, ticks.
   Nothing in it is measured, and it only matters until the meter has seen a spell often enough: then what it learned counts (crates/parser/src/learn.rs).
   Only what works "instantly and every N seconds". A direct hit with ticks after it does not always double together with its ticks, and the text does not say which do."""
import json, os, re
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); roman = re.compile(r' [IVXLC]+$'); out = {}
for x in json.load(open(os.path.join(ROOT, 'gamedata/dots.json'), encoding='utf8')).values():
    if not x or not x.get('classes') and x['level'] < 100: continue              # a mob's
    secs = x['duration']['max_sec_tenths'] / 10; m = [m for e in x.get('effect_list', []) if (m := re.match(r'Inflicts .+ damage on .+ instantly and every ([\d.]+) seconds?\b', e['description']))]
    if m and float(m[0][1]) * 2 <= secs + .01: out[roman.sub('', x['name'])] = (round(secs) + 1, int(secs / float(m[0][1]) + .01) + 1)
with open(os.path.join(ROOT, 'data/ticks.tsv'), 'w', encoding='utf8', newline='\n') as f: f.writelines(f'{a}\t{s}\t{n}\n' for a, (s, n) in sorted(out.items()))
print(len(out), 'spells')

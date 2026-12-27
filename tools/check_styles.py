"""Finds style names that mean two things: a name with a rule of its own (".past { width }") that also changes another one (".hd.past").
The first rule then hits the second place too. That broke the meter's title bar in 0.7.0.   python -I tools/check_styles.py   PASS or FAIL."""
import os, re, sys
css = re.sub(r'/\*.*?\*/', '', open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../app/ui/src/style.css'), encoding='utf8').read(), flags=re.S)
own, changes = {}, {}
for rule in re.findall(r'([^{}]+)\{', css):
    for sel in rule.split(','):
        sel = re.sub(r':[\w-]+(\([^)]*\))?', '', sel.strip())
        if re.fullmatch(r'\.[\w-]+', sel): own.setdefault(sel[1:], sel)
        for part in re.split(r'[\s>+~]+', sel):
            names = re.findall(r'\.([\w-]+)', part)
            for n in names[1:] if not re.match(r'[a-z]', part) else names: changes.setdefault(n, part)
# Meant so: "msg warn" is a message in the warning colour, and so on.
FINE = set(sys.argv[1:])
bad = {n: changes[n] for n in own if n in changes and n not in FINE}
# The same name with a plain rule in two places: two windows want it for different things. That squeezed the window that asks for the game (24 Dec 2026).
plain = re.findall(r'(?:^|\})\s*\.([\w-]+)\s*(?=\{)', css)
for n in sorted({n for n in plain if plain.count(n) > 1} - FINE): bad[n] = 'a second plain rule'
# A rule for a name inside something (".hd .pick"), and further down a plain one for the same name (".pick { border }"): the later one was written for another place and hits the first one too.
# That put a frame around the boss's name on the meter in 0.5.0. What several places share on purpose has its plain rule first.
inside, first = {}, set()
for i, rule in enumerate(re.findall(r'([^{}]+)\{', css)):
    for sel in (re.sub(r':[\w-]+(\([^)]*\))?', '', x.strip()) for x in rule.split(',')):
        parts = re.split(r'[\s>+~]+', sel)
        if len(parts) > 1:
            for n in re.findall(r'\.([\w-]+)', parts[-1]): inside.setdefault(n, (i, sel))
        elif (m := re.fullmatch(r'\.([\w-]+)', sel)) and m[1] not in first:
            first.add(m[1])
            if m[1] in inside and m[1] not in FINE: bad.setdefault(m[1], f'"{inside[m[1]][1]}", which stands before it')
for n, p in bad.items(): print(f'  .{n} has a rule of its own and also changes {p}')
print('FAIL' if bad or not own else 'PASS', len(own), 'names'); sys.exit(bool(bad or not own))

"""There is one place with the version: [workspace.package] in Cargo.toml. Checks that nothing else holds another one and that CHANGELOG.md tells what is new.
python -I tools/check_version.py [tag [file for the text of the release]]   PASS or FAIL. With a tag (v0.1.0), the tag has to be the same version."""
import json, os, re, sys
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'); read = lambda p: open(os.path.join(R, p), encoding='utf8').read()
bad = []; v = re.search(r'\[workspace\.package\]\s*version = "([^"]+)"', read('Cargo.toml')); v = v[1] if v else ''
if not re.fullmatch(r'\d+\.\d+\.\d+', v): bad.append(f'Cargo.toml: "{v}" is not a.b.c')
for p in ('app/src-tauri/Cargo.toml', 'crates/parser/Cargo.toml', 'crates/store/Cargo.toml'):
    if not re.search(r'^version\.workspace = true$', read(p), re.M): bad.append(f'{p} has a version of its own')
for p in ('app/src-tauri/tauri.conf.json', 'app/package.json'):
    if 'version' in json.loads(read(p)): bad.append(f'{p} has a version of its own')
for n in ('eq2cc', 'eq2-parser', 'eq2-store'):
    m = re.search(rf'name = "{n}"\nversion = "([^"]+)"', read('Cargo.lock').replace('\r', ''))
    if not m or m[1] != v: bad.append(f'Cargo.lock: {n} is {m and m[1]}, build once to put it right')
news = re.search(rf'^## {re.escape(v)}\b[^\n]*\n(.*?)(?=^## |\Z)', read('CHANGELOG.md'), re.M | re.S)
if not news or not news[1].strip(): bad.append(f'CHANGELOG.md says nothing about {v}')
if len(sys.argv) > 1 and sys.argv[1] != 'v' + v: bad.append(f'the tag is {sys.argv[1]} and the version {v}')
if len(sys.argv) > 2 and news: open(sys.argv[2], 'w', encoding='utf8', newline='\n').write(news[1].strip() + '\n')
for b in bad: print('  ' + b)
print('FAIL' if bad else 'PASS', v); sys.exit(bool(bad))

"""eq2cc-<version>.zip: the program, the starter triggers, a read-me and the licence. python -I tools/make_zip.py <eq2cc.exe> [folder for the zip]   PASS or FAIL.
Nothing in it may have the name of something the program keeps, or unzipping a new version would write over it."""
import json, os, re, sys, time, zipfile
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'); read = lambda *p: open(os.path.join(R, *p), 'rb').read(); crlf = lambda b: b.replace(b'\r\n', b'\n').replace(b'\n', b'\r\n')
V = re.search(r'\[workspace\.package\]\s*version = "([^"]+)"', read('Cargo.toml').decode())[1]; OUT = os.path.join(sys.argv[2] if len(sys.argv) > 2 else '.', f'eq2cc-{V}.zip'); STARTER = 'starter_triggers/starter_triggers.json'
KEPT = {'triggers.json', 'saved fights', 'settings', 'eq2cc problem report.txt', 'eq2cc_old.exe', 'eq2cc_new.exe'}
files = {'eq2cc.exe': open(sys.argv[1], 'rb').read(), 'Read me.txt': crlf(read('package', 'Read me.txt').replace(b'{version}', V.encode())), 'LICENSE.txt': crlf(read('LICENSE')), STARTER: read('package', *STARTER.split('/'))}
bad = [f'{n} would write over what the program keeps' for n in files if n.split('/')[0].lower() in KEPT]
if not files['eq2cc.exe'].startswith(b'MZ'): bad.append('that is not a program')
if not all(t['on'] and t['when']['kind'] != 'shield' for t in json.loads(files[STARTER])['triggers']): bad.append('a starter trigger is off or for shields, so it would not be read')
with zipfile.ZipFile(OUT, 'w') as z:
    for n, b in files.items(): z.writestr(zipfile.ZipInfo('eq2cc/' + n, time.localtime()[:6]), b, zipfile.ZIP_DEFLATED, 9)
with zipfile.ZipFile(OUT) as z:
    if z.testzip() or any(z.read('eq2cc/' + n) != b for n, b in files.items()): bad.append('the zip is not whole')
for b in bad: print('  ' + b)
print('FAIL' if bad else 'PASS', OUT, os.path.getsize(OUT), 'bytes'); sys.exit(bool(bad))

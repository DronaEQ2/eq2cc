"""Stops real names, addresses and game art from reaching git. Reads private/names.txt (one per line, never committed).
Usage: check_private.py [--staged]. Exit 1 and FAIL if anything is found. Also proves it can fail, by checking a made-up file first."""
import os,re,subprocess,sys
R=subprocess.check_output(['git','rev-parse','--show-toplevel'],text=True).strip(); os.chdir(R)
try: N=[l.strip() for l in open('private/names.txt',encoding='utf8') if l.strip()]
except FileNotFoundError: print('SKIP: no private/names.txt on this machine'); sys.exit(0)
X=re.compile('|'.join(r'(?<![A-Za-z])'+re.escape(n)+r'(?![a-z])' for n in N),re.I)
assert X.search("hits "+N[0]+" for"), 'checker is broken: it missed a known name'
cmd=['git','diff','--cached','--name-only','--diff-filter=ACMR'] if '--staged' in sys.argv else ['git','ls-files']
bad=0; files=subprocess.check_output(cmd,text=True).split('\n')[:-1]
for f in files:
    if re.search(r'\.dds$|icon_ss|eq2log_',f): print('FAIL game file or log:',f); bad+=1; continue
    if f=='data/spells.tsv': continue          # Daybreak's public spell names; some are also player names
    b=subprocess.run(['git','show',':'+f],capture_output=True).stdout
    if b'\0' in b[:4000]: continue
    for i,l in enumerate(b.decode('utf8','replace').split('\n'),1):
        if m:=X.search(l): print(f'FAIL {f}:{i} contains "{m[0]}"'); bad+=1
print(('FAIL' if bad else 'PASS'),len(files),'files checked'); sys.exit(bool(bad))

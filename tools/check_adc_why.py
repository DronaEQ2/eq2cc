"""python -I tools/check_adc_why.py <log>: every "target died" or "resisted" in the ADC column, for the log's owner, against a second reading of the raw log.
Each hit of such an ability must have a death of its target or a miss in the same second. Needs target/release/examples/dump."""
import json,sys,re,collections,subprocess
from pathlib import Path
log=Path(sys.argv[1]); me=log.stem.removeprefix("eq2log_"); root=Path(__file__).parent.parent
out=subprocess.run([root/"target/release/examples/dump.exe",log,"all"],cwd=root,capture_output=True,check=True).stdout.decode("utf8")
hits=collections.defaultdict(set); miss=collections.defaultdict(set); dead=collections.defaultdict(set)
H=re.compile(r"^\((\d+)\)\[[^]]*\] YOUR (.+?) (?:hits|multi attacks) (.+?) (?:for|but)\b"); M=re.compile(r"^\((\d+)\)\[[^]]*\] YOU try to \w+ (.+?) with (.+?), but ")
K=re.compile(r"^\((\d+)\)\[[^]]*\] (?:.+? ha(?:s|ve) killed (.+?)\.|Alas, (.+?) ha(?:s|ve) died .*)$")
for l in open(log,encoding="utf8",errors="replace"):
    if (" killed " in l or "] Alas, " in l) and (m:=K.match(l)): dead[int(m[1])].add((m[2] or m[3]).lower())
    elif "] YOUR " in l and (m:=H.match(l)): hits[m[2]].add((int(m[1]),m[3].lower()))
    elif "] YOU try " in l and (m:=M.match(l)): miss[m[3]].add((int(m[1]),m[2].lower()))
seen=collections.Counter(); bad=[]
for f in map(json.loads,out.splitlines()):
    a,z=f["start"],f["start"]+f["secs"]+1
    for r in (r for d in f["details"] if d["player"]["name"]==me for r in d["damage_out"] if r["unjudged"]):
        seen[r["unjudged"]]+=1; h={x for x in hits[r["name"]] if a<=x[0]<=z}; ms={x for x in miss[r["name"]] if a<=x[0]<=z}; killed={x for x in h if x[1] in dead[x[0]]}
        # A death with a miss beside it may be of another one with the same name, so "resisted" is right there too.
        if not (h<=killed|ms and (killed if r["unjudged"]=="target died" else ms)): bad.append((f["title"],a,r["name"],r["unjudged"]))
for b in bad[:20]: print("WRONG",*b)
print("PASS" if seen and not bad else "FAIL",dict(seen),"wrong:",len(bad))

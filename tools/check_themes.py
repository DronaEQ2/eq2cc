"""python -I tools/check_themes.py   PASS or FAIL. No colour may stand outside themes.css, every colour asked for must exist, every theme in theme.ts must have its block, and text must be readable in each."""
import re,sys
from pathlib import Path
U=Path(__file__).parent.parent/'app/ui/src'; bad=[]; css=re.sub(r'/\*.*?\*/','',(U/'themes.css').read_text('utf8'),flags=re.S)
blocks=re.findall(r'((?:(?::root|\[data-theme=\w+\])[,\s]*)+)\{([^}]*)\}',css); V={}
names=re.findall(r'(\w+): "\w+"',re.search(r'THEMES = \{([^}]*)\}',(U/'theme.ts').read_text('utf8'))[1])
for sel,body in blocks:
    vs=dict(re.findall(r'--([\w-]+): ([^;]+);',body))
    for t in re.findall(r'data-theme=(\w+)',sel):
        if t!='midnight': V.setdefault(t,dict(V['midnight']))
        V.setdefault(t,{}).update(vs)
if set(names)!=set(V): bad.append(f'theme.ts has {names}, themes.css has {list(V)}')
if not names: bad.append('no themes found')
asked=set()
for f in U.iterdir():
    s=f.read_text('utf8'); asked|={(f.name,v) for v in re.findall(r'var\(--([\w-]+)[),]',s)}
    if f.name!='themes.css':
        for n,l in enumerate(s.splitlines(),1):
            for m in re.findall(r'(?<![\w&])#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b|\brgba?\(\s*\d[^)]*\)',l): bad.append(f'{f.name}:{n} has a colour of its own: {m}')
LOCAL={'solid','done','rim'}
for f,v in sorted(asked):
    if '$' not in v and v not in V['midnight'] and v not in LOCAL and v!='p': bad.append(f'{f} asks for --{v}, which no theme has')
def value(t,v):
    x=V[t][v]
    while 'var(' in x: x=re.sub(r'var\(--([\w-]+)\)',lambda m:V[t][m[1]],x)
    x=x.removeprefix('rgb(').rstrip(')')
    if x[0]=='#': x=x[1:]; x=''.join(c*2 for c in x) if len(x)==3 else x; return [int(x[i:i+2],16) for i in(0,2,4)]
    return [int(c) for c in x.split()]
lum=lambda c:sum(w*(x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4) for w,x in zip((.2126,.7152,.0722),(i/255 for i in c)))
def con(a,b): a,b=sorted((lum(a),lum(b))); return (b+.05)/(a+.05)
mix=lambda a,b,x:[i*x+j*(1-x) for i,j in zip(a,b)]
for t in V:
    g=lambda v:value(t,v); back=g('back'); fill=float(V[t]['fill']); need=[]
    for v in 'ink soft soft2 soft3 soft4 soft5 mut good bad bad2 warn amber tip strong'.split(): need.append((v,g(v),back,4.5))
    for v in('ink','mut','good','bad','warn'): need.append((v+' on card',g(v),g('card'),4.5))
    need+=[('dim',g('dim'),back,3),('ink on panel',g('ink'),g('panel'),4.5),('mut on panel',g('mut'),g('panel'),4.5),('button',g('on-ink'),g('on'),4.5),('chosen',g('ink'),g('sel'),4.5),('small in chosen',g('soft3'),g('sel'),4.5),('red in chosen',g('bad'),g('sel'),3.5),('note',g('note-ink'),g('note'),4.5),('past',g('ink'),g('past'),4.5),('blank',g('blank-ink'),g('blank'),4.5)]
    need+=[('ready',g('ready-ink'),mix(g('green'),back,.35),4.5),('dead',g('down-ink'),mix(g('red'),back,.28),4.5),('wait',g('wait-ink'),mix(g('wait'),back,.2),4.5)]
    for c in('fighter','scout','priest','mage'): need+=[(f'ink on {c}',g('ink'),mix(g(c),back,fill),4.5),(f'percent on {c}',g('soft'),mix(g(c),back,fill),3.5),(f'own ink on {c}',g('ink'),mix(g(c),back,fill+.2 if t!='midnight' else fill),3.5)]
    need.append(('ink on own',g('ink'),mix(g('own'),back,.9 if t=='graphite' else fill),3.5))
    for v in('attack','warning','red','green','tried'): need.append((v+' mark',g(v),g('panel') if v!='tried' else back,1.6 if v=='tried' else 2.4))
    need+=[(f'white on {v}',g('white'),g(v),4.5) for v in('exact','range','message','nothing')]+[('order on its shadow',g('order'),g('ground'),4.5),('bell',g('warn'),back,3)]
    low=[(n,round(con(a,b),2),m) for n,a,b,m in need if con(a,b)<m]; bad+=[f'{t}: {n} {c}, needs {m}' for n,c,m in low]; print(t,len(need),'pairs, lowest text on back',round(min(con(a,b) for n,a,b,m in need if m==4.5),2))
print(*bad,sep='\n'); print(f'FAIL {len(bad)}' if bad else 'PASS'); sys.exit(bool(bad))

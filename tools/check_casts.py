"""check_casts.py <dump of all fights, one JSON per line>...: the list of casts in the ADC card must give exactly the ADC number beside it, and its hits must be the ability's own."""
import collections,json,sys
n=collections.Counter(); bad=[]
for p in sys.argv[1:]:
    for l in open(p,encoding='utf8'):
        f=json.loads(l)
        for d in f['details']:
            for r in d['damage_out']:
                if r['adc'] is None and r['unjudged'] is None:
                    if r['casts']: bad.append(('casts without a rate',f['title'],r['name']))
                    continue
                c=r['casts']; n['never landed']+=not c; n['abilities']+=1; n['casts']+=len(c); known=[x for x in c if x['doubled'] is not None]; n['left out']+=len(c)-len(known)
                if (len(known),sum(x['doubled'] for x in known))!=(r['uses'],r['doubled']): bad.append(('number differs',f['title'],f['start'],d['player']['name'],r['name'],len(known),r['uses'],r['doubled']))
                if not any(x['missed'] for x in c) and sum(x['hits'] for x in c)>r['hits']: bad.append(('too many hits',f['title'],f['start'],d['player']['name'],r['name'],sum(x['hits'] for x in c),r['hits']))
                if any((x['why'] is None)!=(x['doubled'] is not None) for x in c): bad.append(('no reason',f['title'],r['name']))
                if sum(x['hits'] for x in c)<r['hits'] or not c and r['hits']: bad.append(('hits missing',f['title'],f['start'],d['player']['name'],r['name'],sum(x['hits'] for x in c),r['hits']))
print(dict(n)); [print(*b) for b in bad[:8]]; print('PASS' if not bad and n['left out']>100 else f'FAIL {len(bad)}')

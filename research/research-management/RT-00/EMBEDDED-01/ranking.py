"""Independent catalog and cutoff calculation, without importing the producer."""
import ast
import json
import math
import re
from hashlib import sha256
from itertools import product
from provenance import D, PRE, digest, raw, read, sha

ROOT = 'research/semantic-representation/RT-35/'
RUN = ROOT+'SCOPED-RETRIEVAL-01/'
REPORT = ROOT+'RT-35-RETRIEVAL-CUTOFF.md'
OUTPUTS = dict(absolute=[2,1,0,1,2,3], clamp=[0,0,0,1,2,3],
               successor=[-1,0,1,2,3,4], double=[-4,-2,0,2,4,6],
               sign=[-1,-1,0,1,1,1], square=[4,1,0,1,4,9])
CHANNELS = 'structured lexical single_vector multi_aspect hybrid'.split()


def catalog():
    nodes = {a.targets[0].id:a.value for a in ast.parse(raw(RUN+'run.py')).body
             if isinstance(a,ast.Assign) and isinstance(a.targets[0],ast.Name)}
    f = nodes['FAMILIES']
    phrases = {k.value:tuple(x.value for x in v.elts[:2]) for k,v in zip(f.keys,f.values)}
    cards, bodies = {}, {}
    for family,v in product(phrases,ast.literal_eval(nodes['VARIANTS'])):
        outputs = OUTPUTS[family].copy()
        if v == 'incorrect':
            outputs[3] += 1
        if v == 'failure':
            outputs[2] = None
        b = dict(implementation='base' if v == 'alias' else v,
                 precondition=list(range(0 if v=='narrow' else -2,4)),outcomes=outputs,
                 type='Bool' if v=='wrong_type' else 'Int',
                 ownership='consume' if v=='consume' else 'borrow',
                 effects=['read'] if v=='effect' else [])
        key = digest(dict(domain='llmlang.semantic-value.v1',kind='rt35-fixture-function-v1',
                          payload=b,dependencies=[]))
        cards[family+'/'+v] = key
        bodies[key] = b
    return phrases,ast.literal_eval(nodes['SYNONYMS']),cards,bodies


def words(s):
    return set(re.findall('[a-z0-9]+',s.lower()))


def jac(a,b):
    return len(a&b)/len(a|b)


def vector(tokens):
    slots = [0]*16
    for token in tokens:
        slots[sha256(token.encode()).digest()[0]&15] += 1
    return slots


def dot(a,b):
    return sum(x*y for x,y in zip(a,b))


def ranks(cards,phrases,syn,query):
    def concepts(tokens):
        return {syn.get(w,w) for w in tokens}
    q = words(query)
    x = vector(q)
    best = {c:{} for c in CHANNELS[:-1]}
    for logical,key in cards.items():
        family,v = logical.split('/')
        literal,alias = phrases[family]
        desc = alias if v in ('alias','alternative','failure','hidden_alias') else literal
        t = words(desc)
        if v not in ('effect','failure','hidden_literal','hidden_alias'):
            t.update(['total','pure','integer'])
        y = vector(t)
        scores = (3 if v=='wrong_type' else 4,jac(q,t),
                  dot(x,y)/math.sqrt(dot(x,x)*dot(y,y)),
                  .55*jac(concepts(q),concepts(words(literal)))+.35*jac(concepts(q),concepts(t))
                  +.1*(.6 if v=='wrong_type' else 1))
        for entries,score in zip(best.values(),scores):
            entries[key] = min(entries.get(key,(1,'')),(-score,logical))
    orders = {c:sorted(m,key=m.get) for c,m in best.items()}
    def fused(k):
        return -sum(1/(20+orders[c].index(k)) for c in ('lexical','multi_aspect','structured')),k
    orders['hybrid'] = sorted(set(cards.values()),key=fused)
    return orders


def classify(b,expected):
    for bad,kind in [(b['type']!='Int','type'),(b['ownership']!='borrow','ownership'),
                     (b['effects'],'effect'),(len(b['precondition'])!=6,'precondition'),
                     (None in b['outcomes'],'failure'),(b['outcomes']!=expected,'postcondition'),
                     (b['implementation']=='uncertain','unknown')]:
        if bad:
            return kind
    return 'compatible'


def choose(matches,unknown):
    if len(matches)>1:
        return 'ambiguous',None
    if unknown:
        return 'pending',None
    return ('bound',next(iter(matches))) if matches else ('no_match',None)


def audit(j):
    phrases,syn,cards,bodies = catalog()
    assert j['source_sha256'] == sha(raw(RUN+'run.py'))
    assert j['snapshot'] == digest(dict(domain='llmlang.project-snapshot.v1',
                                        selections=sorted(cards.items()),parents=[]))
    assert len(cards)==72 and len(bodies)==66
    seen = set()
    totals = {c:[[k,0,0,0,0] for k in range(1,49)] for c in CHANNELS}
    positions = []
    for row in j['observations']:
        f,q,s = (row[k] for k in ('family','phrase','scope'))
        assert (f,q,s) not in seen and q in phrases[f]
        seen.add((f,q,s))
        visible = {k:v for k,v in cards.items() if '/hidden_' not in k
                   and (s=='extended' or not k.endswith('/alternative'))
                   and (s=='review' or not k.endswith('/uncertain'))}
        decisions = {k:classify(bodies[k],OUTPUTS[f]) for k in visible.values()}
        good = {k for k,v in decisions.items() if v=='compatible'}
        pending = {k for k,v in decisions.items() if v=='unknown'}
        expected = {cards[f+'/base']}
        if s=='extended':
            expected.add(cards[f+'/alternative'])
        assert good==expected==set(row['compatible'])
        assert pending == ({cards[f+'/uncertain']} if s=='review' else set())
        status,key = choose(good,pending)
        assert status == {'core':'bound','review':'pending','extended':'ambiguous'}[s]
        assert row['complete_selection']==dict(status=status,artifact=key)
        assert row['invocation_at_input_2']==(OUTPUTS[f][4] if key else None)
        late = ranks(cards,phrases,syn,q)
        for c,order in ranks(visible,phrases,syn,q).items():
            positions.append([q,s,c,sorted(order.index(k)+1 for k in good),
                              [order.index(k)+1 for k in pending]])
            for acc in totals[c]:
                k = acc[0]
                selected = set(order[:k])
                found = selected & good
                answer = choose(found,pending & selected)
                acc[1] += bool(found)
                acc[2] += len(found)
                acc[3] += answer[0]=='bound' and status!='bound'
                acc[4] += answer==(status,key)
                if k==3:
                    assert row['channels'][c] == dict(shortlist=order[:3],top_decision=decisions[order[0]],
                        compatible_found=len(found),postfilter_compatible_found=len(set(late[c][:3])&good),
                        shortlist_selection=answer[0])
    assert len(seen)==36
    steps = {c:[r for i,r in enumerate(rows) if not i or rows[i-1][1:]!=r[1:]]
             for c,rows in totals.items()}
    assert steps==json.loads(raw(REPORT).split(b'```json')[-1].split(b'```')[0])
    assert steps==read(D+'RT35-CLAIM-AUDIT-01/evidence.json',PRE)['cutoff_steps']
    return dict(positions=positions,stable={c:r[-1][0] for c,r in steps.items()})


def metrics(j):
    # audit() has first compared the individual top-three rows with the independent ranking.
    lines = raw(ROOT+'RT-35-SCOPED-RETRIEVAL-2026-11-25.md').decode().splitlines()
    out = []
    for c,name in zip(CHANNELS,['Structured','Lexical','Single vector','Multi-aspect','Hybrid']):
        hits = recall = unsafe = false = losses = 0
        rr = ndcg = 0.
        for row in j['observations']:
            channel = row['channels'][c]
            ranks_found = [i for i,h in enumerate(channel['shortlist'],1) if h in row['compatible']]
            hits += bool(ranks_found)
            recall += len(ranks_found)
            unsafe += 1 not in ranks_found
            false += channel['shortlist_selection']=='bound' and row['complete_selection']['status']!='bound'
            losses += channel['postfilter_compatible_found'] < len(ranks_found)
            rr += 1/ranks_found[0] if ranks_found else 0
            ndcg += sum(1/math.log2(i+1) for i in ranks_found)/(1+(len(row['compatible'])-1)/math.log2(3))
        line = (f'| {name} | {hits}/36 | {recall}/48 | {recall/108:.4f} | {rr/36:.4f} | '
                f'{ndcg/36:.4f} | {unsafe}/36 | {false}/36 | {losses}/36 |')
        assert lines.count(line)==1,line
        assert j['metrics'][c]==dict(queries=36,hit=hits,recall_numerator=recall,recall_denominator=48,
            unsafe_top1=unsafe,false_unique=false,postfilter_loss=losses,mrr_at_3=round(rr/36,6),
            ndcg_at_3=round(ndcg/36,6),precision_at_3=round(recall/108,6))
        out.append(line)
    return out

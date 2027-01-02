"""Independent finite semantics, exact receipt reconstruction and rank analysis."""
from copy import deepcopy
from hashlib import sha1, sha256
from itertools import permutations, product
import json
from math import exp, log
from pathlib import Path
from statistics import median
import subprocess
import sys

if not __debug__:
    raise RuntimeError("assertions required")
H = Path(__file__).resolve().parent
ROOT = H.parents[3]
REG = '9c3fad80e73b862dad4097a5c665af336d47b1d8'
P = json.loads((H/'protocol.json').read_bytes())
routes = ['C1','C2','C3','C4']
orders = [''.join(o) for o in permutations('abx')]


def wire(x):
    return json.dumps(x, sort_keys=True, separators=(',', ':')).encode()


def digest(x):
    return sha256(wire(x)).hexdigest()


def oracle(r, order):
    balance = r['balance']
    logbook, effects, retained, leases = [], [], [], []
    for token in order:
        if token == 'x':
            target = r['target']
            effects.append(['cancel', target, order.index('x') < order.index(target)])
            logbook.append(['call','18:11','request_cancel'])
            continue
        idx = int(token == 'b')
        delta, keep = r['jobs'][idx]
        tests = [(token == r['target'] and order.index('x') < order.index(token),
                  'is_cancelled','2:7','3:15','cancelled'),
                 (token not in r['grants'],'has_grant','4:11','5:15','denied'),
                 (balance + delta < 0,'can_update','6:11','7:15','underflow')]
        for flag, name, at, exit_site, outcome in tests:
            logbook.extend([['call',at,name],['branch',at[0]+':4',flag]])
            if flag:
                break
        else:
            exit_site, outcome = '8:11','committed'
            effects.append(['write',token,balance,balance+delta])
            balance += delta
            logbook.append(['call','8:24','update'])
        logbook.append(['call',exit_site,'cleanup'])
        for n in range(r['depths'][idx], -1, -1):
            logbook.extend([['cleanup',n],['branch','12:4',n == 0],
                            ['call','14:11','cleanup'] if n else ['call','13:15','settle']])
        if keep:
            retained.append(token)
        disposition = 'returned' if keep else 'released'
        effects.append(['settle',token,outcome,disposition])
        leases.append(dict(outcome=outcome,disposition=disposition))
    return [balance,effects,sorted(retained),logbook,leases]


def oid(kind, data):
    return sha1(kind + b' ' + str(len(data)).encode() + b'\0' + data).digest()


def reconstruct():
    for path in P['pins'] + [str((H/'protocol.json').relative_to(ROOT))]:
        rev = REG if path.endswith('COMPILED-DELIVERIES-01/protocol.json') else P['baseline']
        assert subprocess.check_output(['git','show',rev+':'+path], cwd=ROOT) == (ROOT/path).read_bytes()
    source = digest(json.loads((H.parent/'PARSED-PUBLICATION-01/evidence.json').read_bytes())['sources'])
    provider = sha256(b'reference provider and scope 1').hexdigest()
    records = json.loads((ROOT/P['pins'][4]).read_bytes())['records']
    assert orders == P['orders'] and len(records) == 768
    rows, hashes, roster = {}, {c:[] for c in routes}, []
    for r in records:
        archive = r.pop('ordered_trace_digests')
        key = digest(r)
        views = {o:oracle(r,o) for o in orders}
        assert [digest([v[:3],v[3]]) for v in views.values()] == archive
        roster.append((r['balance'],r['target'],r['grants'],r['depths'],r['jobs'],key))
        for c in routes:
            packet = dict(profile=c,input=key,source=source,provider=provider,
                          projection='ordered-effects-and-settlement',schedules=views,
                          action=digest([c,key,source,provider,orders]))
            hashes[c].append(digest(packet))
            payload = wire(packet)
            blob = oid(b'blob',payload)
            tree = oid(b'tree',b'100644 evidence.json\0'+blob)
            rows[c,key] = dict(subject=key,tree=tree.hex(),blob=blob.hex(),packet_bytes=len(payload))
    assert len(rows) == 3072
    chosen = [sorted(roster)[16*i+i%16] for i in range(48)]
    return source, provider, hashes, rows, chosen


def verify(raw, seed, ref):
    source, provider, hashes, rows, chosen = ref
    assert raw['registration'] == REG and raw['seed'] == seed
    assert raw['runner'] == sha256((H/'run.py').read_bytes()).hexdigest()
    assert raw['source'] == source and raw['provider'] == provider and raw['semantics'] == hashes
    direction = 1 if seed == 37 else -1
    plan = [(b,t,c) for b,block in enumerate(P['blocks'][::direction])
            for t in 'ab'[::direction] for c in block]
    result, last = {}, 0
    for (b,t,c), run in zip([(None,None,c) for c in routes]+plan,
                            raw['controls']+raw['runs'], strict=True):
        assert run['route'] == c and run.get('target') == t
        assert last < run['start'] < run['end']
        last = run['end']
        if t is None:
            assert run['statuses'] == ['trace','schedule-coverage','published']
            assert run['rows'] == [rows[c,chosen[0][-1]]]
        else:
            assert run['statuses'] == ['published']*24
            assert run['rows'] == [rows[c,x[-1]] for x in chosen if x[1] == t]
            result[b,t,c] = (last-run['start'],sum(x['packet_bytes'] for x in run['rows']))
    assert len(raw['controls']) == 4 and len(result) == 32
    return result


def rank(samples, a, wall, extra=None):
    if extra and any(weight > 0 and values.get(c) is None
                     for weight, values in extra.values() for c in routes):
        return 'withheld', []
    if len(samples) != 2 or any(len(s) != 32 for s in samples):
        return 'withheld', []
    tiers, scores = [], []
    for s in samples:
        for omit in [None,0,1,2,3]:
            cost = {}
            for c in routes:
                cost[c] = exp(sum(tw*mw*log(median(
                    s[b,t,c][m]/s[b,t,'C2'][m] for b in range(4) if b != omit))
                    for t,tw in zip('ab',[a,1-a]) for m,mw in enumerate([wall,1-wall])))
            tiers.append([c for c in routes if cost[c] <= 1.05*min(cost.values())])
            if omit is None:
                scores.append(cost)
    leader = tiers[0][0] if all(x == tiers[0] and len(x)==1 for x in tiers) else 'unresolved'
    return leader, dict(scores=scores,tiers=tiers)


def main(folder):
    ref = reconstruct()
    raw = [json.loads((folder/f'raw-{s}.json').read_bytes()) for s in P['seeds']]
    samples = [verify(r,s,ref) for r,s in zip(raw,P['seeds'])]
    for mutation in ['omit','duplicate','source','subject','verdict','cost','semantic']:
        bad = deepcopy(raw[0])
        runs = bad['runs']
        if mutation == 'omit':
            runs.pop()
        elif mutation == 'duplicate':
            runs[1] = runs[0]
        elif mutation == 'source':
            bad['source'] = 'stale'
        elif mutation == 'subject':
            runs[0]['rows'][0] = runs[0]['rows'][1]
        elif mutation == 'verdict':
            bad['controls'][0]['statuses'][0] = 'published'
        elif mutation == 'semantic':
            bad['semantics']['C1'][0] = bad['semantics']['C2'][0]
        else:
            del runs[0]['end']
        try:
            verify(bad,37,ref)
        except (AssertionError,ValueError,KeyError):
            continue
        raise ValueError(mutation)
    equal = {k:(1,1) for k in samples[0]}
    assert rank([equal,equal],.5,.5)[1]['tiers'] == [routes]*10
    equal.popitem()
    assert rank([equal,samples[1]],.5,.5)[0] == 'withheld'
    grid = {f'{a}/{w}':rank(samples,a,w) for a,w in product([0,.5,1],repeat=2)}
    missing = {axis:rank(samples,.5,.5,{axis:(.1,{})})[0] for axis in
               ['clarity','assurance','expressiveness','simplicity','agent','incremental',
                'runtime','interop','security','evolution']}
    assert set(missing.values()) == {'withheld'}
    # Cross-check log aggregation independently with geometric products.
    for key, (result, detail) in grid.items():
        a, w = map(float, key.split('/'))
        check = []
        for s in samples:
            for excluded in [-1,0,1,2,3]:
                costs = {}
                for c in routes:
                    value = 1.
                    for target, share in [('a',a), ('b',1-a)]:
                        times = sorted(s[b,target,c][0]/s[b,target,'C2'][0]
                                       for b in range(4) if b != excluded)
                        center = (times[1]+times[-2])/2
                        size = s[0,target,c][1]/s[0,target,'C2'][1]
                        value *= (center**w * size**(1-w))**share
                    costs[c] = value
                check.append([c for c in routes if costs[c]/min(costs.values()) <= 1.05])
        assert check == detail['tiers']
        winners = set(c for tier in check for c in tier)
        assert result == (next(iter(winners)) if len(winners) == 1 else 'unresolved')
    stats = []
    for s in samples:
        for t,c in product('ab',routes):
            ratios = [s[b,t,c][0]/s[b,t,'C2'][0] for b in range(4)]
            stats.append([t,c,min(ratios),median(ratios),max(ratios),s[0,t,c][1]])
    print(json.dumps(dict(grid=grid,missing=missing,stats=stats,
                          total_ns=sum(x[0] for s in samples for x in s.values())),indent=2))


if __name__ == '__main__':
    main(Path(sys.argv[1]) if len(sys.argv)>1 else H)

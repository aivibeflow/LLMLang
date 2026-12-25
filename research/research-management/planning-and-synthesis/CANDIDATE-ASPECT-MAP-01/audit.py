"""Independent finite oracle. Imports no archived evaluator, gate or collector."""
from collections import Counter
import csv
import gzip
from hashlib import sha1, sha256
from itertools import permutations, product
import json
from pathlib import Path
import re
import subprocess

assert __debug__, 'Run without optimization'
HERE = Path(__file__).resolve().parent
BASE = '5a2c4f882d21ec1762543102c81a3f91a9ff2870'
D = 'research/research-management/planning-and-synthesis/'
OPT = 'research/research-management/RESEARCH-OPTION-MATRIX-01.md'
RT = 'research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01/'
A = 'SAME-WORKLOAD-ASPECT-COMPOSITION-01'
B = 'TWO-ORDER-ACTOR-PUBLICATION-01'
C = 'END-TO-END-FIXED-ORDER-PUBLICATION-01'
orders = sorted(map(''.join, permutations('abx')))
pair = ['axb','xab']
fixed = ['axb']
routes = dict(C1='pure', C2='linear_owner', C3='actor', C4='handler')
ops = {'request_cancel','is_cancelled','has_grant','can_update','update','settle'}


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':')).encode()


def digest(value):
    return sha256(canonical(value)).hexdigest()


def tree(packet):
    def oid(kind, body):
        return sha1(kind + b' ' + str(len(body)).encode() + b'\0' + body).digest()
    blob = oid(b'blob', canonical(packet))
    return oid(b'tree', b'100644 evidence.json\0' + blob).hex()


def trace(r, order):
    """Derive branch path from relative positions and running balance."""
    amount, events, journal, returns, kept = r['balance'], [], [], [], []
    for role in order:
        if role == 'x':
            events.append(['cancel', r['target'], order.index('x') < order.index(r['target'])])
            journal.append(['call','18:11','request_cancel'])
            continue
        i = 'ab'.index(role)
        delta, retain = r['jobs'][i]
        cancelled = role == r['target'] and order.index('x') < order.index(role)
        outcome = ('cancelled' if cancelled else 'denied' if role not in r['grants']
                   else 'underflow' if amount + delta < 0 else 'committed')
        for line, col, op, label in [(2,7,'is_cancelled','cancelled'), (4,11,'has_grant','denied'),
                                      (6,11,'can_update','underflow')]:
            journal.extend([['call',f'{line}:{col}',op], ['branch',f'{line}:4',outcome == label]])
            if outcome == label:
                journal.append(['call',f'{line+1}:15','cleanup'])
                break
        else:
            journal.extend([['call','8:24','update'],['call','8:11','cleanup']])
            events.append(['write',role,amount,amount+delta])
            amount += delta
        for n in range(r['depths'][i], -1, -1):
            journal.extend([['cleanup',n],['branch','12:4',n == 0],
                            ['call','14:11','cleanup'] if n else ['call','13:15','settle']])
        disposition = 'returned' if retain else 'released'
        if retain:
            kept.append(role)
        events.append(['settle',role,outcome,disposition])
        returns.append(dict(outcome=outcome, disposition=disposition))
    return [amount,events,sorted(kept),journal,returns]


def omission(view, op):
    calls = [name for tag, _, name in (x for x in view[3] if x[0]=='call') if name in ops]
    if op not in calls:
        return dict(disposition='identical')
    prefix = calls[:calls.index(op)]
    names = dict(request_cancel='cancel',update='write',settle='settle')
    return dict(disposition='refused', prior_dispatches=prefix,
                prior_effects=[names[x] for x in prefix if x in names],
                outstanding=list('ab'[prefix.count('settle'):]))


data = json.loads((HERE/'observations.json').read_bytes())
assert data['source'] == BASE
files = {}
for path, stamp in data['pins'].items():
    content = subprocess.check_output(['git','show',BASE+':'+path])
    assert sha256(content).hexdigest() == stamp and Path(path).read_bytes() == content, path
    files[path] = content
for exp in (A,B,C):
    assert D+exp[:-3]+'.md' in files
    assert D+exp+'/protocol.json' in files
    assert D+exp+('/run.py' if exp == C else '/check.py') in files
for adr in ('052','076','082','083'):
    assert any(p.startswith('draft/adr/'+adr+'-') and b'Accepted' in v[:300] for p,v in files.items())
matrix = files[OPT].decode().split('## 4.')[1].split('## 5.')[0]
bundles = dict(re.findall(r'^\| \*\*(C\d+) .*?\| ([^|]+?) \|',matrix,re.M))
assert bundles.keys() == routes.keys()
with (HERE/'requirements.tsv').open() as stream:
    findings = list(csv.DictReader(stream, delimiter='\t'))
aspects = ['semantics','types','ownership','effects','security']
assert [(r['candidate'],r['aspect']) for r in findings] == list(product(routes,aspects))
assert all(all(r.values()) for r in findings)
scopes = [('C1',A,fixed), ('C2',A,fixed), ('C3',A,orders), ('C3',B,pair),
          ('C3',C,fixed), ('C4',A,fixed)]


def validate(rows):
    for row, (candidate,experiment,roster) in zip(rows,scopes,strict=True):
        assert row['candidate']==candidate and row['route']==routes[candidate]
        assert row['bundle']==bundles[candidate] and row['experiment']==experiment
        assert row['orders']==roster
        assert row['cells']==[dict(x,integrated='withheld') for x in findings if x['candidate']==candidate]


validate(data['profiles'])
raw = json.loads(gzip.decompress(files[D+A+'/raw.json.gz']))
two = json.loads(files[D+B+'/evidence.json'])
singles = [json.loads(files[D+C+f'/raw-{seed}.json']) for seed in (37,91)]
corpus = json.loads(files[RT+'evidence.json'])
prior = json.loads(files[D+'PARSED-PUBLICATION-01/evidence.json'])
source = digest(prior['sources'])
provider = sha256(b'reference provider and scope 1').hexdigest()
for pins in [prior['sources'], corpus['source_sha256'], raw['input_sha256'],
             two['scope_source_digests'], *(s['pins'] for s in singles)]:
    assert pins.items() <= data['pins'].items()
assert raw['typed_negative']=='AssertionError' and raw['static_call_sites']==len(corpus['static']['calls'])==11
assert raw['full_actor_roster']==two['full_roster']==orders and two['narrow_roster']==pair
assert raw['fixed_order']=='axb' and corpus['orders']==list(map(list,orders))
jobs = list(product(product((-2,2),(False,True)), repeat=2))
strata = list(product((0,2),'ab',('','a','ab','b'),((0,0),(1,2),(2,1))))
expected, chosen = set(), {}
for i,(amount,target,grants,depths) in enumerate(strata):
    for j,job in enumerate(jobs):
        key = digest(dict(balance=amount,target=target,grants=grants,depths=depths,jobs=job))
        expected.add(key)
        if j==i%16:
            chosen[key]=[amount,target,grants,list(depths)]
assert raw['selected_strata']==chosen
assert len(expected)==len(raw['subjects'])==768 and set(raw['subjects'])==expected
assert raw['effect_controls'].keys()==raw['full_views_sha256'].keys()==expected
counts = Counter()
views, narrow, one = {}, {}, {}
writes = 0
for row, key, entry in zip(corpus['records'],raw['subjects'],data['cases'],strict=True):
    traces = row.pop('ordered_trace_digests')
    assert digest(row)==entry['subject']==key
    all_views = {o:trace(row,o) for o in orders}
    assert traces==[digest([v[:3],v[3]]) for v in all_views.values()]
    narrow[key] = {o:all_views[o] for o in pair}
    one[key] = v = all_views['axb']
    assert v[1]!=all_views['xab'][1]
    views[key] = {p:(all_views if p=='C3' else {'axb':v}) for p in routes}
    assert entry['views']==raw['full_views_sha256'][key]=={p:digest(x) for p,x in views[key].items()}
    assert entry['omissions'].keys()==raw['effect_controls'][key].keys()==ops
    for op in ops:
        control = omission(v,op)
        assert raw['effect_controls'][key][op]=={r:control if r=='handler' else dict(disposition='identical')
                                                for r in routes.values()}
        assert entry['omissions'][op]==control['disposition']
        counts[control['disposition']]+=1
        writes += 'write' in control.get('prior_effects',[])
    assert set(entry)==({'subject','views','omissions'} | ({'pair','single','trees'} if key in chosen else set()))
assert digest(narrow)==two['semantics']['all_narrow_view_digest']
assert two['semantics']['actor_rejected_before_evaluation']==len(expected)*(len(orders)-len(pair))
for s in singles:
    assert s['source']==source and digest(one)==s['semantic_sha256']
    assert s['controls']==singles[0]['controls']


def packet(p,k,values,provider=provider):
    action = digest([p,k,source,provider,sorted(values)])
    return dict(profile=p,input=k,source=source,provider=provider,action=action,
                schedules=values,projection='ordered-effects-and-settlement')


# Earlier parsed experiment used a separate two-generation timeline.
rebound = sha256(b'reference provider and scope 2').hexdigest()
histories, shapes = [], Counter()
for k, scoped in views.items():
    actor = scoped['C3']
    shapes[f"{len(set(map(digest,actor.values())))}/{len({v[0] for v in actor.values()})}"] += 1
    history = {}
    for p, obs in scoped.items():
        old = tree(packet(p,k,obs))
        history[p] = [[None,old,1],[old,tree(packet(p,k,obs,rebound)),2]]
    histories.append(dict(subject=k,all_schedules=digest(actor),fixed=digest(one[k]),profiles=history))
assert digest(histories)==prior['record_digest'] and shapes==prior['actor_full_and_scalar_distinctness']
assert prior['cases']==len(histories)
ledger = raw['publication']
selection = {}
records = {r['subject']:r for r in data['cases']}
packets = {p['subject']:p for p in ledger['packet_cases']}
assert packets.keys()==chosen.keys() and len(ledger['packet_cases'])==48
for i,(k,b,c) in enumerate(zip(chosen,two['catalog']['scopes_after_reopen'],singles[0]['controls'],strict=True)):
    assert k==b['case']==c['subject'] and b['generation']==2*i+1 and b['stratum']==chosen[k]
    a, entry = packets[k], records[k]
    normal = {p:packet(p,k,v) for p,v in views[k].items()}
    trees = {p:tree(x) for p,x in normal.items()}
    assert a['trees']==entry['trees']==trees and a['actions']=={p:x['action'] for p,x in normal.items()}
    for p,t in trees.items():
        selection[k+'/'+p]=t
    for m,(p,q) in zip(a['matching'],product(routes,repeat=2),strict=True):
        outcome = 'profile' if p!=q else 'already-selected'
        assert m==dict(recipient=p,donor=q,outcome=outcome,same_fixed_view=True,
                       same_full_schedule_views=views[k][p]==views[k][q])
        counts[outcome]+=1
    assert a['retired']==dict.fromkeys(routes,'authority')
    counts.update(a['retired'].values())
    for name,obs in [('narrow',narrow[k]), ('full',views[k]['C3'])]:
        envelope = packet('C3',k,obs)
        assert b['root'][name]==tree(envelope) and b['action'][name]==envelope['action']
        assert b['selection_subject'][name]==digest([k,sorted(obs)])
    assert entry['pair']==b['root']['narrow']
    assert entry['single']==tree(packet('C3',k,{'axb':one[k]}))
    assert c['trees']==[entry['single'],trees['C3'],trees['C2']]
    assert c['outcomes']==dict(publish_single='published',publish_full='published',owner_for_single='profile',
                               single_for_full='schedule-coverage',full_for_single='schedule-coverage')
assert ledger['retained_selection_rows']==[[k,t,1] for k,t in sorted(selection.items())]
assert sorted(ledger['retained_history_rows'])==[[k,None,t,1] for k,t in sorted(selection.items())]
assert counts==data['counts']
for fault in ('omit','duplicate','stale','profile','roster','promote','subject'):
    rows = json.loads(json.dumps(data['profiles']))
    key = raw['subjects'][0]
    if fault=='omit': rows.pop()
    if fault=='duplicate': rows[2]=rows[1]
    if fault=='stale': rows[0]['bundle']='S-A + T-A + Q-A'
    if fault=='profile': rows[1]['route']='pure'
    if fault=='roster': rows[3]['orders']=['abx','axb']
    if fault=='promote': rows[-1]['cells'][0]['integrated']='supported'
    if fault=='subject': key=raw['subjects'][1]
    try:
        validate(rows)
        assert records[key]['views']=={p:digest(v) for p,v in views[raw['subjects'][0]].items()}
        assert key==data['cases'][0]['subject']
    except (AssertionError,ValueError):
        continue
    raise RuntimeError(fault)
print(len(bundles),'bundles',len(scopes),'profiles',sum(len(x['cells']) for x in data['profiles']),'withheld cells')
print(len(histories)*len(routes)*2,'earlier history rows',dict(sorted(shapes.items())))
print(len(files),'pins',len(expected),'cases',len(expected)*len(orders),'traces',len(chosen),'catalog subjects')
print(dict(sorted(counts.items())),writes,'refusals after write')
print('7 controls rejected')

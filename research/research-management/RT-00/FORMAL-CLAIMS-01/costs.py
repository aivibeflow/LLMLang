"""Finite counterchecks independent of the RT-34 generators."""
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import product
from pathlib import Path
from subprocess import check_output
from tempfile import TemporaryDirectory
import json


def search(root, receipt):
    with TemporaryDirectory() as tmp:
        exe = Path(tmp)/'probe'
        for level in ('-O0','-O3'):
            check_output(['gcc','-std=c17',level,root/'search.c','-o',exe],timeout=120)
            raw = check_output([exe],timeout=120)
            assert sha256(raw).hexdigest() == receipt['native_stdout_sha256_per_profile']
    lines = iter(raw.decode().splitlines())
    for n in (*range(65),127,128,129,255,256,257):
        for shape,divisor in [('distinct',1),('duplicates',3)]:
            values = {2*(i//divisor) for i in range(n)}
            for target,flag in product(range(-1,2*n+2),range(2)):
                label,*fields = next(lines).split()
                size,key,variant,status,steps,tests,old,new = map(int,fields)
                assert (label,size,key,variant)==(shape,n,target,flag)
                assert tests == 2*steps-(status==1)
                if not flag:
                    assert status == int(target in values) and steps <= n.bit_length()
                    if target == -1:
                        assert steps == n.bit_length()
                elif status == 3:
                    assert old==new==1
                elif status == 2:
                    assert old//2 < new < old
    assert next(lines).split()[:6] == ['unsorted','4','8','0','0','2']
    assert not list(lines)


def recurrences(merge,nested):
    sizes = [*range(97),127,128,129,255,256,257]
    writes,bound,wrong = [0,0],[0,0],[0,0]
    for n in range(2,258):
        i,j = n//2,(n+1)//2
        writes.append(n+writes[i]+writes[j])
        bound.append(n-1+bound[i]+bound[j])
        wrong.append(n+2*wrong[i])
    assert sum(writes[n]>wrong[n] for n in sizes)==93
    cases = merge['observations']
    assert len(cases)==417 and [(x['size'],x['accepted']) for x in cases if x['shape']=='bad_split']==[(0,True),(1,True),(2,False),(3,False),(16,False)]
    for shape,hits in [('ascending',3),('descending',4),('duplicates',9),('alternating',103)]:
        rows = [x for x in cases if x['shape']==shape]
        assert [x['size'] for x in rows]==sizes
        for x,n in zip(rows,sizes):
            assert x['accepted'] and x['output_writes']==x['copyback_writes']==writes[n]
            assert x['comparisons'] <= x['comparison_bound']==bound[n]
        assert sum(x['comparisons']==bound[x['size']] for x in rows)==hits
    sizes = [*range(65),128,256]
    rows = nested['observations']
    assert len(rows)==268 and {(x['program'],x['size']) for x in rows} == set(product(
        ['outer_index_base','outer_index_extra','size_base','size_extra'],sizes))
    for name,(a,b,c) in [('unit',(1,1,1)),('effect_weighted',(2,5,3))]:
        total = [0]*4
        for x in rows:
            n = x['size']
            square = x['program'].startswith('size')
            extra = x['program'].endswith('extra')
            count = n*n if square else n*(n-1)//2
            guarded = n*(n+1)//2 if square else 0
            assert x['events']==[count,guarded,count*extra] and x['result']==n
            base = a+c*extra
            exact = count*base + guarded*b
            assert x['costs'][name]==dict(rectangular=n*n*(base+b),dependent=count*(base+b),
                                         exact=exact,omit_guard=count*base)
            for i,v in enumerate((n*n*(base+b)>exact,count*(base+b)>exact,guarded>0,count*extra>0)):
                total[i] += v
        assert total == [262,260,132,131]


def inference(pilot,review):
    cases = review['rows']
    assert len(cases)==len(pilot['rows'])==14
    labels = 'proved refuted proved refuted proved refuted unknown conditional refuted unsupported unsupported refuted unsupported unsupported'.split()
    costs = {1:lambda n:(n,0),3:lambda n:(n*n,n),5:lambda n:(n*n+n,2*n),
             8:lambda n:(n*n,n),11:lambda n:(n+128*(n>32),n)}
    agreements = []
    for i,(row,old) in enumerate(zip(cases,pilot['rows'])):
        assert row['case']==old['case']['id'] and row['independent_label']==labels[i]
        assert old['finite_scaling']['disposition']==row['finite']
        if row['finite']=='finite-agreement':
            agreements.append(labels[i])
        if i in costs:
            n,x,y = next((n,x,y) for n in range(65) for x,y in [costs[i](n)] if x>y)
            assert row['least_violation']==dict(size=n,cost=x,budget=y)
    assert len(agreements)==7 and agreements.count('proved')==3
    assert sum(x['kernel']=='kernel-checked' for x in cases)==9


def checks(root):
    def load(folder):
        return json.loads((root/(folder+'-01')/'evidence.json').read_text())
    search(root/'BINARY-SEARCH-COST-01',load('BINARY-SEARCH-COST'))
    recurrences(load('MERGE-RECURRENCE'),load('NESTED-LOOP-COST'))
    inference(load('INFERENCE-VECTORS'),load('INFERENCE-ADJUDICATION'))
    call = load('CALL-COST-BINDING')
    snapshots = call['snapshots']
    assert len({x['case'] for x in snapshots})==len(snapshots)==11
    assert sum(x['actual_budget_status']=='refuted' for x in snapshots)==5
    for x in snapshots:
        d = x['decisions']
        assert d['functional_contract']=='proven'
        assert d['same_exact_key']==('proven' if x['case']=='base' else 'unknown')
        assert d['checked_rebind']==(x['actual_budget_status'] if x['current']==x['offered'] else 'unknown')
    assert Counter(x['decisions']['checked_rebind'] for x in snapshots)==dict(proven=4,refuted=3,unknown=4)
    assert (len(call['model_axioms']),len(call['claim_axioms']))==(2,7)
    loop = load('LOOP-CALL-CORRESPONDENCE')
    assert len(loop['rows'])==16 and len(loop['omitted_node_controls'])==4
    for key,r in loop['rows'].items():
        level,mode,provider = key.split('/')
        assert r['count']==66 and r['differences']['return']==64*(mode=='omitted-tail')
        if mode=='declared':
            assert r['differences']['cost']==0 and r['over_original_budget']==57*(provider=='expensive')
        if mode in ('extra-tick','wrong-provider'):
            assert r['differences']['cost']==63
    profiles = load('PARALLEL-EXPECTED-OUTPUT')
    assert sum(5*2**n for n in range(11))==profiles['parallel']['cases']==10235
    assert sum(4*(n+1) for n in range(17))==profiles['output']['cases']==612
    different = 0
    for n in range(1,129):
        avg = Fraction(sum(range(1,n+1)),n)
        means = (avg,(3*avg+n)/4,(avg+n)/2)
        assert means == (Fraction(n+1,2),Fraction(5*n+3,8),Fraction(3*n+1,4))
        different += len(set(means))==3
    assert different==127
    fifo = load('READ-LOWER-AND-QUEUE')
    assert sum(2**i for i in range(13))==8191
    assert sum(i*2**(i-1) for i in range(1,13))==fifo['query_cases']['indistinguishable_pairs']==45057
    histories,all_steps = 0,[]
    pending = [(0,0,[])]
    while pending:
        incoming,outgoing,steps = pending.pop()
        histories += 1
        all_steps.extend(steps)
        assert sum(steps)+2*incoming<=3*len(steps)
        if len(steps)<12:
            pending.append((incoming+1,outgoing,steps+[1]))
            if outgoing:
                pending.append((incoming,outgoing-1,steps+[1]))
            elif incoming:
                pending.append((0,incoming-1,steps+[2*incoming+1]))
    assert (histories,len(all_steps),max(all_steps),sum(x>3 for x in all_steps))==(1912,20837,23,2744)
    lower = load('RESOURCE-AWARE-LOWERING')
    assert set(lower['invalidation'].values())=={'stale-evidence'} and lower['unknown_foreign']=='unknown-foreign-cost'
    gates = Counter()
    for opt,w,mode in product(('-O0','-O2'),(3,7),('direct','grouped','repeated','erase')):
        result = Counter()
        for n in range(64):
            calls = dict(direct=n,grouped=(n+1)//2,repeated=2*n,erase=0)[mode]
            result['observation-refused' if n and mode=='erase' else
                   'budget-refused' if calls+w*n>4*n else 'admitted'] += 1
        assert lower['regression_dispositions'][f'{opt}/{w}/{mode}']==result
        gates.update(result)
    assert gates=={'admitted':268,'budget-refused':504,'observation-refused':252}
    ir = load('RESOURCE-CONTRACT-IR')
    assert sum(1+2*n+k<=1+3*n and k<=n for n in range(65) for k in range(n+1))==ir['finite_size_pairs']==2145
    assert ir['untrusted_certificate_refused'] and ir['substituted_log_refused']
    assert Counter(v for r in ir['kernel_results'].values() for v in r.values())=={'kernel-checked':8,'kernel-refused':2}

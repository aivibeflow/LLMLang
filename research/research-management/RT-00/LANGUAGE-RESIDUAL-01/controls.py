"""Independent finite calculations and archived joins. Never invoke producers."""
from collections import Counter
from hashlib import sha256
from itertools import product
import json

CHECKED = {
    "31.1":"Recompute partition sizes from four shadow prerequisites and five remaining gates",
    "50.2":"Check original bytes of 23 templates and distinguish archived scripts",
    "121.1":"Sum action breakdown and compare raw count",
    "122.1":"Sum action breakdown and compare raw count",
    "155.1":"Sum action breakdown and compare raw count",
    "157.1":"Reconcile 3408 raw rows with 2448 state-changing edges",
    "158.1":"Derive 1840 excess nonstuttering rows relative to distinct pairs",
    "164.1":"Rejoin both seeds by case and slot and check replies, token counts and verdicts",
    '4.1':'Recount initial strict and generated decisions against format and exact bytes',
    '4.2':'Recount actual shared calls and final per-route results',
    '137.1':'Sum the three projection counters in each archived seed, no ELF execution',
    '165.1':'Rejoin strict and normalized judgments by held-out id',
    '165.2':'Compare paired normalized response bytes only',
    '175.1':'Re-enumerate common order-domain edits using the direction extension',
    '179.1':'Check all subsets against the two archived admission fields',
    '191.1':'Rebuild 484-trace source and twelve candidate sets',
    '219.1':'Check 25 negative-sum and nonnegative cases against solver and policy',
    '229.1':'Recount 192 status rows with oracle comparison and paired query identities',
    '233.1':'Recompute outcome routing for 108 controls across eighteen cases',
    '279.1':'Recount 144 histories using observed reader and final balances',
    '284.1':'Enumerate 511 squared pairs from independent subset semantics',
    '297.1':'Count joint feasibility and both shortcut errors by coordinate products',
    '358.2':'Check exact responses, retry presence and unsupported task per surface',
    '363.2':'Join 54 raw records to verdicts and recount accepted edits and wall costs',
}


def formats(read):
    root='RT-01/BAML-QWEN-CONTROLLED-FORMAT-03/'
    cases={c['id']:c['format'] for c in read(root+'evaluation.json')}
    rows=read(root+'evaluation-raw.json')['rows']
    assert len(rows)==len(cases)==8 and {r['id'] for r in rows}==cases.keys()
    counts=Counter()
    for row in rows:
        for i,a in enumerate(row['attempts']):
            assert a['index']==i and a['reply_hex']==a['prefix_hex']+a['emitted_suffix_hex']
            clients=a['pair']['clients']
            strict=clients['strict']['semantic']['accepted']
            assert clients['baml']['semantic']['accepted']
            fenced=bytes.fromhex(a['reply_hex']).strip().startswith(b'```')
            assert strict!=fenced
            if not i:
                assert (cases[row['id']]=='bare')==strict
            counts[i,strict]+=1
        assert strict
    assert counts=={(0,True):4,(0,False):4,(1,True):4}
    root='RT-01/XGRAMMAR-QWEN-NORMALIZED-01/'
    rows=read(root+'evaluation-raw.json')['requests']
    ids={c['id'] for c in read(root+'evaluation.json')}
    pairs={(r['case'],r['arm']):r for r in rows}
    arms=['unconstrained','xgrammar']
    assert len(rows)==16 and set(pairs)==set(product(ids,arms))
    for view,expected in [('strict_semantic',[0,2]),('semantic',[2,2])]:
        assert [sum(pairs[c,a][view]['status']=='accepted' for c in ids) for a in arms]==expected
    assert sum(len({pairs[c,a]['normalized_reply_hex'] for a in arms})==1 for c in ids)==7
    runs=read('RT-01/T41-BINARY-ARITHMETIC-PATHS-01/evidence.json')['comparison']
    assert runs['37']['observations']==runs['91']['observations']
    obs=runs['37']['observations']
    for field,n in zip(('cases','instructions','load_counts','skipped_suffix'),(2586,197992,11181,3852)):
        assert set(obs[field])=={'total','tag','index'} and sum(obs[field].values())==n


def requirements(read):
    gates=read('RT-02/EVIDENCE-GATES-01/evidence.json')['factorial_controls']
    names={k for k in gates if '+' not in k and k!='all_applicable'}
    subsets={frozenset(k.split('+')) if k!='all_applicable' else frozenset() for k in gates}
    assert len(names)==6 and len(subsets)==len(gates)==64 and all(s<=names for s in subsets)
    for name,r in gates.items():
        assert r['contract_admission']==r['closed_implementation_claim']==(name=='all_applicable')
    cases=read('RT-02/SEMANTIC-DIRECTION-01/evidence.json')['complete_domain_cases']
    names='original omitted_exception added_notification longer_deadline shorter_deadline flipped_exception shifted_origin expanded_scope shifted_scope shifted_condition redundant_addition contradictory_addition'.split()
    assert set(names)==cases.keys()
    # 10 represents absent. Payment at 0 and reservation observation at 2.
    allowed={key:set() for key in cases}
    for row in product(range(2),range(2),range(11),range(11)):
        retail,success,c,n=row
        positive=retail and success
        negative=retail and not success
        exception=not negative or c==10
        normal=not positive or c<=5
        original=exception and normal
        results=[original,normal,original and (not positive or n<=5),
                 exception and (not positive or c<=7),exception and (not positive or c<=3),
                 normal and (not negative or c!=10),exception and (not positive or 2<=c<=7),
                 exception and (not success or c<=5),exception and (retail or not success or c<=5),
                 exception and (not negative or c<=5),original,original and not positive]
        for key,ok in zip(names,results,strict=True):
            if ok:
                allowed[key].add(row)
    base=allowed['original']
    for key,values in allowed.items():
        r=cases[key]
        assert r['traces']==484 and r['source_allowed']==len(base)==319
        assert r['candidate_allowed']==len(values)
        assert (r['candidate_only'],r['source_only'])==(len(values-base),len(base-values))


def routes(read):
    rows=read('RT-03/DIFFERENCE-CERTIFICATE-01/evidence.json')['matrix']
    assert len(rows)==25 and {tuple(r['bounds']) for r in rows}==set(product(range(-2,3),repeat=2))
    for r in rows:
        negative=sum(r['bounds'])<0
        assert r['solver']==('unsat' if negative else 'sat')
        assert (r['checked_policy']==['infeasible',False])==negative
        assert r['raw_policy'][1] and r['checked_policy'][1]!=negative
    rows=read('RT-03/QFLIA-RESOURCE-CONTROLS-01/evidence.json')['rows']
    assert len({(r['backend'],r['work_limit'],r['query_sha256']) for r in rows})==len(rows)==192
    assert set(Counter(r['query_sha256'] for r in rows).values())=={8}
    assert all(r['status'] in ('unknown',r['oracle']) and r['retained_without_evidence'] for r in rows)
    for backend,triple in [('cvc5',(19,22,55)),('z3',(20,14,62))]:
        assert Counter(r['status'] for r in rows if r['backend']==backend)==dict(zip(('sat','unsat','unknown'),triple))
    gate=read('RT-03/ROUTE-RESOURCE-GATE-01/evidence.json')
    outcomes=Counter()
    assert len({c['route'] for c in gate['cases']})==len(gate['cases'])==18
    for c in gate['cases']:
        assert c['route']!=c['format_variant_route']
        assert len({(r['backend'],r['limit']) for r in c['controls']})==len(c['controls'])==6
        for r in c['controls']:
            expected='possible-unresolved'
            if r['status']!='unknown':
                assert r['status']==('unsat' if c['negative'] else 'sat')
                expected='pruned' if c['negative'] else 'possible-verified'
            assert r['outcome']==expected
            outcomes[expected]+=1
    assert outcomes==gate['totals']=={'possible-unresolved':54,'possible-verified':18,'pruned':36}


def contracts(read):
    # Count distinct choices at one input, then multiply across independent inputs.
    rel=read('RT-04/CONTRACT-RELATIONS-01/evidence.json')['counts']
    full=shared=0
    for public,provider in product(range(8),repeat=2):
        valid=not public or (provider!=0 and not (provider & ~public))
        full+=valid
        shared+=valid or not provider
    # Empty public permits all 512. Empty provider adds 511 nonempty
    # publics only to the shared-input test.
    assert rel['ordered_pairs']==511**2
    assert rel['global_refinement']==full**3-512==19171
    assert rel['unsafe_intersection_only']==shared**3-1023-19171==19110

    joint=read('RT-04/JOINT-CONTRACTS-01/evidence.json')['counts']
    feasible=both=extra=miss=0
    for a,b,u,v in product(range(2),range(2),range(16),range(16)):
        left=u if a else 15
        right=v if b else 15
        feasible+=bool(left and right)
        both+=bool(left & right)
        extra+=bool(left & right) if a and b else 1
        miss+=bool(u & v) if a or b else 1
    assert joint['individually_feasible_pairs']==feasible**2==923521
    assert joint['jointly_feasible_pairs']==both**2==829921
    assert joint['individually_feasible_but_disjoint_pairs']==feasible**2-both**2==93600
    # A strict difference needs a nonempty larger set at both inputs
    # and a strict local difference on at least one.
    assert joint['overlap_only_false_admission_pairs']==extra**2-(extra-2*16*15)**2==674880
    losses=sum(bool(u & ~v) for u,v in product(range(16),repeat=2))
    assert joint['unconditional_intersection_false_refusal_pairs']==both**2-(both-2*losses)**2==515200

    visibility=read('RT-04/CANCELLATION-VISIBILITY-01/evidence.json')
    rows=visibility['cases']
    assert len({(c['mode'],*c['initial'],c['amount'],c['cancelled'],c['granted']) for c in rows})==len(rows)==144
    for mode,visible,failed in [('transaction',0,0),('compensate',12,0),('skip-compensation',12,6)]:
        sample=[c for c in rows if c['mode']==mode]
        cancelled=[c for c in sample if c['outcome']=='cancelled']
        assert sum(c['cancelled'] for c in sample)==24
        assert all(c['reader']['after-settlement']==c['final'] for c in sample)
        observed=sum(c['reader']['between-writes']!=c['initial'] for c in sample)
        lost=sum(c['final']!=c['initial'] for c in cancelled)
        assert (len(sample),len(cancelled),observed,lost)==(48,6,visible,failed)
        assert visibility['summary'][mode]==dict(cases=48,cancelled=6,early_visibility=visible,failed_restoration=failed)


def syntax(read,files):
    profiles=['infix/1','json-tree/1','s-expression/1']
    records=read('RT-31/PINNED-PROFILE-TRIALS-01/evidence.json')['rows']
    assert len(records)==7 and 'unsupported-async' in records
    for task,profiles_ in records.items():
        assert set(profiles_)==set(profiles)
        for row in profiles_.values():
            unsupported=task=='unsupported-async'
            assert row['first']=='UNSUPPORTED'
            assert row['retry']==(None if unsupported else 'UNSUPPORTED')
            assert row['final_disposition']==('unsupported' if unsupported else 'unexpected-refusal')
    for edition,expected in [('',[0,0,0]),('serial/',[8,4,4])]:
        root='RT-31/RT31-LOCAL-EDIT-01/'+edition
        b=files[root+'heldout.json']
        result=read(root+'results.json')
        assert sha256(b).hexdigest()==result['raw']
        pairs=list(zip(map(json.loads,b.splitlines()),result['verdicts'],strict=True))
        assert len({(r['profile'],r['index']) for r,_ in pairs})==len(pairs)==27
        for p,count in zip(profiles,expected):
            group=[(r,v) for r,v in pairs if r['profile']==p]
            assert len(group)==9 and all(r['phase']=='heldout' for r,v in group)
            assert sum(v['status']=='unsupported' and r['family']=='unsupported' for r,v in group)==1
            scored=[v for r,v in group if r['family']!='unsupported']
            assert len(scored)==8 and all((v['status']=='accepted')==(v['graph_sha256']==v['target_sha256']) for v in scored)
            assert sum(v['status']=='accepted' for v in scored)==result['costs'][p]['accepted']==count
            assert sum(r['wall_ns'] for r,v in group)==result['costs'][p]['wall_ns']


def run(read,files):
    for control in workload,formats,requirements,routes,contracts:
        control(read)
    syntax(read,files)


def workload(read):
    adoption=read('RT-01/ADOPTION-READINESS-01/evidence.json')
    assert adoption['total_profiles']==3**9
    assert adoption['profiles']=={'canary-candidate':1,'effect-free-shadow-candidate':3**5-1,
                                  'study-only':3**9-3**5}
    for package,states,edges,excess in [
        ('T31-FIFO-MUTEX',1423,2034,0),('T32-BOUNDED-FIFO',287,366,0),
        ('T52-GENERATION-QUEUE',980,1452,0),('T54-DISTRIBUTED-PAYMENT',960,2448,960)]:
        obj=read('RT-01/'+package+'-01/evidence.json')
        graph=obj.get('reference',obj.get('graph'))
        assert graph['states']==states and graph['edges']==edges
        assert sum(graph.get('actions',graph.get('by_action')).values())==edges
        assert graph.get('edge_rows',graph.get('rows'))-edges==excess
    graph=read('RT-01/T55-SCHEDULER-REFINEMENT-01/evidence.json')['graph']
    assert graph['raw_edges']-graph['unlabeled_stutters']==9992
    assert 9992-graph['state_changing_edges']==1840
    for seed in ['37','91']:
        obj=read('RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/raw/heldout-'+seed+'.json.gz')
        assert str(obj['seed'])==seed
        tasks=obj['records']
        assert set(tasks)=={'held-birch','held-iris','held-elm'}
        for mask,n in [('free',432),('schema',266)]:
            total=0
            for name,record in tasks.items():
                fork,independent=[record[p+'/'+mask]['rows'] for p in ('fork','independent')]
                assert len(fork)==len(independent)==2
                for x,y in zip(fork,independent):
                    for k in ('reply_hex','generated_ids_including_eos','prompt_sha256','verdict'):
                        assert x[k]==y[k]
                    assert bytes.fromhex(x['reply_hex'])==x['reply'].encode()
                    assert (x['verdict']=='accepted')==(mask=='schema')
                    if mask=='schema':
                        assert x['stop']=='eos' and json.loads(x['reply'])['task']==name
                    else:
                        assert len(x['generated_ids_including_eos'])==x['budget']==72
                    total+=len(x['generated_ids_including_eos'])
            assert total==n

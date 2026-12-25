"""Recompute selected claims from pinned inputs without rebuilding proof toolchains."""
from collections import Counter
import csv
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

if not __debug__:
    raise RuntimeError('enable assertions')

POB = 'PROOF-OBLIGATION-BENCHMARK/'
FULL = POB+'C3-FULL-ROSTER-01/'


def digest(data):
    return sha256(data).hexdigest()


def smoke(files):
    # Reproduce the producer's finite verdicts. This is NOT an independent oracle.
    with TemporaryDirectory() as tmp:
        for key, value in files.items():
            if key.startswith(POB):
                rel = Path(key.removeprefix(POB))
                if rel.parts[0] == 'cases' or len(rel.parts) == 1:
                    path = Path(tmp)/rel
                    path.parent.mkdir(exist_ok=True)
                    path.write_bytes(value)
        result = json.loads(subprocess.check_output(
            [sys.executable, '-B', 'run.py', 'run'], cwd=tmp, timeout=120))
    old = json.loads(files[FULL+'finite.json'])
    new_python, old_python = result.pop('python'), old.pop('python')
    assert old == result
    print('finite replay matches excluding python', old_python == new_python)


def obligations(read, files):
    old = read(POB+'C3-OBLIGATION-AUDIT-01/audit.json')
    update = read(POB+'C3-RESIDUAL-REVIEW-01/audit.json')
    assert update['previous_audit_sha256'] == digest(files[POB+'C3-OBLIGATION-AUDIT-01/audit.json'])
    expected = read(FULL+'expected.json')
    finite = read(FULL+'finite.json')['records']
    summary = read(FULL+'summary.json')
    assert len(old['cases']) == len(expected) == 40
    before, controls, linked = {}, {}, []
    for n, (case, frozen) in enumerate(zip(old['cases'],expected),1):
        key = f'POB-{n:03}'
        source = POB+'cases/'+key+'.json'
        spec = read(source)
        assert spec['id'] == case['id'] == frozen['case'] == key
        assert digest(files[source]) == case['case_sha256']
        for field in ('scope','revision'):
            assert spec[field] == case[field] == frozen[field]
        assert spec['obligations'] == frozen['obligations'] and spec['obligations']
        assert len(case['obligations']) == len(spec['obligations'])
        for ob, record in zip(spec['obligations'],case['obligations']):
            assert all(record[k] == v for k,v in ob.items())
            subject = key+'/'+ob['id']
            assert subject not in before and record['observed'] and record['missing_scope']
            before[subject] = record['coverage']
            routes = summary['bindings'][subject]
            assert routes and len(routes) == len(set(routes))
            if n in (6,25):
                assert routes == ['strict']
            else:
                assert all(int(p.split('-')[0]) == n for p in routes)
        variants = {v['id']:v['expected'] for v in spec['variants']}
        assert variants == frozen['controls']
        for name, label in variants.items():
            controls[key,name] = (case['case_sha256'],spec['revision'],label)
        for role in ('report','receipt','independent_summary'):
            if role not in case['evidence']:
                assert role == 'independent_summary'
                continue
            ref = case['evidence'][role]
            path = POB+ref['path']
            assert digest(files[path]) == ref['sha256']
            linked.append([key,role,path,ref.get('revision'),ref.get('staged_blob'),ref['sha256']])
    assert len(linked) == 95
    assert set(before) == summary['bindings'].keys() and len(before) == 56
    assert Counter(before.values()) == dict(bounded_full=34,conditional=14,projection_only=8)
    assert len(finite) == len(controls) == 108
    assert Counter(r['status'] for r in finite) == dict(bounded_pass=68,disproven=40)
    for r in finite:
        pair = r['case_id'],r['variant']
        assert pair in controls and controls.pop(pair) == (r['case_sha256'],r['revision'],r['status'])
        assert (r['counterexample'] is None) == (r['status']=='bounded_pass')
    reviewed = set()
    for row in update['residual_review']:
        subject = row['case']+'/'+row['id']
        original = next(c for c in expected if c['case']==row['case'])
        assert {k:row[k] for k in ('id','claim','dependencies')} in original['obligations']
        assert subject not in reviewed and before[subject] == row['before'] == 'projection_only'
        before[subject] = row['after']
        reviewed.add(subject)
    assert len(reviewed)==8 and Counter(before.values()) == dict(bounded_full=38,conditional=15,projection_only=3)
    assert {k for k,v in before.items() if v=='projection_only'} == {
        'POB-006/O1','POB-025/O1','POB-025/O2'}
    return linked, before


def profile(raw, profile):
    key, name, route, status, count = profile
    assert raw['profile'] == key
    *edits, final = raw['calls']
    method, request, reply = final
    assert method == 'verify_workspace'
    assert request['workspace_id'] == reply['workspace_id'] == edits[-1][2]['workspace_id']
    assert request['expected_revision'] == reply['revision'] == edits[-1][2]['revision']
    ids = {k:v for _,_,result in edits for k,v in result.get('identities',{}).items()}
    assert name in ids and any(op.get('id')==name and op['op']=='put_function'
                               for _,edit,_ in edits for op in edit['operations'])
    report = reply['report']['report']
    expected = {'1-drop':'REJECTED','2-skip':'UNKNOWN','20':'PARTIALLY_VERIFIED'}
    assert report['status'] == status == expected.get(key,'VERIFIED')
    assert reply['report']['ok'] == (status in ('VERIFIED','PARTIALLY_VERIFIED'))
    n = int(key.split('-')[0])
    fields = {2:('sequence_checks','z3.sequence'),5:('state_construction_checks','z3.state'),
              20:('concurrency_checks','bounded.concurrency'),28:('managed_region_checks','z3.state'),
              36:('floating_checks','z3.f64')}
    field, target = fields.get(n,('checks','boogie.scalar'))
    assert route == target and count == len(report[field])
    if field == 'checks':
        assert not raw['z3'] and len(raw['boogie']) == 1
        assert digest(raw['boogie'][0].encode()) == report['boogie_source_sha256']
        assert ids[name] in {report['identities'][r['function']]['implementation_hash'] for r in report[field]}
        if key=='1-drop':
            row, = report[field]
            assert row['body']=='error' and row['refinement']=='verified' and row['body_counterexamples']
    else:
        assert not raw['boogie'] and bool(raw['z3']) == (n!=20)
        for row in report[field]:
            assert row['implementation_hash'] == ids[name] and row['contract_hash'] in ids.values()
            assert row['status'] == ('UNKNOWN' if key=='2-skip' else 'VERIFIED')
            if n==20:
                assert row['possible_results']==[-1,6,9,10] and report['primitive_boundaries']


def dispatch(read, files):
    summary = read(FULL+'summary.json')
    profiles = summary['profiles']
    keys = {str(i) for i in range(1,41)} - {'5','6','25'}
    keys.update(f'5-{i}' for i in range(10))
    keys.update(('1-drop','2-skip','31-locate','29-O2','32-O2','34-O2'))
    assert len(profiles) == len(keys) == 53 and {p[0] for p in profiles} == keys
    assert Counter(p[2] for p in profiles) == summary['routes'] == {
        'boogie.scalar':38,'z3.sequence':2,'z3.state':11,'bounded.concurrency':1,'z3.f64':1}
    for p in profiles:
        profile(read(FULL+'raw/'+p[0]+'.json'),p)
    strict = read(FULL+'raw/strict.json')['cases']
    # At the inner marker deferred failure still owns the last resource.
    cleanup = [list(range(n)) for n, failure in product(range(4),[False,True]) if not failure or not n]
    admitted = [(n,i) for n,i in product(range(4),range(-1,4)) if 0<=i<n]
    assert len(admitted)==6
    passed = {'cleanup_deferred':[len(cleanup)],'cleanup_reference':[8],
              'direct_shifted':[sum(i+1<n for n,i in admitted),sum(i+1==i for _,i in admitted)],
              'direct_reference':[6,6],'direct_alternative':[sum(n-(n-i)==i for n,i in admitted)]*2}
    assert strict.keys()==passed.keys()
    for name, row in strict.items():
        status = 'PROCESS_CASES_PENDING' if name.startswith('cleanup') else 'UNSUPPORTED'
        assert row['commit']['result']['code']=='VerificationFailed'
        assert row['verify']['report']['report']['status']==status
        assert row['verify_backend_inputs']==row['verify_and_commit_backend_inputs']==dict(boogie=[],z3=[])
        counts = summary['residuals']['cases'][name]['oracle_counts']
        assert counts == {f'O{i}':{'pass':v,'total':8 if len(passed[name])==1 else 6}
                          for i,v in enumerate(passed[name],1)}
    keys = {'raw/'+k+'.json' for k in keys} | {'raw/strict.json','finite.json'}
    for line in files[FULL+'SHA256SUMS'].decode().splitlines():
        sha,path = line.split()
        assert path in keys and digest(files[FULL+path])==sha
        keys.remove(path)
    assert not keys


def transitions(files):
    def rows(tool):
        key = POB+tool+'-transition-state-results/outcomes.csv'
        return list(csv.reader(files[key].decode().splitlines()))[1:]
    lean, tlc = rows('lean'),rows('tlc')
    smt = files[POB+'smt-transition-state-results/stdout.txt'].decode().splitlines()
    assert len(lean)==len(tlc)==len(smt)-2==798 and smt[-2:]==['sat','unsat']
    assert Counter(smt[:-2]) == dict(unsat=712,sat=86)
    for i, (a,b,label) in enumerate(zip(lean,tlc,smt)):
        assert a[0] == f'check{i:04}' and b[0] == str(i+1)
        assert a[1:-1] == b[1:] and a[-1]=='kernel-checked'
        assert a[-2] == ('equal' if label=='unsat' else 'different')


def finite(read):
    rows = read('CONTRACT-CNL-FULL-FORM-MUTATIONS-01/evidence.json')['records']
    assert len(rows)==7992
    semantics(read('CONTRACT-CNL-FULL-FORM-MUTATIONS-01/evidence.json'))
    assert sum(r.get('round_trip') is True and r['exact_roster_refused'] for r in rows)==7792
    changed = Counter(r['axis'] for r in rows if r.get('changed_observations'))
    assert changed == {'insertion':4608,'omission-nonempty':78,'role':80,'quantifier':80,
                       'polarity':80,'state':16,'time':96,'effect':16}
    assert sum(changed.values())==5054 and 7792-sum(changed.values())==2738
    for mode in ('sentences','hybrid'):
        assert sum(bool(r.get('changed_observations')) for r in rows if r['mode']==mode)==2527
    assert sum(bool(r.get('refuted_observations_admitted')) for r in rows)==154
    assert Counter(r['mode'] for r in rows)==dict(sentences=3996,hybrid=3996)
    # Derive logical witnesses from the contracts, independent of the finite runner.
    lists = [x for n in range(4) for x in product((-1,0,1),repeat=n)]
    assert len(lists)==40 and sum(sum(x)!=sum(x[:-1]) for x in lists)==26
    first = [(x.index(k) if k in x else -1, x, k) for x in lists for k in (-1,0,1)]
    assert sum(i==0 for i,x,k in first)==39
    assert sum(k in x and i!=len(x)-1-x[::-1].index(k) for i,x,k in first)==24
    assert sum(len(set(x))!=len(x) for x in lists)==24
    assert sum(sorted(x)!=sorted(x,reverse=True) for x in lists)==30
    assert sum(not -8<=a+b<=7 for a,b in product(range(-8,8),repeat=2))==64
    loads = [(x,i) for n in range(4) for x in product((0,128,255),repeat=n) for i in range(n)]
    assert len(loads)==102 and sum(i+1==len(x) for x,i in loads)==39
    assert sum(i+1<len(x) and x[i]==x[i+1] for x,i in loads)==21
    counts = Counter(tuple(row.count(i) for i in range(4)) for row in product(range(4),repeat=4))
    assert counts[1,1,1,1]==24 and counts[2,0,0,2]==counts[0,2,2,0]==6


def logos(read):
    raw = read('RT-07/LOGOS-NATIVE-AXIOM-ORIGINS-01/origins.json.gz')
    old = read('RT-07/LOGOS-VERDICT-PROOF-01/rebuild-evidence.json')
    assert raw['compiled_api']['olean_sha256']==old['api_correct_olean_sha256']
    assert raw['compiled_api']['module_source_sha256']==old['api_correct_source_sha256']
    decl = raw['declarations']
    standard = {'propext','Classical.choice','Quot.sound'}
    assert standard <= decl.keys() and len(decl)==2121
    histogram = Counter()
    for name in decl.keys()-standard:
        item = decl[name]
        assert name == item['name'] and not item['is_unsafe']
        assert item['proposition_shape']=='Bool equality to true'
        assert name.startswith('_private.'+item['module']+'.') and '._native.native_decide.' in name
        histogram[item['module']] += 1
    assert histogram == {k:v['native_axioms'] for k,v in raw['module_inputs'].items()}
    assert len(histogram)==194 and histogram['Cpc.Proofs.Rules.Bool_not_ite_elim']==601
    identity = digest(('\n'.join(sorted(decl))+'\n').encode())
    matches = [r for r in old['theorems'].values() if r['set_sha256']==identity]
    assert len(matches)==4 and all(r['native_decide_axioms']==2118 for r in matches),len(matches)


def recovery(read):
    sessions = read('RT-07/SOLVER-SESSION-RECOVERY-01/evidence.json')['solvers']
    for engine, wrong in [('cvc5',0),('z3',4)]:
        rows = sessions[engine]['cases']
        negative = [r for r in rows if r['quarantined']]
        assert len(rows)==9 and len(negative)==7
        mismatch, repaired = set(), 0
        for r in negative:
            assert r['after_fail_closed']=='unresolved-context'
            tail = r['original']['frames'].get('tail',[])
            assert [s for s in tail if s in ('sat','unsat')] == (
                [r['blind_tail']] if r['blind_tail'] else [])
            if r['fresh_tail']:
                repaired += 1
                assert [s.strip('"') for s in r['fresh']['stdout']]==['begin_fresh',r['fresh_tail'],'end_fresh']
                if r['blind_tail'] and r['blind_tail']!=r['fresh_tail']:
                    mismatch.add(r['case'])
            if engine=='z3' and r['case']=='unsupported_command':
                assert r['original']['exit']==0 and r['blind_tail']=='sat' and r['fresh_tail']=='unsat'
        assert repaired==6 and len(mismatch)==wrong


def issuers(read):
    response = read('RT-32/MAINTAINED-ISSUER-SURFACE-01/observation.json')
    sample = response['full_single_observation']
    assert len(sample['tools']['tools'])==10 and len(sample['resource_templates']['resourceTemplates'])==4
    assert sample['empty_read']=={'packages':[]}
    hashes = {k:digest(json.dumps(v,sort_keys=True,separators=(',',':')).encode()) for k,v in sample.items()}
    assert response['observed_stores']==dict.fromkeys(('memory','json','sqlite'),hashes)
    policy = read('RT-32/STORED-CALLEE-ISSUER-01/evidence.json')
    valid = []
    for tool in ('first_lean','second_lean'):
        e = policy[tool]
        valid.append(dict(checker=e['tool_sha256'],compiled=e['compiled_sha256'],source=e['source_sha256'],
                          obligation=e['obligation'],claim='provider () = 42',theorem='exactCallee'))
    tally = Counter()
    for row in policy['offline_case_results'].values():
        permitted = set(row['approved'])-set(row['revoked'])
        matches = {c['checker'] for c in row['candidates'] if c in valid and c['checker'] in permitted}
        assert matches == set(row['compatible_checkers'])
        assert row['disposition']==('closed' if matches else 'conditional')
        tally[row['disposition']]+=1
    assert tally==dict(conditional=7,closed=4)
    for seed in (37,91):
        cases = read(f'RT-32/STORED-CALLEE-CHECKER-REPLAY-01/exact-{seed}.json')['checks']
        assert len(cases)==7
        verified = set()
        for phase, record in cases.items():
            new, = record['new']
            assert new['obligationHash']==valid[0]['obligation']
            assert new['status']==('ERROR' if 'missing' in phase else 'VERIFIED')
            if new['status']=='VERIFIED':
                verified.add(new['toolchainDigest'])
        assert len(verified)==1
        old = {r['toolchainDigest'] for r in cases['cold_missing']['retained'] if r['status']=='VERIFIED'}
        assert len(old)==1 and not old.intersection(verified)
        rows = read(f'RT-32/PORTABLE-PROVIDER-CLOSURE-01/replay-{seed}.json')['versions']
        assert set(rows)=={'1','2','3'}
        for version, row in rows.items():
            assert row['local_status']=='VERIFIED'
            assert row['terminal_status']==('UnsupportedProfile' if version=='2' else 'VERIFIED')
            assert row['publication']==('UnsupportedProfile' if version=='2' else 'published')


def semantics(data):
    """Derive three-valued outcomes with bitsets over the retained 64 observations."""
    domain = data['domain']
    assert len(domain)==64
    all_bits = (1<<64)-1

    def holds(record,pred,arg):
        if pred=='indexed-result':
            values=record[arg]
            i=record['index']
            return (values[i] if 0<=i<len(values) else None)==record['result']
        if pred=='preserve-array':
            return record['pre']==record['post']
        if pred=='release-once':
            states={}
            for action,item in record['trace']:
                if action=='acquire' and item not in states:
                    states[item]='live'
                elif action=='release' and states.get(item)=='live':
                    states[item]='closed'
                else:
                    return False
            return 'live' not in states.values()
        if pred=='service-opportunity':
            return any(record['opportunities'][:int(arg)])
        assert pred=='service-completion'
        return record['tick'] is not None and 1<=record['tick']<=int(arg)

    masks={}
    def verdict(clauses):
        admitted=required=all_bits
        witnesses=[]
        for term in clauses:
            atom=term['predicate'],term['argument']
            if atom not in masks:
                masks[atom]=sum(1<<i for i,o in enumerate(domain) if holds(o,*atom))
            truth=masks[atom] ^ (all_bits if term['polarity']=='negate' else 0)
            if term['role']=='assume':
                admitted &= truth
            elif term['quantifier']=='every':
                required &= truth
            else:
                witnesses.append(truth)
        passed=admitted & required if all(mask & admitted for mask in witnesses) else 0
        return passed,admitted ^ passed

    for row in data['records']:
        candidate=row['candidate']
        if 'parse_refusal' in row:
            assert row['render_refusal'] and (not candidate or any(
                term['role']=='assume' and term['quantifier']=='some' for term in candidate))
            continue
        baseline=[row['original']]
        if row['axis']=='omission-nonempty':
            baseline+=candidate
        old_yes,old_no=verdict(baseline)
        new_yes,new_no=verdict(candidate)
        changed=(old_yes ^ new_yes) | (old_no ^ new_no)
        assert row['changed_observations']==changed.bit_count()
        assert row['first_observation']==((changed & -changed).bit_length()-1 if changed else None)
        assert row['refuted_observations_admitted']==(old_no & new_yes).bit_count()
    assert len(masks)==10

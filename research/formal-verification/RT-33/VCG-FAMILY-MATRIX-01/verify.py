"""Recompute classifications and timing ranges from ordered raw requests."""
from collections import Counter, defaultdict
import gzip
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import matrix
import decode
import controls

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'VCG-RECORD-CHECKER-PHASE-01'))
import audit


def decision(row):
    if row['timeout']:
        return 'timeout'
    out = row['stdout']
    code = row['exit']
    if row['stderr']:
        return 'error'
    if row['route'] == 'why3':
        data = json.loads(out)
        assert data['term']['goal_name'] == 'Claim'
        return {(0, 'Valid'): 'valid', (2, 'Unknown\n(sat)'): 'unknown-sat'}.get(
            (code, data['prover-result']['answer']), 'error')
    if code:
        return 'error'
    if row['route'] == 'boogie':
        if out.strip() == 'Boogie program verifier finished with 1 verified, 0 errors':
            return 'valid'
        if ('vc.bpl(2,3): Error: this assertion could not be proved' in out and
                out.strip().endswith('finished with 0 verified, 1 error')):
            return 'diagnostic'
        return 'error'
    return {'sat\n': 'invalid', 'unsat\n': 'valid'}.get(out, 'error')


def binding(actual, expected):
    return len(actual) == 1 and actual[0] == expected


def fault_tests(case, route, wire):
    key = dict(name=case['name'], model='Int', quantifier='forall',
               polarity='validity', wire=wire, route=route)
    assert binding([key], key)
    mutants = [[], [key, key], [key | dict(name='other')], [key | dict(quantifier='exists')],
               [key | dict(polarity='satisfiability')], [key | dict(wire=wire+'\n')],
               [key | dict(model='wide', wire=matrix.encode(matrix.generate(case | {'hi': '65535'}), route))]]
    assert all(not binding(m, key) for m in mutants)
    return len(mutants)


def projected():
    raw = audit.read('matrix.gz')
    assert raw['cases'] == matrix.digest(HERE / 'cases.tsv')
    rows = iter(raw['rows'])
    stats = defaultdict(lambda: defaultdict(list))
    counts = defaultdict(Counter)
    families = Counter()
    failed = {}
    faults = 0
    for case in matrix.cases():
        name = case['name']
        assert name not in failed
        families[case['family']] += 1
        # Interpret only the frozen finite arithmetic grammar, independent of CLI output.
        import re
        expr = case['predicate']
        assert re.fullmatch(r'(?:[x0-9() +<>=!-]|if|else|or)+', expr)
        bad = [x for x in range(int(case['lo']), int(case['hi'])+1)
               if not eval(expr, {'__builtins__': {}}, {'x': x})]
        assert case['first_failure'] == (str(bad[0]) if bad else '-')
        failed[name] = bad
        for route in ('z3', 'boogie', 'why3'):
            wire = matrix.encode(matrix.generate(case), route)
            faults += fault_tests(case, route, wire)
            previous = None
            for phase in ('cold', 'warm'):
                row = next(rows)
                assert (row['subject'], row['route'], row['phase']) == (name, route, phase)
                assert row['wire'] == wire and row['size'] == len(wire.encode())
                assert decode.failures(route, row["wire"], int(case["lo"]), int(case["hi"])) == bad
                executable, *args = row['command']
                assert executable in raw['tools']
                assert Path(executable).name == ('why3-debian' if route == 'why3' else route)
                assert args == {'z3': ['vc.smt2'], 'why3': ['prove', '-P', 'Z3,4.13.3,', '--json', 'vc.mlw'],
                                'boogie': ['/proc:Main', '/proverOpt:PROVER_PATH=/workspace/.llmlang-venv/bin/z3',
                                           'vc.bpl']}[route]
                assert row['total_ns'] >= sum(row[k] for k in ('generation_ns','encoding_ns','command_ns'))
                answer = decision(row)
                expected = {'z3': 'invalid', 'boogie': 'diagnostic', 'why3': 'unknown-sat'}[route] if bad else 'valid'
                group = route + '-' + phase
                counts[group][answer] += 1
                counts[group]['unexpected'] += answer != expected
                counts[group]['false_accept'] += bool(bad) and answer == 'valid'
                counts[group]['false_reject'] += not bad and answer in ('invalid', 'diagnostic')
                if previous is not None:
                    counts[group]['changed'] += previous != answer
                previous = answer
                for metric in ('generation_ns','encoding_ns','command_ns','total_ns','peak_kib','size'):
                    assert row[metric] > 0
                    stats[group][metric].append(row[metric])
    assert next(rows, None) is None
    return dict(families=families, witnesses=failed, counts=counts, mutations=faults,
                stats={k: {m:audit.series(v) for m,v in row.items()} for k,row in stats.items()})


def ordinary(tag):
    batch = audit.read(tag+'.gz')
    qualification = audit.read(tag+'.qualification.gz')
    assert batch['registration'] == '846f56e924f696d2fe9b202d988ce494d7e5fd3f'
    assert batch['baseline'] == '9e3bb2b35b58a4df4dd5627b1d60a0aa1af069af'
    assert batch['protocolSha256'] == matrix.digest(HERE / 'protocol.md')
    assert batch['captureSha256'] == matrix.digest(audit.HERE / 'capture.py')
    assert batch['fixtureSha256'] == matrix.digest(audit.HERE / 'fixture.json')
    assert batch['observerSha256'] == matrix.digest(audit.HERE / 'observe.py')
    assert batch['absence'] == qualification['absence'] == dict.fromkeys(('java','javac','dotnet','boogie','why3'))
    result = audit.summarize(batch, qualification, controls.CHECKER)
    for arm, bucket in result['arms'].items():
        for phase, metrics in bucket.items():
            values = []
            for pair in batch['pairs']:
                assert pair[arm][phase]['request'] == dict(expected_revision=1, workspace_id='workspace-1')
                events = [e for e in pair[arm][phase]['spans'] if e['category'] == 'encoder']
                assert [e['step'] for e in events] == ([] if tag.endswith('stock') else
                                                       ['construct inputs','substitute predicate','assertion'])
                assert all(e['status'] == 'passed' and e['elapsed_ns'] > 0 for e in events)
                if events:
                    values.append(sum(e['elapsed_ns'] for e in events))
            metrics['construction_encoding_ns'] = audit.series(values)
    return result


def controls_check(q):
    data = audit.read('controls.json')
    expected = dict(controls.variants(q))
    assert data['evidence'].keys() == expected.keys()
    for name, row in data['evidence'].items():
        assert row['request'] == expected[name]
        assert row['admitted'] == (name == 'exact')
        if name in ('exact','half','corrupt','mismatch','assumption'):
            req = row['request']
            with TemporaryDirectory() as tmp:
                check = audit.direct_check(controls.CHECKER, req['proof'], req['query'], Path(tmp))
            assert all(row['reply'][k] == v for k,v in check.items())
            assert (check['exit'] == 0 and check['stdout'] == 'valid\n') == row['admitted']
        else:
            assert row['reply'] is None
    assert set(data['base']) == {'source','provider','contract','profile','VCG','checker','policy'}
    assert set(data['incremental']) == {'exact','poison',*data['base']}
    for name, row in data['incremental'].items():
        changed = {k for k,v in data['base'].items() if row['scope'][k] != v}
        assert changed == ({name} if name in data['base'] else set())
        assert row['hit'] == (name == 'exact')
        assert (row['cached_proof'] == q['positive']['proof']) == (name != 'poison')
        if not changed:
            with TemporaryDirectory() as tmp:
                replay = audit.direct_check(controls.CHECKER, row['cached_proof'], q['positive']['query'], Path(tmp))
            assert replay['stdout'] == row['replay']['stdout'] and (replay['exit'] == 0) == row['hit']
        else:
            assert row['replay'] is None
        assert len(row['rebuilds']) == 2-int(row['hit'])
        for trial in row['rebuilds']:
            assert trial['proof'] == q['positive']['proof']
            assert trial['export']['stdout'] == 'unsat\n(\n'+trial['proof']+')\n'
            assert trial['check']['stdout'] == 'valid\n' and trial['admitted']
            assert trial['check']['exit'] == trial['export']['exit'] == 0
    return dict(evidence=len(expected), admitted=sum(v['admitted'] for v in data['evidence'].values()),
                hits=sum(v['hit'] for v in data['incremental'].values()),
                solves=sum(len(v['rebuilds']) for v in data['incremental'].values()))


if __name__ == '__main__':
    stock = ordinary('stock')
    probe = ordinary('probe')
    assert stock['qualification'] == probe['qualification']
    print(json.dumps(dict(stock=stock, probe=probe, matrix=projected(),
                          controls=controls_check(stock['qualification'])), indent=2, sort_keys=True))

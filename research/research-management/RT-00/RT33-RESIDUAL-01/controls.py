"""Independent calculations on pinned observations only. Never execute producer code."""
from collections import Counter
import ast
import csv
from hashlib import sha256
from itertools import product
import json

if not __debug__:
    raise RuntimeError("assertions required")


def satisfies(bits, clauses):
    signed = {i if b else -i for i, b in enumerate(bits, 1)}
    return all(not signed.isdisjoint(c) for c in clauses)


def truth(n, clauses):
    return [bits for bits in product((False, True), repeat=n) if satisfies(bits, clauses)]


def family(n, sign=1):
    domains = [(0, sign, -sign), (0, 2*sign, -2*sign)] if n == 2 else [
        (-i, i) for i in range(1, 4)]
    choices = [list(filter(bool, c)) for c in product(*domains)]
    for mask in range(1 << len(choices)):
        yield [c for k, c in enumerate(choices) if mask >> k & 1]


def check_model(model, possible):
    if possible:
        assert all(type(b) is bool for b in model) and tuple(model) in possible
    else:
        assert model is None


def identity(db):
    return tuple(sorted(map(tuple, db)))


def optimization(read):
    ref = read('DPLL-TWO-BOOLEAN-01/evidence.json')['canonical']
    assert len(ref) == 512
    cases = [(n, c) for n in (2, 3) for c in family(n)]
    cases.extend([(0, []), (0, [[]]), (1, [[1, 1], [-1]]),
                  (3, [[1, a, b] for a, b in product((2, -2), (3, -3))]),
                  (4, [[1, 2, -2], [1, 3, 4], [1, 3, -4]])])
    rows = read('SAT-OPT-01/receipt/raw.jsonl.gz')
    assert len(rows) == 10050
    labels, shared, visits = [], {}, Counter()
    learned = evicted = 0
    for i, (n, db) in enumerate(cases):
        row = rows[i]
        assert row[:4] == ['solve', i, n, db]
        possible = truth(n, db)
        labels.append(bool(possible))
        for model in row[4:7]:
            check_model(model, possible)
        if i < 768:
            shared[n, identity(db)] = possible
        if i < 512:
            index, mask, verdict, witness, count = ref[i]
            assert index == i and verdict == ('sat' if possible else 'unsat')
            assert mask == sum(1 << (2*a+b) for a, b in possible)
            check_model(witness, possible)
            visits[count] += 1
        active = set()
        for _, lemma, _, installed in row[7]:
            learned += 1
            assert tuple(lemma) not in active and lemma in installed
            assert all(satisfies(m, [lemma]) for m in possible)
            assert truth(n, installed) == possible
            next_active = (active & set(map(tuple, installed)))
            evicted += len(active - next_active)
            active = next_active | {tuple(lemma)}
    assert len(shared) == 768 and sum(labels[:512]) == 95 and sum(labels) == 353
    assert (learned, evicted) == (91, 17)
    assert rows[-1] == ['limit', [[1, 2], [1, -2]], 0, 'UNKNOWN', [True, False]]
    calls = {}
    for tag, i, run, route, sat, ns in rows[773:-1]:
        assert tag == 'time' and labels[i] is sat and ns > 0
        calls[i, run, route] = ns
    assert set(calls) == set(product(range(773), range(4), range(3)))
    costs = [sum(ns for (_, run, r), ns in calls.items() if run and r == route)
             for route in range(3)]
    assert [round(c/1e6, 3) for c in costs] == [27.387, 39.560, 88.672], costs
    return shared, dict(visits), costs


def boundary(read, shared):
    cases = [(f'{label}-{i:03}', n, db) for n, label in [(2, 'two'), (3, 'three')]
             for i, db in enumerate(family(n, -1))]
    cases += [('empty', 4, []), ('empty_clause', 4, [[]]),
              ('duplicate_literal_and_unit', 4, [[1, 1], [1]]),
              ('tautology_and_opposing_units', 4, [[1, -1], [2], [-2]]),
              ('one_room', 4, [[1, 2, 3, 4], [-1, -2], [-1, -3], [-1, -4],
                               [-2, -3], [-2, -4], [-3, -4]]),
              ('two_independent_choices', 4, [[1, 2], [-1, -2], [3, 4], [-3, -4]]),
              ('missing_prerequisite', 4, [[1], [-1, 2], [-2]]),
              ('unavailable_shared_room', 4, [[1, 2], [-1, 3], [-2, 3], [-3]])]
    assert set(shared) == {(n, identity(db)) for _, n, db in cases if n < 4}
    for seed in (37, 91):
        obs = read(f'SAT-BOOLEAN-BOUNDARY-01/evidence-{seed}.json.gz')
        observations = obs['native_and_ordinary']['observations']
        assert len(observations) == len(cases) == 776
        sat = ordinals = 0
        for row, (key, n, db) in zip(observations, cases):
            assert row['id'] == key
            possible = shared[n, identity(db)] if n < 4 else truth(n, db)
            external, native = row['ordinary_external'], row['native_certificate']
            assert external['status'] == ('SAT' if possible else 'UNSAT')
            assert native['parse'] == 'accepted'
            cert = native['certificate']
            if possible:
                sat += 1
                check_model(external['model'], possible)
                assert cert is None
            else:
                assert native['verified'] and not native['bad_index'] and not native['truncated']
                assert not native['old_key_on_same_semantics_new_wire']
                assert len(cert) == 2**n
                for k, j in enumerate(cert):
                    bits = [bool(k >> i & 1) for i in range(n)]
                    assert 0 <= j < len(db) and not satisfies(bits, [db[j]])
                    ordinals += 1
        assert (sat, ordinals) == (354, 1740)


def trail(read):
    attempts = read('SAT-TRAIL-01/attempts.jsonl.gz')
    keys = set()
    stops = sat = 0
    for _, i, j, n, db, saved, _, cold, warm, limited, threshold, after in attempts:
        keys.add((i, j))
        possible = truth(n, db)
        assert truth(n, db + saved) == possible == truth(n, db + after)
        sat += bool(possible)
        assert cold[0] == warm[0] == ('SAT' if possible else 'UNSAT')
        assert threshold == warm and len(limited) == len(warm[1])
        for k, (stop, retry) in enumerate(limited):
            assert stop == ['UNKNOWN', warm[1][:k]] and retry == warm
            stops += 1
    assert len(keys) == len(attempts) == 2656 and (sat, stops) == (2234, 9238)


def intervals(read):
    matrix = read('VCG-FAMILY-MATRIX-01/matrix.gz')
    data = read('VCG-FAMILY-MATRIX-01/cases.tsv')
    assert sha256(data).hexdigest() == matrix['cases']
    outcomes = {}
    for _, key, lo, hi, expression, fail in list(csv.reader(
            data.decode().splitlines(), delimiter='\t'))[1:]:
        node = ast.parse(expression, mode='eval')
        for op in ast.walk(node):
            assert type(op) in (ast.Expression, ast.Name, ast.Load, ast.Constant, ast.Compare,
                                ast.Gt, ast.Lt, ast.GtE, ast.LtE, ast.Eq, ast.NotEq,
                                ast.BoolOp, ast.Or, ast.IfExp, ast.BinOp, ast.Add, ast.Sub)
            if isinstance(op, ast.Name):
                assert op.id == 'x'
        test = compile(node, 'interval', 'eval')
        bad = [x for x in range(int(lo), int(hi)+1)
               if not eval(test, {'__builtins__': {}}, {'x': x})]
        assert (str(bad[0]) if bad else '-') == fail
        outcomes[key] = not bad
    assert len(outcomes) == 36 and sum(outcomes.values()) == 16
    pending = set(product(outcomes, ['cold', 'warm'], ['z3', 'boogie', 'why3']))
    for row in matrix['rows']:
        name, route = row['subject'], row['route']
        key = name, row['phase'], route
        assert key in pending
        pending.remove(key)
        ok = outcomes[name]
        assert not row['timeout'] and not row['stderr']
        assert row['exit'] == (2 if route == 'why3' and not ok else 0)
        output = row['stdout'].strip()
        if route == 'z3':
            assert output == ('unsat' if ok else 'sat')
        elif route == 'boogie':
            assert output.endswith('1 verified, 0 errors' if ok else '0 verified, 1 error')
            assert ('could not be proved' in output) != ok
        else:
            answer = json.loads(output)['prover-result']['answer']
            assert answer == ('Valid' if ok else 'Unknown\n(sat)')
    assert not pending


def arrays(read):
    cohorts = read('SMT-EXACT-COHORT-01/evidence.json')['cases']
    counts = {}
    total = Counter()
    for name, group in cohorts.items():
        rows = group['independent_oracle_rows'] if name == 'QF_BV' else group.values()
        if name == 'QF_BV':
            assert {tuple(r['pair']) for r in rows} == set(product(range(16), repeat=2))
        counts[name] = len(rows)
        total.update(r['expect'] for r in rows)
    assert counts == dict(DIMACS=5, QF_AX=8, QF_LIA=23, QF_LRA=5, QF_BV=256)
    assert total == dict(sat=275, unsat=22)
    evidence = read('SMT-ARRAY-FRAME-01/evidence.json')
    assert evidence['solver_results'].keys() == cohorts['QF_AX'].keys()
    for name, r in evidence['solver_results'].items():
        cohort = cohorts['QF_AX'][name]
        assert sha256(r['wire'].encode()).hexdigest() == r['sha256'] == cohort['wire_sha256']
        for engine in ('z3', 'cvc5'):
            assert r['engines'][engine] == dict(exit=0, stderr='', stdout=cohort['expect']+'\n')
    assert set(evidence['sort_controls']) == {'index_sort', 'value_sort'}
    for r in evidence['sort_controls'].values():
        assert sha256(r['wire'].encode()).hexdigest() == r['sha256']
        for engine in ('z3', 'cvc5'):
            reply = r['engines'][engine]
            assert reply['exit'] == 1 and reply['stdout'].startswith('(error')
            assert reply['stdout'].endswith('\nsat\n') == (engine == 'z3')


def run(read):
    for seed in (37, 91):
        route = read(f'BACKEND-ROUTES-01/audit-{seed}.json')['paired']
        assert Counter(r['status'] for r in route.values()) == dict(
            VERIFIED=25, REJECTED=9, PARTIALLY_VERIFIED=4, UNKNOWN=2,
            UNSUPPORTED=2, ERROR=1, UnsupportedProfile=1)
    subset = sum((x | y) == y for x in range(256) for y in range(256))
    profiles = read('LLMLANG-LRAT-MASK-01/evidence.json')['profiles']
    assert profiles['O0']['accepted'] == profiles['O3']['accepted'] == subset == 6561
    shared, visits, costs = optimization(read)
    assert visits == {1: 257, 2: 99, 3: 152, 4: 1, 5: 3}
    boundary(read, shared)
    trail(read)
    intervals(read)
    arrays(read)
    return costs


def scalar(read, digest):
    direct, independent, alethe, cpc, pdg, cohort = [p+'-01/evidence.json' for p in (
        'NATIVE-VCG-DIRECT-SMT', 'NATIVE-VCG-INDEPENDENT', 'ALETHE-CERTIFICATE-SCOPE',
        'CPC-SCALAR-CLOSURE', 'VCG-CHECKER-PDG', 'SMT-EXACT-COHORT')]
    cases = read(direct)['cases']
    check, a, c, graph = map(read, (independent, alethe, cpc, pdg))
    assert digest(direct) == a['direct_query_receipt_sha256'] == c['query_source_sha256']
    assert check['direct_query_receipt_sha256'] == digest(direct)
    assert digest(independent) == a['independent_lean_receipt_sha256'] == c['independent_receipt_sha256']
    assert digest(cpc) == graph['inputs']['research/formal-verification/RT-33/'+cpc]
    labels = read(cohort)['cases']['QF_LIA']
    assert cases.keys() == labels.keys() and len(cases) == check['bound_queries'] == 23
    unsat = set()
    for name, r in cases.items():
        assert sha256(r['wire_smt2'].encode()).hexdigest() == r['wire_sha256'] == labels[name]['wire_sha256']
        parts = r['integer_sign_partition']
        lo, hi = labels[name]['scope']
        for part in parts:
            left, right = part['inclusive']
            assert left == lo <= right
            lo = right + 1
        assert lo == hi + 1
        sat = any(part['formula'] for part in parts)
        if not sat:
            unsat.add(name)
        for tool in ('z3', 'cvc5'):
            result = r['searches'][tool]
            assert result['search'] == labels[name]['expect'] == ('sat' if sat else 'unsat')
            if sat:
                assert any(p['formula'] and p['inclusive'][0] <= result['n'] <= p['inclusive'][1]
                           for p in parts)
    assert unsat == a['cases'].keys() == graph['cases'].keys() and len(unsat) == 12
    modes = ['dsl-rewrite', 'macro', 'macro-no-printer-trust', 'theory-rewrite']
    for mode in modes:
        counts = Counter(r['exports'][mode]['checker_status'] for r in a['cases'].values())
        assert counts == (dict(invalid=12) if mode == modes[0] else dict(invalid=2, holey=10))
    exports = c['results'].values()
    assert len(exports) == 24 and all(r['status'] == 'checked-runtime' for r in exports)
    for name in unsat:
        assert a['cases'][name]['wire_sha256'] == cases[name]['wire_sha256']
        pair = [r for r in exports if r['query'] == name]
        assert {r['mode'] for r in pair} == {'dsl', 'no-trust'}
        assert len({r['proof_sha256'] for r in pair}) == 1
        states = graph['cases'][name]['closures']
        assert len(states) == 8
        for key, state in states.items():
            if key != 'inventory':
                assert bool(state['digest']) == (not state['blockers']) == (key == 'kernel')


def symbolic(read, digest):
    path = 'NATIVE-VCG-SYMBOLIC-SMT-01/evidence.json'
    audit = read('VCG-SMT-WIRE-AUDIT-01/evidence.json')
    assert audit['inputs'][path] == digest(path)
    cases = read(path)['cases']
    assert cases.keys() == audit['observations'].keys() and len(cases) == 40
    assert len({r['wire_sha256'] for r in cases.values()}) == 31
    for tool in ('z3', 'cvc5'):
        tally = Counter()
        for name, case in cases.items():
            out = audit['observations'][name]
            assert sha256(case['wire'].encode()).hexdigest() == case['wire_sha256'] == out['wire_sha256']
            answer = case['answers'][tool]
            label = answer['stdout'].splitlines()[0]
            tally[label] += 1
            if label == 'sat':
                assert out['sat_projections'][tool] == {k: answer['witness'][k] for k in ('cell', 'n')}
        assert tally == dict(sat=17, unsat=23)

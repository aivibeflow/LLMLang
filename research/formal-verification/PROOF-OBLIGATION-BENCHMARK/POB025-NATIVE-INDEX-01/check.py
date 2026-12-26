"""Reconstruct slot and value expectations from the pinned original contracts."""
from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
FIXTURE = HERE.parent / 'POB-025-TYPED-INDEX-WITNESSES-01'
EXPECTED = [
    ('requires', 'slice::len(bytes) <= 3usize'),
    ('requires', '0 <= i and i < (slice::len(bytes) as I64)'),
    ('ensures', 'result == 256 * i + (bytes[i] as I64)'),
]
NAMES = ['direct_reference', 'direct_alternative', 'direct_shifted']


def require(value, message):
    if not value:
        raise ValueError(message)


def oracle(cap, offset):
    rows = []
    for n in range(cap + 1):
        for request in range(n):
            k = request + offset
            valid = k in range(n)
            # Exercise every value of the requested byte and, for a distinct
            # selected slot, every value of the other byte as well.
            pairs = ((x, x) for x in range(256)) if k == request or not valid else product(range(256), repeat=2)
            failures = sum((256*k+y if valid else -2) != 256*request+x for x, y in pairs)
            rows.append(dict(length=n, requested=request, computed=k, bounds=valid,
                             loaded_slot=k if valid else None, result_base=k*256 if valid else -2,
                             requested_base=request*256, selection=valid and request == k and failures == 0))
    return rows


def verify(data, binary):
    require([r['label'] for r in data] == NAMES, 'roster')
    fixtures = json.loads((FIXTURE/'bodies.json').read_bytes())
    subjects = set()
    for r in data:
        name = r['label']
        work, tables = r['applied'], r['tables']
        ids = work['identities']
        impl, contract = ids[name], ids['lookup']
        subjects.add(impl)
        require(r['binary'] == binary and r['request'] == dict(
            workspace_id=work['workspace_id'], expected_revision=work['revision']), 'binding')
        function = tables['functions'][impl]
        require(function['canonicalBody'] == fixtures[name]['canonicalBody']
                and function['providedContractHash'] == contract
                and tables['interfaces'][ids[name+'_api']]['publicContractHash'] == contract, 'source')
        rules = [v for v in tables['contract_rules'].values() if v['contractHash'] == contract]
        by_rule = {(v['kind'], v['predicate']['expression']): v['ruleHash'] for v in rules}
        require(len(rules) == 3 and set(by_rule) == set(EXPECTED), 'contract')
        preview = r['preview']['report']
        report = preview['report']
        require(preview['ok'] is False and report['status'] == 'UNSUPPORTED', 'promotion')
        commit = r['commit']
        payload = commit.get('structuredContent') or json.loads(commit['content'][0]['text'])
        require(commit.get('isError') and payload['code'] == 'VerificationFailed', 'admission')
        for verification in (r['preview'], payload['verification']):
            require(verification['workspace_id'] == work['workspace_id']
                    and verification['revision'] == work['revision'] == 1
                    and verification['report'] == preview, 'commit binding')
        require(len(report['unsupported']) == 2 and report['checks'] == [], 'unexpected evidence')
        refinement, = [x for x in report['unsupported'] if x['kind'] == 'public_refinement']
        require(refinement['interface_hash'] == ids[name+'_api'] and
                refinement['contract_hash'] == contract and refinement['implementation_hash'] == impl,
                'refinement')
        checks = [x for x in report['unsupported'] if 'bounded_index' in x]
        require(len(checks) == 1, 'missing or duplicate diagnostic')
        role, = checks
        require(role['kind'] == 'body_conformance' and role['implementation_hash'] == impl
                and role['contract_hash'] == contract, 'role')
        shifted = name == NAMES[2]
        expr = fixtures[name]['canonicalBody'].split('let index = ')[1].split(';')[0]
        expected = dict(model='bounded-signed-byte-index/v1', admitting=False,
                        implementation_hash=impl, contract_hash=contract, cap=3,
                        expression=expr, rules=[by_rule[k] for k in EXPECTED],
                        bounds=dict(id='computed_in_range', stage='before_redirect', holds=not shifted),
                        selection=dict(id='requested_byte_and_packed_result',
                                       requires=['computed_in_range'], holds=not shifted),
                        cases=oracle(3, int(shifted)))
        require(json.dumps(role['bounded_index'], sort_keys=True) == json.dumps(expected, sort_keys=True),
                'obligation mismatch')
    require(len(subjects) == 3, 'reused subject')


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit('use FILE SERVER')
    binary = sha256(Path(sys.argv[2]).read_bytes()).hexdigest()
    data = [json.loads(line) for line in Path(sys.argv[1]).read_bytes().splitlines()]
    verify(data, binary)
    for mutation in ('omission', 'duplicate', 'binary', 'revision', 'subject', 'verdict', 'dependency', 'slot'):
        wrong = deepcopy(data)
        row = wrong[0]
        job, = [x['bounded_index'] for x in row['preview']['report']['report']['unsupported']
                if 'bounded_index' in x]
        if mutation == 'omission':
            wrong.pop()
        elif mutation == 'duplicate':
            wrong.append(row)
        elif mutation == 'binary':
            row['binary'] = 'stale'
        elif mutation == 'revision':
            row['request']['expected_revision'] += 1
        elif mutation == 'subject':
            job['implementation_hash'] = 'wrong'
        elif mutation == 'verdict':
            job['bounds']['holds'] = False
        elif mutation == 'dependency':
            job['selection']['requires'] = []
        else:
            job['cases'][0]['loaded_slot'] = 1
        if mutation in ('verdict', 'dependency', 'slot'):
            # Mutate the commit copy too, so equality of copies cannot catch the fault.
            reply = row['commit']
            body = reply.get('structuredContent') or json.loads(reply['content'][0]['text'])
            body['verification']['report'] = deepcopy(row['preview']['report'])
            reply['structuredContent'] = body
        try:
            verify(wrong, binary)
        except ValueError:
            print('rejected', mutation)
        else:
            raise ValueError(mutation)

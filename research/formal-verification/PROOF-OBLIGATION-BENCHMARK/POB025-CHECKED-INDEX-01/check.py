"""Reconstruct the bound statement and verify both MCP role receipts independently."""
from copy import deepcopy
from hashlib import sha256
from itertools import product
from pathlib import Path
import json
import re
import sys

HERE = Path(__file__).resolve().parent
BODIES = json.loads((HERE.parent/'POB-025-TYPED-INDEX-WITNESSES-01/bodies.json').read_bytes())
LABELS = ['direct_reference', 'direct_alternative', 'direct_shifted']


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def verify(row, binary, name, body, cap, shift):
    work, tables, preview = row['applied'], row['tables'], row['preview']
    ids = work['identities']
    impl, api, contract = ids[name], ids[name+'_api'], ids['lookup']
    require(row['label'] == name and row['binary'] == binary, 'binary or label')
    require(row['request'] == dict(workspace_id=work['workspace_id'], expected_revision=1)
            and work['revision'] == preview['revision'] == 1
            and preview['workspace_id'] == work['workspace_id'], 'revision')
    f = tables['functions'][impl]
    require(f['canonicalBody'] == body and f['providedContractHash'] == contract
            and f['functionSignatureHash'] == 'e87a44a337b3e4b2cbabf2f00b3844cbfb34823320ce0e60c132b580c18f2b65'
            and tables['interfaces'][api]['publicContractHash'] == contract, 'typed subject')
    binding, = tables['bindings'].values()
    require(binding['implHash'] == impl and binding['interfaceHash'] == api, 'binding')
    rules = {(r['kind'], r['predicate']['expression']): r['ruleHash']
             for r in tables['contract_rules'].values() if r['contractHash'] == contract}
    require(len(rules) == 3, 'rules')
    pins = [rules['requires', f'slice::len(bytes) <= {cap}usize'],
            rules['requires', '0 <= i and i < (slice::len(bytes) as I64)'],
            rules['ensures', 'result == 256 * i + (bytes[i] as I64)']]
    manifest = work['manifest']
    require(manifest['dependencies'] == {} and manifest['language_version'] == '2.5.8.1.1',
            'dependencies')
    subject = dict(model='signed-byte-index/1', implementation=impl, interface=api,
                   contract=contract, rules=pins, cap=cap, manifest=manifest, body=body,
                   signature=f['functionSignatureHash'],
                   binding={re.sub('[A-Z]', lambda m: '_'+m[0].lower(), k): v for k, v in binding.items()})
    key = sha256(json.dumps(subject, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
    reply = preview['report']
    report = reply['report']
    commit = row['commit']
    result = commit.get('structuredContent') or json.loads(commit['content'][0]['text'])
    require(len(set(preview['run_ids'])) == 2, 'roles')
    rows = []
    for n in range(cap+1):
        for i in range(n):
            slot = i+shift
            valid = slot in range(n)
            pairs = product(range(256), repeat=2) if shift and valid else ((v, v) for v in range(256))
            failures = sum((slot*256+y if valid else -2) != 256*i+x for x,y in pairs)
            require(failures == (65536 if valid else 256) * shift, 'packing')
            rows.append([n,i,slot,slot if valid else None,256*slot if valid else -2])
    if shift:
        require(reply['ok'] is False and report['status'] == 'UNSUPPORTED'
                and commit['isError'] and result['code'] == 'VerificationFailed'
                and result['verification']['report'] == reply
                and not report.get('sequence_checks'), 'shift admitted')
        diagnostic, = [x['bounded_index'] for x in report['unsupported'] if 'bounded_index' in x]
        require(diagnostic['implementation_hash'] == impl and diagnostic['contract_hash'] == contract
                and diagnostic['rules'] == pins and diagnostic['admitting'] is False, 'refused subject')
        require([[c[k] for k in ('length','requested','computed','loaded_slot','result_base')]
                 for c in diagnostic['cases']] == rows, 'shift cases')
        return
    require(reply['ok'] is True and report['status'] == 'VERIFIED'
            and not report.get('unsupported') and not commit.get('isError')
            and result['revision'] == 1 and result['version'] == '1'
            and re.fullmatch('[a-f0-9]{64}', result['snapshot_id']), 'publication')
    proof = dict(subject=key, rows=rows, depends_on='computed_in_range')
    expected = dict(kind='body_conformance', implementation_hash=impl, contract_hash=contract,
                    index_proof=proof, rule_hash=pins[2], solver_check=False,
                    solver={'checker':'native-signed-byte-index/1'}, status='VERIFIED')
    public = dict(expected, kind='public_refinement', interface_hash=api)
    checks = sorted(report['sequence_checks'], key=lambda x:x['kind'])
    require(json.dumps(checks,sort_keys=True) == json.dumps([expected,public],sort_keys=True),
            'certificate or roles')


def controls(row, *args):
    for fault in ['binary','revision','role','binding','subject','dependency','slot','verdict','commit']:
        bad = deepcopy(row)
        checks = bad['preview']['report']['report']['sequence_checks']
        if fault == 'binary':
            bad['binary'] = 'other'
        elif fault == 'revision':
            bad['request']['expected_revision'] += 1
        elif fault == 'role':
            checks[1] = checks[0]
        elif fault == 'binding':
            next(iter(bad['tables']['bindings'].values()))['versionHash'] = 'stale'
        elif fault == 'subject':
            checks[0]['index_proof']['subject'] = 'stale'
        elif fault == 'dependency':
            checks[1]['index_proof']['depends_on'] = None
        elif fault == 'slot':
            checks[0]['index_proof']['rows'][0][3] = 1
        elif fault == 'verdict':
            checks[0]['status'] = 'UNKNOWN'
        else:
            bad['commit']['isError'] = True
        try:
            verify(bad,*args)
        except ValueError:
            print('rejected', fault)
        else:
            raise ValueError(fault)


if __name__ == '__main__':
    filename, executable = map(Path, sys.argv[1:])
    binary = sha256(executable.read_bytes()).hexdigest()
    data = [json.loads(line) for line in filename.read_bytes().splitlines()]
    require([r['label'] for r in data] == LABELS, 'roster')
    for index, (row, name) in enumerate(zip(data, LABELS)):
        args = (binary, name, BODIES[name]['canonicalBody'], 3, int(index == 2))
        verify(row,*args)
        print('checked',name)
        if index == 0:
            controls(row,*args)

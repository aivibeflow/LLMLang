"""Drive the real authoring, verification and publication calls on isolated catalogs."""
from pathlib import Path
from hashlib import sha256
import runpy
import json
import sys

HERE = Path(__file__).resolve().parent
attempt = runpy.run_path(str(HERE.parent / 'POB025-NATIVE-INDEX-01/probe.py'))['attempt']
fixture = runpy.run_path(str(HERE.parent/'POB-025-TYPED-INDEX-WITNESSES-01/check.py'))


def dev(binary):
    auditor = runpy.run_path(str(HERE/'check.py'))
    digest = sha256(binary.read_bytes()).hexdigest()
    rules = json.loads(json.dumps(fixture['RULES']).replace('3usize', '2usize'))
    template = fixture['BODIES']['direct_reference'].replace('3usize', '2usize')
    for label, expr, valid in [
        ('cancel', '(i + 2) - 2', True),
        ('distance', '(length as I64) - ((length as I64) - (i + 0))', True),
        ('nextslot', 'i + 1', False),
        ('prior', 'i - 1', False),
        ('wrongslot', 'i - i', False),
        ('overflow', 'i + 9223372036854775807', False),
        ('redirect', 'i', False),
        ('packing', 'i', False),
        ('contract', 'i', False),
    ]:
        body = template.replace('index = i;', 'index = '+expr+';')
        if label == 'redirect':
            body = body.replace('-2;', '-3;')
        if label == 'packing':
            body = body.replace('256 * index', '255 * index')
        row = attempt(binary, label, body, rules[:2] if label == 'contract' else rules)
        reply = row['preview']['report']
        print(label, reply['report']['status'], row['commit'].get('isError'), flush=True)
        assert reply['ok'] is valid and bool(row['commit'].get('isError')) != valid, row
        if valid or label == 'nextslot':
            args = (digest, label, body, 2, int(not valid))
            auditor['verify'](row, *args)
            if label == 'cancel':
                auditor['controls'](row, *args)
        if valid:
            checks = reply['report']['sequence_checks']
            assert len(checks) == 2
            assert {c['kind'] for c in checks} == {'body_conformance', 'public_refinement'}
            assert all(c['status'] == 'VERIFIED' and len(c['index_proof']['rows']) == 3 for c in checks)


if __name__ == '__main__':
    mode, path = sys.argv[1:]
    binary = Path(path).resolve()
    if mode == 'dev':
        dev(binary)
    elif mode == 'registered':
        for label in fixture['DIRECT']:
            print(json.dumps(attempt(binary, label, fixture['BODIES'][label], fixture['RULES']),
                             sort_keys=True), flush=True)
    else:
        raise SystemExit('use dev or registered and a server path')

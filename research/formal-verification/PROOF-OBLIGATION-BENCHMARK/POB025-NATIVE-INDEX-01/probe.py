"""Capture the ordinary MCP path, including complete SPG readback and publication refusal."""
from hashlib import sha256
import json
from pathlib import Path
import runpy
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / 'POB-025-TYPED-INDEX-WITNESSES-01'
sys.path.insert(0, str(Path('draft/build/server/tests').resolve()))
import mcp_e2e as mcp


def attempt(binary, label, body, rules):
    helper = runpy.run_path(str(BASE/'check.py'))
    helper['BODIES'][label] = body
    helper['RULES'][:] = rules
    with TemporaryDirectory() as tmp:
        catalog = Path(tmp)/'catalog'
        try:
            with mcp.server(binary, catalog) as client:
                applied = helper['author_direct'](client, 'lookup_' + label, (label,), True)
                if 'authoring_error' in applied:
                    raise ValueError(applied)
                request = mcp.scope(applied)
                tables = client.call('inspect_spg', {'workspace_id': applied['workspace_id']})['tables']
                preview = client.call('verify_workspace', request)
                commit = client.client.call_tool('commit_workspace', request)
                return dict(label=label, binary=sha256(binary.read_bytes()).hexdigest(),
                            applied=applied, request=request, tables=tables, preview=preview, commit=commit)
        finally:
            mcp.shutdown_suite_daemons()


def evidence(row):
    report = row['preview']['report']
    assert not report['ok'] and row['commit']['isError']
    return [x['bounded_index'] for x in report['report']['unsupported'] if 'bounded_index' in x]


def development(binary):
    source = runpy.run_path(str(BASE/'check.py'))
    rules = json.loads(json.dumps(source['RULES']).replace('3usize', '2usize'))
    template = source['BODIES']['direct_reference'].replace('3usize', '2usize')
    for label, expr, expected in [
        ('cancel', '(i + 2) - 2', (3, 3)),
        ('prior', 'i - 1', (1, 0)),
        ('zero', 'i - i', (3, 2)),
        ('outside', 'i * 1', None),
    ]:
        row = attempt(binary, label, template.replace('index = i;', 'index = '+expr+';'), rules)
        items = evidence(row)
        if expected is None:
            assert not items
        else:
            assert len(items) == 1, row['preview']['report']
            job, = items
            assert not job['admitting'] and job['cap'] == 2
            assert tuple(sum(c[k] for c in job['cases']) for k in ('bounds', 'selection')) == expected
        payload = row['commit'].get('structuredContent') or json.loads(row['commit']['content'][0]['text'])
        assert payload['code'] == 'VerificationFailed'
        assert payload['verification']['report'] == row['preview']['report']
        assert row['preview']['report']['report']['status'] == 'UNSUPPORTED'
        print('dev passed', label, flush=True)
    for name, body, changed in [
        ('redirect', template.replace('return -2;', 'return -3;'), rules),
        ('result', template.replace('256 * index', '255 * index'), rules),
        ('weaker', template, rules[:2]),
        ('overflow', template.replace('index = i;', 'index = i + 9223372036854775807;'), rules),
    ]:
        assert not evidence(attempt(binary, name, body, changed))
        print('dev refused', name, flush=True)


if __name__ == '__main__':
    mode, path = sys.argv[1:]
    executable = Path(path).resolve()
    if mode == 'dev':
        development(executable)
    elif mode == 'registered':
        fixture = runpy.run_path(str(BASE/'check.py'))
        for key in fixture['DIRECT']:
            print(json.dumps(attempt(executable, key, fixture['BODIES'][key], fixture['RULES']),
                             sort_keys=True), flush=True)
    else:
        raise SystemExit('use dev or registered followed by server path')

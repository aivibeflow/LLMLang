"""Turn the complete recorded table observations into Lean kernel obligations."""
import base64
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from run import HERE, previous, ROOT, roster


def compact(items):
    if len(items) > 8 and all(x == items[0] for x in items):
        return f'(List.replicate {len(items)} {json.dumps(items[0])})'
    return json.dumps(items)


def service(data):
    expected, _ = previous.archive(ROOT)
    assert data['subjects'] == expected and data['unchanged'] is True
    assert data['request']['evidence_policy'] == 'strict'
    assert set(data['errors']) == {'verify_workspace', 'commit_workspace'}
    for error in data['errors'].values():
        assert error['code'] == 'InvalidArguments' and 'unknown field `evidence_policy`' in error['message']
    cold = data['cold']
    assert set(cold['checks']) == {row['run_id'] for row in expected.values()}
    for row in expected.values():
        check = cold['checks'][row['run_id']]
        assert check['implementation_hash'] == row['implementation']
        assert check['status'] == 'VERIFIED' and not check['solver_check']
        assert check['verification_run_reuse'] == dict(source='package', run_id=row['run_id'],
            obligation_hash=row['obligation_hash'], certificate_rechecked=True, solver_check_avoided=True)
        cert = check['checked_certificate']
        assert cert['format'] == previous.FORMAT
        assert list(base64.b64decode(cert['payload'], validate=True)) == row['payload']
        key = bytes(row['payload'][:64]).decode()
        assert key == check['certificate_evidence']['query_digest']
        assert key not in cold['other_actual_queries']


def obligations(runs):
    assert len(runs) == 19
    for i, (record, fixture) in enumerate(zip(runs, roster(), strict=True)):
        name, wire, manifest, suffix = fixture
        binding = [previous.FORMAT, manifest['language_version'],
                   manifest['language_component_registry_digest'], wire]
        key = hashlib.sha256(json.dumps(binding, separators=(',', ':')).encode()).hexdigest()
        assert (record['name'], record['wire'], record['key'], record['suffix']) == (name, wire, key, suffix)
        text = wire.rstrip(' ')
        expr = f'{json.dumps(text)}.toList'
        if text != wire:
            expr += f" ++ List.replicate {len(wire)-len(text)} ' '"
        yield f'def w{i} := {expr}'
        result = record['result']
        if result is None:
            assert i >= 6
            yield f'theorem parsed{i} : decode w{i} = none := by decide +kernel'
        else:
            rows, accepted, count, positives = result
            assert type(accepted) is bool
            if i < 6:
                assert record['solver'] == ('sat\n' if any(map(all, rows)) else 'unsat\n')
                assert accepted == (i < 2)
            if i < 2:
                n = (2, 4)[i]
                assert count == 256**n and positives == [suffix] == [[0]*n]
                table = f'(List.replicate {n} [false])'
                assert rows == [[False]]*n
            else:
                assert (count, positives) == (0, [])
                table = compact(rows)
            yield f'theorem parsed{i} : decode w{i} = some {table} := by decide +kernel'
            yield f'def k{i} : List Nat := {list(key.encode())}'
            yield (f'theorem verdict{i} : check w{i} k{i} (k{i} ++ {compact(suffix)}) = '
                   f'{json.dumps(accepted)} := by unfold check; rw [parsed{i}]; decide +kernel')
            if any(map(all, rows)):
                v = next(j for j, row in enumerate(rows) if all(row))
                yield (f'theorem model{i} (k p : List Nat) : check w{i} k p = false := '
                       f'countermodel (row := {json.dumps(rows[v])}) parsed{i} {v} rfl rfl k p')
                yield f'#print axioms model{i}'
            yield f'#print axioms verdict{i}'
            if i < 2:
                yield (f'theorem shipped{i} (p : List Nat) : check w{i} k{i} p = true ↔ '
                       f'p = k{i} ++ {suffix} := unique parsed{i} k{i} p')
                yield f'#print axioms shipped{i}'
        yield f'#print axioms parsed{i}'


def main():
    assert __debug__
    directory = Path(sys.argv[1])
    runs = json.loads((directory / 'raw.json').read_bytes())['runs']
    service(json.loads((directory / 'service.json').read_bytes()))
    with tempfile.TemporaryDirectory() as tmp:
        file = Path(tmp) / 'Replay.lean'
        file.write_text((HERE / 'Wire.lean').read_text() + '\n'.join(obligations(runs)) + '\n')
        subprocess.run(['lean', '-s', '65536', str(file)], timeout=900, check=True)


if __name__ == '__main__':
    main()

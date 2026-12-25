"""Reconstruct the signed source from code and compare the ordered evidence."""
from copy import deepcopy
from pathlib import Path
import json
import sys

from seed import HERE, oracle


def decode(code):
    data = bytes.fromhex(code)
    assert data.startswith(bytes.fromhex('b801000000')) and data.endswith(b'\xc3')
    data = data[5:-1]
    clauses = []
    while data:
        assert data[:2] == b'\x31\xc9'
        data = data[2:]
        row = []
        while data[:2] != b'\x21\xc8':
            lit = {b'\x89\xfa':1, b'\x89\xf2':2}[data[:2]]
            data = data[2:]
            if data.startswith(b'\x83\xf2\x01'):
                data, lit = data[3:], -lit
            assert data[:2] == b'\x09\xd1'
            data = data[2:]
            row.append(lit)
        clauses.append(row)
        data = data[2:]
    return clauses


def audit(data):
    plan = json.loads((HERE/'protocol.json').read_text())
    cases = plan['cases']
    assert data['profile'] == plan['profiles']
    first, repeat, alternate, restored = data['builds']
    assert repeat == restored == {k:first[k] for k in repeat}
    for build,selected in zip(data['builds'],['pair','pair','other','pair'],strict=True):
        assert [r['name'] for r in build['records']] == list(cases)+[selected]
        for r in build['records']:
            assert decode(r['bytes']) == r['rows'] == cases[r['name']]
            assert oracle(r['rows']) == r['outputs']
        assert set(build['modules']) == {'Images','Search','CDCL','Compiler'}
        for name,entry in build['modules'].items():
            assert entry['replay'].splitlines() == ['replaying '+name]
            if name!='Images':
                assert entry == first['modules'][name]
                assert entry['source'] == data['inputs'][name+'.lean']
        assert set(build['proof']['roots']) == {'Bootstrap.search','Bootstrap.checker','images','selectedCorrect'}
        assert 'no typechecker errors' in build['proof']['nanoda']
    assert alternate['proof']['export'] != first['proof']['export']
    for key in ['artifact','source']:
        assert alternate['modules']['Images'][key] != first['modules']['Images'][key]
    assert data['recovery'] == {k:first['records'][-1][k] for k in ['bytes','outputs']}
    neg = first['negative']
    assert decode(neg['code']) != cases['pair']
    assert neg['outputs'] == oracle(cases['pair'])
    assert 'unsolved goals' in neg['rejection']


def main():
    if not __debug__:
        raise SystemExit('enable assertions')
    data = json.loads(Path(sys.argv[1]).read_text())
    audit(data)
    # Freeze identity against the original package even if outcomes agree.
    from check import typed
    try:
        typed([[3]])
    except ValueError:
        pass
    else:
        raise AssertionError('unsupported variable')
    for label in ['omission','duplicate','stale','relabel','flip','reorder','profile','operand','proof']:
        bad = deepcopy(data)
        rows = bad['builds'][0]['records']
        if label == 'omission':
            rows.pop()
        elif label == 'duplicate':
            rows.append(rows[0])
        elif label == 'stale':
            bad['builds'][3] = bad['builds'][2]
        elif label == 'relabel':
            rows[-1] = dict(rows[-2], name='pair')
        elif label == 'flip':
            rows[-1]['outputs'][0] ^= 1
        elif label == 'reorder':
            rows[-1]['bytes'] = rows[4]['bytes']
        elif label == 'profile':
            bad['profile'] += ' noncanonical'
        elif label == 'operand':
            rows[-1]['bytes'] = bad['builds'][0]['negative']['code']
        else:
            bad['builds'][3]['proof'] = bad['builds'][2]['proof']
        if label in ['omission','duplicate','relabel','flip','reorder','operand']:
            for i in [1,3]:
                bad['builds'][i]['records'] = rows
        try:
            audit(bad)
        except AssertionError:
            print('rejected',label)
        else:
            raise AssertionError(label)


if __name__ == '__main__':
    main()

"""Negative controls for the persisted roster and claim records."""
from copy import deepcopy
import json
from tempfile import TemporaryDirectory
from pathlib import Path

from inventory import HERE, publish, residual
from check import ledger


def reject(path, expected, changed):
    path.write_text(changed)
    try:
        publish(path, expected)
    except AssertionError:
        return
    raise AssertionError('accepted altered evidence')


with TemporaryDirectory() as tmp:
    path = Path(tmp)/'mutant'
    original = (HERE/'inventory.jsonl').read_text()
    rows = original.splitlines(keepends=True)
    reject(path,original,''.join(rows[1:]))
    reject(path,original,''.join([rows[0],*rows]))
    claims = ledger()
    expected = json.dumps(claims,indent=2,sort_keys=True)+'\n'
    for key,value in [('path',claims[-1]['path']),('blob','0'*40),('lines',[1,5]),
                      ('check and outcome','accepted without rerun')]:
        mutant = deepcopy(claims)
        mutant[0][key] = value
        reject(path,expected,json.dumps(mutant,indent=2,sort_keys=True)+'\n')
    assert residual(9,[['a','x',2,5],['b','y',4,7]],[[9,9]]) == [[1,1],[8,8]]
    try:
        residual(9,[['a','z',1,10]],[])
    except AssertionError:
        pass
    else:
        raise AssertionError('out of range')
print('roster, claim and interval controls passed')

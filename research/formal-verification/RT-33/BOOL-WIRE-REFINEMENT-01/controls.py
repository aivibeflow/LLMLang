"""Require both pre-kernel and kernel controls to fail at the intended gate."""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import tempfile

from audit import HERE, obligations

rows = json.loads((HERE / 'raw.json').read_bytes())['runs']
assert __debug__
list(obligations(rows))
for fault in ('omit', 'duplicate', 'wrong-subject', 'stale-key', 'short-census'):
    changed = deepcopy(rows)
    if fault == 'omit':
        changed.pop()
    elif fault == 'duplicate':
        changed[-1] = changed[-2]
    elif fault == 'wrong-subject':
        changed[0]['wire'] = rows[1]['wire']
    elif fault == 'stale-key':
        changed[0]['key'] = rows[1]['key']
    else:
        changed[0]['result'][2] -= 1
    try:
        list(obligations(changed))
    except AssertionError:
        print(fault, 'rejected by roster/binding')
    else:
        raise AssertionError(fault)

for fault in ('changed-table', 'flipped-verdict'):
    changed = deepcopy(rows)
    if fault == 'changed-table':
        changed[6]['result'][0][0][0] = True
    else:
        changed[6]['result'][1] = False
    # Limit reduction to the affected conformance subject.
    subject = [s for s in obligations(changed)
               if s.startswith(('def w6 ', 'def k6 ', 'theorem parsed6 ', 'theorem verdict6 '))]
    assert len(subject) == 4
    with tempfile.TemporaryDirectory() as tmp:
        file = Path(tmp) / 'Negative.lean'
        file.write_text((HERE / 'Wire.lean').read_text() + '\n'.join(subject) + '\n')
        result = subprocess.run(['lean', str(file)], capture_output=True, text=True, timeout=900)
        assert result.returncode == 1 and 'decide' in result.stdout and 'false' in result.stdout, result
        print(fault, 'rejected by Lean')

"""Reuse the maintained e2e client and independently qualified certificate control."""
import gzip
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'VCG-RECORD-CHECKER-PHASE-01'))
import capture
import audit

out = Path(sys.argv[1]).resolve()
tools = {name: Path(arg).resolve(strict=True) for name, arg in
         zip(('server', 'z3', 'cvc5', 'carcara'), sys.argv[2:], strict=True)}
absence = {name: shutil.which(name) for name in ('boogie', 'why3', 'dotnet', 'java', 'javac')}
assert not any(absence.values()), absence
cpu = min(os.sched_getaffinity(0))
os.sched_setaffinity(0, {cpu})
data = dict(baseline='9e3bb2b35b58a4df4dd5627b1d60a0aa1af069af',
            registration='846f56e924f696d2fe9b202d988ce494d7e5fd3f',
            tools={k: capture.digest(v) for k, v in tools.items()},
            absence=absence, cpu=cpu, pairs=[], qualification_only=True,
            protocolSha256=capture.digest(HERE / 'protocol.md'),
            fixtureSha256=capture.digest(capture.HERE / 'fixture.json'),
            captureSha256=capture.digest(capture.__file__),
            observerSha256=capture.digest(capture.HERE / 'observe.py'))
for key in ('z3', 'cvc5', 'carcara'):
    assert data['tools'][key] == capture.PLAN['tools'][key]
with TemporaryDirectory(dir=out.parent) as directory:
    for i in range(-1, 6):
        order = ['positive', 'negative']
        if i >= 0 and i % 2:
            order.reverse()
        pair = dict(index=max(i, 0), order=order)
        for arm in order:
            pair[arm] = capture.run_arm(tools, Path(directory) / f'{i}-{arm}', arm)
        data['pairs'].append(pair)
        dest = out.with_suffix('.qualification.gz') if i < 0 else out
        dest.write_bytes(gzip.compress(json.dumps(data, sort_keys=True).encode(), mtime=0))
        if i < 0:
            verified = audit.qualify(data, tools['carcara'])
            assert verified['exact_valid'] and verified['changed_refused']
            data.update(qualification_only=False, pairs=[], qualification=verified)

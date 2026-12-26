"""Publish only projected frames. Preserve pre-projection hash commitments."""
import gzip
import hashlib
import json
import os
from pathlib import Path
import re

here = Path(__file__).resolve().parent
for phase in ('controls', 'fit', 'dev', 'held'):
    raw = (Path(os.environ['OUT'])/(phase+'.jsonl')).read_bytes()
    rows = [json.loads(x) for x in raw.splitlines()]
    for row in rows:
        for frame in row.get('frames', []):
            for side in ('request', 'response'):
                key = side+'_utf8'
                value = frame[key]
                assert hashlib.sha256(value.encode()).hexdigest() == frame[side+'_sha256']
                frame[key] = value.replace('/workspace/.llmlang-venv/bin/z3', '/tools/z3')
                frame[side+'_sha256'] = hashlib.sha256(frame[key].encode()).hexdigest()
    output = ''.join(json.dumps(x, sort_keys=True, separators=(',', ':'))+'\n' for x in rows)
    assert not re.search(r'(?<!/)/workspace/|/home/|/tmp/|Bearer |Authorization:|127\.0\.0\.1',output), phase
    (here/(phase+'.jsonl.gz')).write_bytes(gzip.compress(output.encode(),mtime=0))
    print(phase, hashlib.sha256(raw).hexdigest())

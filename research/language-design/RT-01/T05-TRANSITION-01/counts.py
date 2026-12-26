"""Post-collection inventory and cross-checks, separate from the preregistered reader."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

root = Path(sys.argv[1])
summary = json.loads((root/'summary.json').read_bytes())
print('| Arm | MCP records | VERIFIED | REJECTED | MCP elapsed seconds | Native words |')
print('|---|---:|---:|---:|---:|---:|')
images = []
for name in ('wrong', 'shadow', 'shared'):
    directory = root/name
    rows = [json.loads(line) for line in (directory/'events.jsonl').read_text().splitlines()]
    checks = Counter(row['reply']['structuredContent']['report']['report']['status']
                     for row in rows if row['tool'] == 'verify_workspace')
    seconds = sum(row['elapsed_ns'] for row in rows)/1e9
    count = 0
    for stream in sorted(directory.glob('*.bin')):
        part = stream.stem
        record = json.loads(stream.with_suffix('.json').read_bytes())
        data = stream.read_bytes()
        assert summary[name]['streams'][part] == dict(count=len(data)//8, sha256=sha256(data).hexdigest())
        assert data == (root/'shared'/stream.name).read_bytes()
        count += len(data)//8
        images.append((name, part, record['sha256']))
    print(f"| {name} | {len(rows)} | {checks['VERIFIED']} | {checks['REJECTED']} | {seconds:.3f} | {count} |")
print()
for name, part, digest in images:
    print(f"- {name} {part} `{digest}`")

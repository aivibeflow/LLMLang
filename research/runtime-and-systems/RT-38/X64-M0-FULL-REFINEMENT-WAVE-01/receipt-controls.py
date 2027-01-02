#!/usr/bin/env python3
"""Check that an independent readback rejects detached status and subject mutations."""
import json
import subprocess
import sys
import tempfile
from copy import deepcopy
from pathlib import Path

raw = Path(sys.argv[1]).resolve()
tool = Path(__file__).with_name("replay-receipt.py")
command = [sys.executable, str(tool), str(raw)]
receipt = json.loads(subprocess.check_output(command, text=True))
attacks = {}
attacks["omitted session"] = deepcopy(receipt)
del attacks["omitted session"]["sessions"]["CRefine"]
attacks["duplicate regression row"] = deepcopy(receipt)
attacks["duplicate regression row"]["selector_order"].append("CRefine")
attacks["wrong architecture"] = deepcopy(receipt)
attacks["wrong architecture"]["subject"]["architecture"] = "ARM"
attacks["wrong proof revision"] = deepcopy(receipt)
attacks["wrong proof revision"]["subject"]["pins"]["l4v"]["commit"] = "0" * 40
attacks["changed session result"] = deepcopy(receipt)
row = attacks["changed session result"]["sessions"]["CRefine"]
row["disposition"] = "no execution observed" if row["build_finishes"] else "finished session marker"

results = {}
with tempfile.TemporaryDirectory() as scratch:
    candidate = Path(scratch) / "receipt.json"
    candidate.write_text(json.dumps(receipt))
    assert subprocess.run([*command, "--check", str(candidate)], capture_output=True).returncode == 0
    for name, altered in attacks.items():
        candidate.write_text(json.dumps(altered))
        result = subprocess.run([*command, "--check", str(candidate)], capture_output=True, text=True)
        assert result.returncode and "receipt differs from raw evidence" in result.stderr, name
        results[name] = "rejected"
print(json.dumps(results, indent=2, sort_keys=True))

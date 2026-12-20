"""Run the existing published CLI artifact from a separate cwd and process."""
import json
from pathlib import Path
import subprocess
import sys

A = Path(sys.argv[1]).resolve()
R = json.loads(Path(__file__).with_name("scenarios.json").read_text())
result = []
for exemplar in R:
    p = subprocess.run([A], input=exemplar["stdin"].encode(), capture_output=True, env={}, timeout=5)
    result.append({"id":exemplar["id"], "stdin_hex":exemplar["stdin"].encode().hex(), "exit":p.returncode,
                   "stdout_hex":p.stdout.hex(),"stderr_hex":p.stderr.hex()})
print(json.dumps(result, separators=(",",":")))

"""Capture elapsed time and status even when timeout terminates a phase."""
import json
from pathlib import Path
import subprocess
import sys
import time

out, phase, seconds, pin = sys.argv[1:]
directory = Path(out)
if phase not in ("collect", "audit") or not directory.is_absolute():
    raise ValueError("bad phase arguments")
args = ["timeout", "-k", "3", seconds, sys.executable, "-B",
        str(Path(__file__).with_name(phase + ".py")), pin, str(directory/"raw.jsonl.gz")]
with (directory/(phase+".stdout")).open("xb") as stdout, (directory/(phase+".stderr")).open("xb") as stderr:
    start = time.monotonic_ns()
    code = subprocess.run(args, stdout=stdout, stderr=stderr).returncode
    elapsed = time.monotonic_ns()-start
with (directory/(phase+".json")).open("x") as status:
    json.dump(dict(command=args, exit=code, ns=elapsed), status)
sys.exit(code)

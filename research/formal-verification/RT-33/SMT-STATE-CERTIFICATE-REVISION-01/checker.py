"""Forward an exact real Carcara result, pausing only the armed successful check."""

from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import time


def main():
    root = Path(os.environ["STATE_REVISION_RECEIPTS"])
    assert sys.argv[1:] == ["check", "proof.alethe", "query.smt2"]
    proof = Path("proof.alethe").read_bytes()
    wire = Path("query.smt2").read_text()
    result = subprocess.run([os.environ["STATE_REVISION_CARCARA"], *sys.argv[1:]],
                            capture_output=True, timeout=1)
    row = {"wire": wire, "certificate_sha256": sha256(proof).hexdigest(),
           "verdict": result.stdout.decode().strip(), "exit": result.returncode}
    with (root / "checker.jsonl").open("a") as log:
        print(json.dumps(row), file=log)
    if (root / "arm").exists() and not (root / "held").exists() and row["exit"] == 0 and row["verdict"] == "valid":
        pending = root / "held.tmp"
        pending.write_text(json.dumps(row))
        pending.replace(root / "held")
        deadline = time.monotonic() + 1.6
        while not (root / "release").exists():
            if time.monotonic() >= deadline:
                raise TimeoutError("fixture did not release the real Carcara result within its budget")
            time.sleep(0.005)
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())

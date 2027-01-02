"""Observe the exact request and disposition of the existing external checker."""

from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys


def main():
    """Run the same Carcara command and preserve its clean caller-visible streams."""
    assert sys.argv[1:] == ["check", "proof.alethe", "query.smt2"]
    proof = Path("proof.alethe").read_bytes()
    wire = Path("query.smt2").read_text()
    result = subprocess.run([os.environ["LLMLANG_SMT12_REAL_CHECKER"], *sys.argv[1:]], capture_output=True, timeout=2)
    stdout = result.stdout.decode().strip()
    with Path(os.environ["LLMLANG_SMT12_CHECK_LOG"]).open("a") as log:
        log.write(json.dumps({"wire": wire, "payload_sha256": sha256(proof).hexdigest(),
                              "stdout": stdout, "exit": result.returncode}) + "\n")
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())

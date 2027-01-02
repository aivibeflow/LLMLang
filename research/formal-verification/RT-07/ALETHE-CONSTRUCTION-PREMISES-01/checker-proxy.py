"""Capture the exact two inputs supplied to the ordinary Carcara checker."""

from base64 import b64encode
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys


def main():
    """Forward checkout state and let the real checker produce its own verdict."""
    assert sys.argv[1:] == ["check", "proof.alethe", "query.smt2"]
    proof = Path("proof.alethe").read_bytes()
    wire = Path("query.smt2").read_text()
    result = subprocess.run([os.environ["AL_POINTS_CARCARA"], *sys.argv[1:]], capture_output=True, timeout=3)
    with Path(os.environ["AL_POINTS_OBSERVATIONS"]).open("a") as stream:
        print(json.dumps({"wire": wire, "proof_sha256": sha256(proof).hexdigest(),
                          "stdout": result.stdout.decode().strip(), "exit": result.returncode,
                          "proof_base64": b64encode(proof).decode()}), file=stream)
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())

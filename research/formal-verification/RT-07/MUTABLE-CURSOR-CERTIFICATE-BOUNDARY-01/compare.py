"""Compare package evidence and native observations, retaining fresh binary identities."""

import hashlib
import json
from pathlib import Path
import sys


def stable(raw, audit):
    raw_bytes = Path(raw).read_bytes()
    capture = json.loads(raw_bytes)
    proof = json.loads(Path(audit).read_bytes())
    assert proof.pop("raw_sha256") == hashlib.sha256(raw_bytes).hexdigest()
    for output in capture["native"]:
        output.pop("artifact_sha256")
    return capture, proof


if __name__ == "__main__":
    first_raw, first_audit, second_raw, second_audit = sys.argv[1:]
    assert stable(first_raw, first_audit) == stable(second_raw, second_audit)
    print("Exact source, proof-role checks, typed wires and native results reproduced.")

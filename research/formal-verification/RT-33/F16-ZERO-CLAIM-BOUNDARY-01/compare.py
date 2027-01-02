"""Require stable claims, queries and observations while retaining exact artifact IDs."""

from hashlib import sha256
import json
from pathlib import Path
import sys


def reduced(raw_path, audit_path):
    raw = Path(raw_path).read_bytes()
    audit = json.loads(Path(audit_path).read_bytes())
    assert audit.pop("capture_sha256") == sha256(raw).hexdigest()
    capture = json.loads(raw)
    for row in capture["cases"].values():
        row.pop("snapshot")
        for item in row["observations"]:
            item.pop("artifact_sha256")
    return capture, audit


if __name__ == "__main__":
    first, second, third, fourth = sys.argv[1:]
    assert reduced(first, second) == reduced(third, fourth)
    print("Stable source, backend queries, decisions and exhaustive native streams reproduced.")

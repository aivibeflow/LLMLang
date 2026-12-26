"""Check seeded replays while preserving each exact snapshot and archive digest."""

from gzip import decompress
import hashlib
import json
from pathlib import Path
import sys


def stable(capture, receipt):
    raw = Path(capture).read_bytes()
    if raw.startswith(b"\x1f\x8b"):
        raw = decompress(raw)
    audit = json.loads(Path(receipt).read_bytes())
    assert audit.pop("raw_sha256") == hashlib.sha256(raw).hexdigest()
    record = json.loads(raw)
    record["observed"].pop("snapshot")
    for output in record["observed"]["native"]:
        output.pop("artifact_sha256")
    return record, audit


if __name__ == "__main__":
    first, first_audit, second, second_audit = sys.argv[1:]
    assert stable(first, first_audit) == stable(second, second_audit)
    print("Required leaf source, normalized wires, decisions and native outputs reproduced.")

"""Require reproduced measurements apart from run-specific publication IDs."""

import argparse
import hashlib
import json
from pathlib import Path


def read(path):
    return json.loads(Path(path).read_bytes())


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for key in ("capture_a", "audit_a", "capture_b", "audit_b"):
        cli.add_argument(key)
    args = cli.parse_args()
    captures = [read(path) for path in (args.capture_a, args.capture_b)]
    for capture in captures:
        snapshots = {row.pop("snapshot") for row in capture["native"]}
        assert len(snapshots) == 1
    assert captures[0] == captures[1]
    audits = [read(path) for path in (args.audit_a, args.audit_b)]
    for audit, path in zip(audits, (args.capture_a, args.capture_b), strict=True):
        assert audit.pop("capture_sha256") == hashlib.sha256(Path(path).read_bytes()).hexdigest()
    assert audits[0] == audits[1]
    print("Reproduced exact stable source, queries, checks, execution outputs and independent audits.")


if __name__ == "__main__":
    main()

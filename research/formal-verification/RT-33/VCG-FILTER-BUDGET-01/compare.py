"""Compare exact research receipts, excluding run-specific executable identities."""

import argparse
import json
from pathlib import Path


def comparable(path):
    evidence = json.loads(path.read_bytes())
    roles = [row for arm in evidence["arms"].values() for row in arm["roles"]]
    roles.extend(evidence["finite_native"]["reference_roles"])
    for role in roles:
        fingerprint = role["solver"]["fingerprint"]
        assert fingerprint["executable"].startswith("<scratch>/")
        del fingerprint["executable_digest"]
    del evidence["finite_native"]["artifact_sha256"]
    return evidence


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("left", type=Path)
    parser.add_argument("right", type=Path)
    args = parser.parse_args()
    assert comparable(args.left) == comparable(args.right)

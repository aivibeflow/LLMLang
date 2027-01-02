"""Compare exact CF-008 observations and preserve each run's artifact identities."""

from hashlib import sha256
import json
from pathlib import Path
import sys


def stable(path):
    """Keep stable inputs and results while extracting the observed publication variant."""
    raw = Path(path).read_bytes()
    receipt = json.loads(raw)
    build = receipt["build"]
    assert build.pop("build_snapshot_id") == build["snapshot_id"]
    variant = {name: build.pop(name) for name in ("snapshot_id", "native_elf_sha256")}
    variant["receipt_sha256"] = sha256(raw).hexdigest()
    return receipt, variant


def main(first, second):
    """Require the native result, archive and source identities to match across the runs."""
    a, variant_a = stable(first)
    b, variant_b = stable(second)
    assert a == b
    print(json.dumps(a | {"raw_run_variants": [variant_a, variant_b]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main(*sys.argv[1:])

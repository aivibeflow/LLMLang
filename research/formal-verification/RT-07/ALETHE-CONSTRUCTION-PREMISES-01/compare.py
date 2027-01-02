"""Compare source, checked proofs and independent model observations across two catalogs."""

from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent


def compare(first, second):
    """Check stable evidence while retaining exact normally assigned snapshot IDs."""
    left, right = [json.loads(file.read_text()) for file in (first, second)]
    for key in left.keys() - {"source"}:
        assert left[key] == right[key], key
    a, b = left["source"], right["source"]
    for key in a.keys() - {"snapshot", "package_tables"}:
        assert a[key] == b[key], key
    ta, tb = a["package_tables"], b["package_tables"]
    changes = sorted(name for name in ta if ta[name] != tb[name])
    assert set(changes) <= {"verification_runs.json"}, changes
    return {"raw_sha256": [sha256(file.read_bytes()).hexdigest() for file in (first, second)],
            "snapshot_ids": [a["snapshot"], b["snapshot"]], "changed_package_tables": changes,
            "construction_rule": a["stored_rule"]["ruleHash"],
            "wire_sha256": sha256(left["ordinary_checked_replay"]["wire"].encode()).hexdigest(),
            "proof_sha256": left["certificate_sha256"],
            "stable_direct_checker_cases": len(left["controls"]),
            "stable_source_mutations": len(left["source_mutations"])}


if __name__ == "__main__":
    files = [Path(path) for path in sys.argv[1:]] or [HERE / "evidence.json", HERE / "replay.json"]
    print(json.dumps(compare(*files), indent=2))

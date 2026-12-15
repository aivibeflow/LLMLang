"""Check the inventory against published bodies, independently of its generator."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
SNAPSHOT = ROOT / "draft/build/server/tests/fixtures/package_equivalence_snapshot.json"
GAPS = {"NOT_REPRESENTABLE", "UNSUPPORTED_BY_OLD_FRONTEND"}


def account(functions, inventory):
    expected = {}
    for package, function in functions:
        key = (package, function["implHash"])
        if key in expected:
            raise ValueError(f"duplicate publication row {key}")
        body = function.get("canonicalBody")
        expected[key] = (isinstance(body, dict) and "foreign" in body) or (
            not body and isinstance(function.get("cImport"), dict)
        )
    if not expected:
        raise ValueError("empty publication inventory")
    counts = Counter()
    gaps = Counter()
    for row in inventory:
        key = (row["package"], row["impl_hash"])
        if key not in expected:
            raise ValueError(f"unexpected or duplicate classification {key}")
        declaration = expected.pop(key)
        status = row["status"]
        if status not in GAPS | {"EQUIVALENT", "DECLARATION"}:
            raise ValueError(f"unknown status {status} for {key}")
        if (status == "DECLARATION") != declaration:
            raise ValueError(f"declaration/body mismatch for {key}")
        if bool(row["reason"].strip()) != (status != "EQUIVALENT"):
            raise ValueError(f"inconsistent reason for {key}")
        counts[status] += 1
        if status in GAPS:
            gaps[key[0]] += 1
    if expected:
        raise ValueError(f"missing classifications for {len(expected)} functions including {min(expected)}")
    return counts, gaps


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--require-complete", action="store_true",
                        help="fail on any body without matching canonical projections")
    args = parser.parse_args()
    base = ROOT / "draft"
    sources = (
        (path.parent.relative_to(base).as_posix(), row)
        for directory in ("examples", "packages")
        for path in sorted((base / directory).glob("*/functions.json"))
        for row in json.loads(path.read_text(encoding="utf-8"))
    )
    try:
        counts, gaps = account(sources, json.loads(SNAPSHOT.read_text(encoding="utf-8"))["rows"])
    except (ValueError, KeyError, TypeError, OSError) as exc:
        sys.exit(f"Invalid unified coverage evidence — {exc}")
    print(json.dumps({"rows": sum(counts.values()), "status": counts, "gaps": gaps}, sort_keys=True))
    if args.require_complete and gaps:
        sys.exit(f"AG-2/AG-3 blocked by {sum(gaps.values())} unconfirmed executable bodies")


if __name__ == "__main__":
    main()

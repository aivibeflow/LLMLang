"""Compare separate replay receipts while preserving scheduler-visible differences."""

import argparse
from hashlib import sha256
import json
from pathlib import Path


def projection(ledger):
    """Preserve probe fields apart from relative order of independent releases."""
    result = []
    for row in ledger["observations"]:
        if row["mode"] == "parallel":
            first, second, *releases = row["events"]
            assert first["action"] == second["action"] == "allocate"
            assert len(releases) == 2 and all(event["action"] == "release" for event in releases)
            row = row | {"events": [first, second, *sorted(releases, key=lambda event: event["bytes"])]}
        result.append(row)
    return result


def compare(first, second):
    """Verify source, runtime, and semantic correspondence across two build roots."""
    data = [json.loads(path.read_text()) for path in (first, second)]
    for key in ("study", "baseline", "language", "host", "inputs", "authoring_helpers", "server", "rustc",
                "providers", "checksums"):
        assert data[0][key] == data[1][key], key
    assert data[0]["snapshots"]["packets"] == data[1]["snapshots"]["packets"]
    changed_tables = {}
    for name in ("builtin", "packets"):
        left, right = (receipt["package_tables"][name] for receipt in data)
        changes = sorted(table for table in left if left[table] != right[table])
        assert set(changes) <= {"manifest.json", "package.json", "verification_runs.json"}, (name, changes)
        changed_tables[name] = changes
    assert projection(data[0]) == projection(data[1])
    first_rows, second_rows = (receipt["observations"] for receipt in data)
    builds = []
    for left, right in zip(data[0]["builds"], data[1]["builds"], strict=True):
        assert left["level"] == right["level"] and left["symbol"] == right["symbol"]
        assert left["source"] == right["source"]
        builds.append({"level": left["level"], "archive_first": left["archive"],
                       "archive_second": right["archive"], "driver_first": left["driver"],
                       "driver_second": right["driver"]})
    return {
        "receipts_sha256": [sha256(path.read_bytes()).hexdigest() for path in (first, second)],
        "semantic_observations": len(first_rows),
        "snapshots": [receipt["snapshots"] for receipt in data],
        "changed_package_tables": changed_tables,
        "nonmatching_independent_release_orders": sum(a["events"] != b["events"]
                                                      for a, b in zip(first_rows, second_rows, strict=True)),
        "builds": builds,
    }


def main():
    """Regenerate the stable cross-run comparison ledger."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("primary", type=Path)
    parser.add_argument("repeat", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(args.primary, args.repeat), indent=2))


if __name__ == "__main__":
    main()

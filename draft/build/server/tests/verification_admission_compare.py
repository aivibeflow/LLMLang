"""Compare maintained-cache request traces and emit one row per matching phase."""

import csv
import json
from pathlib import Path
import sys


STAGES = {
    "upgrade": "mcp-stage/verify_revision/dependency upgrade",
    "projection": "mcp-stage/verify_revision/publication projection",
    "gate": "mcp-stage/verify_revision/publication gate",
}
ADMISSION = (
    "validate revision", "call membership", "owner identities", "native validation",
    "live inputs", "candidate owner", "dependency owner", "lifecycle",
    "build owner graph", "reuse owner graph", "reuse nested candidate", "reuse nested snapshot",
    "provider package", "reuse provider package",
    "derive owner contract", "reuse owner contract", "derive unified callee", "reuse unified callee",
)


def comparable(row):
    return {k: v for k, v in row.items() if k not in
            ("server", "store", "wall_ns", "cpu_ns", "events")}


def event(row, key):
    return row["events"].get(key, [0, 0])


def starts(row):
    return [event(row, key)[0] for key in ("solver/Boogie and Z3", "solver/Z3")]


def measurements(base, candidate):
    stats = base.get("cache", {})
    runs = stats.get("verification_runs", {})
    row = {k: base.get(k, "") for k in (
        "store", "package", "phase", "status", "version", "projection",
        "dependency_digest", "dependency_checks",
    )}
    if "archive_digest" in base:
        row["archive_digest"] = base["archive_digest"]
        row["identity_digest"] = base.get("identity_digest", "")
    for name, counter in (("generation", stats.get("generation")),
                          ("disk", stats.get("generation_disk")),
                          ("verdict", stats.get("verdicts")),
                          ("run", runs.get("lookups"))):
        for field in ("hits", "misses"):
            row[f"{name}_{field}"] = counter[field] if counter else ""
    for field in ("local_rows", "package_rows", "certificates_rechecked",
                  "solver_checks_avoided", "package_solver_checks_avoided"):
        row[field] = runs.get(field, "")
    for field in ("generated", "replayed"):
        row[f"certificates_{field}"] = stats.get("certificates", {}).get(field, "")
    row["boogie_batches"], row["direct_z3"] = starts(base)
    for label, request in (("base", base), ("candidate", candidate)):
        for clock in ("wall", "cpu"):
            row[f"{label}_{clock}_ms"] = round(request[f"{clock}_ns"] / 1e6, 3)
        for name, key in STAGES.items():
            row[f"{label}_{name}_ms"] = round(event(request, key)[1] / 1e6, 3)
        for name in ADMISSION:
            count, ns = event(request, "admission/" + name)
            field = label + "_" + name.replace(" ", "_")
            row[field + "_count"] = count
            row[field + "_ms"] = round(ns / 1e6, 3)
    if "apply_digest" in base:
        assert base["apply_digest"] == candidate["apply_digest"]
    row["apply_digest"] = base.get("apply_digest", "")
    for label, request in (("base", base), ("candidate", candidate)):
        for name, key in (("load_tables", "mcp-stage/import_package/load package tables"),
                          ("apply_validation", "mcp-stage/apply_change_set/validate edited program")):
            count, ns = event(request, key)
            row[f"{label}_{name}_count"] = count
            row[f"{label}_{name}_ms"] = round(ns / 1e6, 3)
        for name in ("read manifest", "read index", "scan dump", "stored graph", "content digest",
                     "validate function", "compare function", "reuse function", "derive features",
                     "check feature index", "generator input digest", "read receipt", "decode receipt",
                     "lookup grammar", "parse grammar", "parse named form", "parse signature",
                     "check named signature", "derive selected manifest", "parse selected manifest"):
            count, ns = event(request, "storage/" + name)
            field = label + "_" + name.replace(" ", "_")
            row[field + "_count"] = count
            row[field + "_ms"] = round(ns / 1e6, 3)
    return row


def compare(paths):
    traces = [list(map(json.loads, (Path(path) / "requests.jsonl").read_text().splitlines()))
              for path in paths]
    stores = ("sqlite", "sqlite", "file", "file")
    if len(traces) == 2:
        stores = (traces[0][0]["store"],) * 2
    for trace, store in zip(traces, stores, strict=True):
        assert trace and all(row["store"] == store for row in trace)
        assert {r["package"] for r in trace if r["phase"] == "cold"} == {
            r["package"] for r in trace if r["phase"] == "restart"} != set()
    if "archive_digest" in traces[0][0]:
        identities = [json.loads((Path(path) / "identities.json").read_bytes()) for path in paths]
        assert all(snapshot == identities[0] for snapshot in identities)
        assert identities[0].keys() == {r["package"] for r in traces[0] if r["phase"] == "import"}
    writer = None
    images = [trace[0]["server"] for trace in traces[:2]]
    assert images[0] != images[1]
    for requests in zip(*traces, strict=True):
        base = requests[0]
        for i, row in enumerate(requests):
            assert row["server"] == images[i % 2]
            assert comparable(row) == comparable(base), (comparable(row), comparable(base))
            assert starts(row) == starts(base), (row["package"], row["phase"])
        for pair in zip(requests[::2], requests[1::2], strict=True):
            row = measurements(*pair)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, fieldnames=row, lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) not in (3, 5):
        sys.exit("Use assertions and pass a base/candidate pair or four trace directories in order "
                 "base-sqlite candidate-sqlite base-file candidate-file")
    compare(sys.argv[1:])

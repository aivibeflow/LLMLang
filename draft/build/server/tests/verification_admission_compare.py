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
    return row


def compare(paths):
    traces = [list(map(json.loads, (Path(path) / "requests.jsonl").read_text().splitlines()))
              for path in paths]
    for trace, store in zip(traces, ("sqlite", "sqlite", "file", "file"), strict=True):
        assert trace and all(row["store"] == store for row in trace)
        assert {r["package"] for r in trace if r["phase"] == "cold"} == {
            r["package"] for r in trace if r["phase"] == "restart"} != set()
    writer = None
    for base, candidate, other_base, other_candidate in zip(*traces, strict=True):
        assert base["server"] == other_base["server"] != candidate["server"] == other_candidate["server"]
        for row in (candidate, other_base, other_candidate):
            assert comparable(row) == comparable(base), (comparable(row), comparable(base))
            assert starts(row) == starts(base), (row["package"], row["phase"])
        for pair in ((base, candidate), (other_base, other_candidate)):
            row = measurements(*pair)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, fieldnames=row, lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 5:
        sys.exit("Use assertions and pass four trace directories in order "
                 "base-sqlite candidate-sqlite base-file candidate-file")
    compare(sys.argv[1:])

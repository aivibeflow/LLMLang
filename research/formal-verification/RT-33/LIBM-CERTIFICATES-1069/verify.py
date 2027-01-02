"""Rebuild obligation coverage and costs from recorded query outcomes."""
import csv
from math import isclose
from pathlib import Path

ROOT = Path(__file__).parent
ROUTES = ("z3", "alethe", "adaptive", "cpc")


def read(name):
    with (ROOT / (name + ".csv")).open() as stream:
        return list(csv.DictReader(stream))


def index(rows, key):
    result = {key(row): row for row in rows}
    assert len(result) == len(rows), "duplicate key"
    return result


def check(phase, expected, timing_file):
    inputs = index(read("inputs"), lambda row: row["before"][:20])
    mapping = {h: row[phase][:20] for h, row in inputs.items()}
    queries = set(mapping.values())
    assert len(mapping) == 2084 and len(queries) == expected
    table = index(read(phase), lambda row: (row["query"], row["route"]))
    assert table.keys() == {(q, r) for q in queries for r in ROUTES}
    for line in read(timing_file):
        sample, route = line["sample"], line["route"]
        if sample not in ("all", "valid", "produced"):
            continue
        rows = [table[q, route] for q in queries]
        if sample == "valid":
            rows = [row for row in rows if row["status"] == "valid"]
        if sample == "produced":
            rows = [row for row in rows if int(row["bytes"])]
        assert len(rows) == int(line["count"])
        for field in ("gen_s", "check_s", "bytes"):
            total = sum(float(row[field] or 0) for row in rows)
            assert isclose(total, float(line[field + "_sum"]), abs_tol=1e-6)
    by_hash = lambda row: row["obligation_hash"]
    subjects = index(read("subjects"), by_hash)
    audit = index(read("audit"), by_hash)
    assert len(subjects) == 388 and subjects.keys() == audit.keys()
    assert {q for row in subjects.values() for q in row["unsat"].split()} == mapping.keys()
    results = {}
    for h, subject in subjects.items():
        qs = {mapping[q] for q in subject["unsat"].split()}
        assert qs and audit[h][phase + "_domain_valid"] == "True"
        assert all(subject[k] == audit[h][k] for k in ("kind", "route"))
        valid = {r: {q for q in qs if table[q, r]["status"] == "valid"} for r in ROUTES}
        results[h] = {r: valid[r] == qs for r in ROUTES}
        results[h]["either"] = any(results[h].values())
        results[h]["mixed_queries"] = set.union(*valid.values()) == qs
        for r in ROUTES:
            generated = all(int(table[q, r]["bytes"]) > 0 for q in qs)
            assert str(generated) == audit[h][phase + "_" + r + "_generated"]
    for h, subject in subjects.items():
        closure = {h, *subject["summary_dependencies"].split()}
        for r, value in results[h].items():
            key = phase + "_" + r
            assert str(value) == audit[h][key + "_valid"]
            assert str(all(results[j][r] for j in closure)) == audit[h][key + "_with_dependencies"]
    print(phase, len(queries), "queries,", sum(v["either"] for v in results.values()), "covered")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O to enable assertions")
    check("before", 2084, "previous-timings")
    check("after", 2025, "timings")

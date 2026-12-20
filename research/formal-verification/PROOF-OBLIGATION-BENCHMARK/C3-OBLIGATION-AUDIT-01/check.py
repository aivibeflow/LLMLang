"""Reproduce the selected POB evidence identities, obligation roster and scope audit."""

import argparse
from collections import Counter, defaultdict
import csv
from gzip import decompress
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
SEEDS = PROTOCOL["case_baseline"]
PUBLISHED = PROTOCOL["evidence_baseline"]
PRIOR = "CURRENT-ROUTE-CENSUS-01"
SCOPE = {"bounded_full", "conditional", "projection_only", "missing"}


def git_read(checkout, revision, name):
    """Read exact known bytes from the preregistered Git object."""
    return subprocess.check_output(["git", "-C", checkout, "show", f"{revision}:{BENCH}/{name}"],
                                   timeout=30)


def sha(data):
    """Identify exact case, report or archived receipt bytes."""
    return sha256(data).hexdigest()


def source(checkout, revision, name):
    """Include exact byte identity for each selected archive member."""
    return {"path": name, "revision": revision, "sha256": sha(git_read(checkout, revision, name))}


def data(blob, name):
    """Read JSON while preserving the external compressed transport identity."""
    return json.loads(decompress(blob) if name.endswith(".gz") else blob)


def prior_census(checkout):
    """Replay the unmodified earlier cutoff and require byte-identical results."""
    runner = f"{PRIOR}/check.py"
    for path in (runner, f"{PRIOR}/protocol.json"):
        assert (checkout / BENCH / path).read_bytes() == git_read(checkout, PUBLISHED, path)
    baseline = git_read(checkout, PUBLISHED, f"{PRIOR}/census.json")
    result = subprocess.check_output([sys.executable, "-B", str(checkout / BENCH / runner), str(checkout)],
                                     cwd=checkout, timeout=60)
    assert result == baseline
    return json.loads(result), sha(baseline)


def value_at(document, pointer):
    """Read a declared decisive field from a checked-in machine receipt."""
    for field in pointer.split("/"):
        document = document[int(field)] if isinstance(document, list) else document[field]
    return document


def candidate_member(checkout, name):
    """Read the exact candidate Git blob or verified bytes from a later checkout."""
    expected = PROTOCOL["candidate_034"]["members"][name]
    cached = subprocess.run(["git", "-C", checkout, "cat-file", "blob", expected["object"]],
                            capture_output=True, timeout=30)
    payload = cached.stdout if cached.returncode == 0 else (checkout / BENCH / name).read_bytes()
    assert sha(payload) == expected["sha256"]
    return payload


def evidence(checkout, case, old_row, supplements):
    """Join original and more recent ordinary observations to the same case ID."""
    if case in supplements:
        report, receipt, audit, expected = supplements[case]
        files = (report, receipt, audit)
        candidate = case == "034"
        contents = {name: candidate_member(checkout, name) if candidate else git_read(checkout, PUBLISHED, name)
                    for name in files}
        assert ("POB-" + case).encode() in contents[report]
        data(contents[receipt], receipt)
        normalized = data(contents[audit], audit)
        for pointer, value in expected.items():
            assert value_at(normalized, pointer) == value, (case, pointer)
        locations = {}
        for role, name in zip(("report", "receipt", "independent_summary"), files, strict=True):
            location = {"path": name, "sha256": sha(contents[name])}
            if candidate:
                location["staged_blob"] = PROTOCOL["candidate_034"]["members"][name]["object"]
            else:
                location["revision"] = PUBLISHED
            locations[role] = location
        return {"boundary": "separate_candidate" if candidate else "published", **locations,
                "scope_anchors": expected}
    if old_row["coverage"] in ("published_ordinary", "ordinary_candidate"):
        selected = old_row["evidence"]
        result = {}
        for name in ("report", "receipt"):
            result[name] = source(checkout, PUBLISHED, selected[name])
            assert result[name]["sha256"] == selected[name + "_sha256"]
        return {"boundary": "published", **result}
    return None


def main(checkout):
    """Check all 40 published seed identities and 56 expected obligation rows."""
    historic, historic_sha = prior_census(checkout)
    supplements = json.loads((HERE / "supplements.json").read_bytes())
    route_families = json.loads((HERE / "routes.json").read_bytes())
    routes = defaultdict(list)
    for name, cases in route_families.items():
        assert len(cases) == len(set(cases))
        for case in cases:
            routes[case].append(name)
    with (HERE / "obligations.tsv").open(newline="") as fixture:
        selected = defaultdict(dict)
        for row in csv.DictReader(fixture, delimiter="\t"):
            case, obligation = row.pop("case"), row.pop("obligation")
            assert row["coverage"] in SCOPE and obligation not in selected[case]
            assert all(value and value.strip() == value for value in row.values())
            selected[case][obligation] = row
    rows = []
    for old in historic["cases"]:
        identifier = old["id"]
        case = identifier.removeprefix("POB-")
        path = f"cases/{identifier}.json"
        material = git_read(checkout, SEEDS, path)
        assert material == git_read(checkout, PUBLISHED, path) and sha(material) == old["case_sha256"]
        case_record = json.loads(material)
        assert identifier == case_record["id"] and case_record["revision"] == old["revision"]
        expected = {entry["id"]: entry for entry in case_record["obligations"]}
        judgments = selected.pop(case)
        assert set(expected) == set(judgments)
        found = evidence(checkout, case, old, supplements)
        assert all((judgment["coverage"] == "missing") == (found is None) for judgment in judgments.values())
        observed_routes = routes.pop(case, [])
        assert bool(observed_routes) == bool(found)
        rows.append({"id": identifier, "title": case_record["title"], "revision": case_record["revision"],
                     "observed_route_families": observed_routes,
                     "scope": case_record["scope"], "case_sha256": sha(material), "evidence": found,
                     "obligations": [{**entry, **judgments[name]} for name, entry in expected.items()]})
    assert not selected and not routes and len(rows) == 40
    counted = Counter(judgment["coverage"] for row in rows for judgment in row["obligations"])
    assert sum(counted.values()) == 56
    incomplete = {row["id"]: [judgment["id"] for judgment in row["obligations"]
                             if judgment["coverage"] in {"projection_only", "missing"}]
                  for row in rows}
    incomplete = {identifier: obligations for identifier, obligations in incomplete.items() if obligations}
    return {"case_revision": SEEDS, "evidence_revision": PUBLISHED, "historical_census_sha256": historic_sha,
            "counts": {"cases": 40, "published_anchors": sum(row["evidence"] is not None and row["evidence"]["boundary"] == "published" for row in rows),
                       "anchors_with_supplement": sum(row["evidence"] is not None for row in rows),
                       "obligations": sum(counted.values()), "obligation_scopes": counted,
                       "complete_case_route_scope": 40 - len(incomplete)},
            "scope_gaps": incomplete, "cases": rows}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=lambda argument: Path(argument).resolve())
    print(json.dumps(main(parser.parse_args().checkout), indent=2, sort_keys=True))

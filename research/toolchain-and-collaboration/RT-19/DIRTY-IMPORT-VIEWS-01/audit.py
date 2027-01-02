"""Recompute the dirty-view comparison without importing the experiment runner."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
AREA = HERE.parent
LABELS = {"json/http", "json/mcp-stdio", "sqlite/http", "sqlite/mcp-stdio"}
VERSIONS = {"head": "1.0.0", "index": "2.0.0", "worktree": "3.1.0"}
INPUT_PHASES = {"head": "old", "index": "fresh", "worktree": "dirty"}


def read(path):
    return json.loads(path.read_bytes())


def get_fixture(number):
    historical = read(AREA / "TRACKED-IMPORT-RESTART-01" / "bodies.json")[str(number)]
    return historical | read(HERE / "bodies.json")[str(number)]


def expected_views(fixture, files, views):
    assert set(views) == set(VERSIONS)
    table_records = ("package.json", "manifest.json", "functions.json")
    observations = {}
    for package in ("dependency", "consumer"):
        versions = {}
        for label, version in VERSIONS.items():
            values = views[label][package]
            fixture_body = fixture[f"{package}_{INPUT_PHASES[label]}"]
            assert values["helper"] == fixture_body["canonicalBody"]
            assert values["dependencies"] == ({"dependency": version} if package == "consumer" else {})
            assert all(path in files[label] for path in (f"{package}/{table}" for table in table_records))
            versions[label] = values["snapshot"]
        assert len(set(versions.values())) == len(VERSIONS)
        for table in ("package.json", "functions.json"):
            assert len({files[label][f"{package}/{table}"]["oid"] for label in VERSIONS}) == len(VERSIONS)
        observations[package] = versions
    return observations


def summarize(path):
    data = read(path)
    number = data["fixture"]
    source = get_fixture(number)
    expected = read(HERE / "protocol.json")
    assert data["pins"] == {"server": expected["server_sha256"], "baseline": expected["baseline"]}
    assert data["versions"]["mcp"] == expected["mcp_version"]
    shared, cells = data["shared"], data["cells"]
    git, seen = shared["git"], shared["views"]
    files = {label: git[f"{label}_files"] for label in VERSIONS}
    assert git["head_tree"] != git["index_tree"] and git["status"]
    assert len({hashlib.sha256(json.dumps({p: row["oid"] for p, row in rows.items()},
                                       sort_keys=True).encode()).digest()
                for rows in files.values()}) == 3
    projections = expected_views(source, files, seen)
    counts = Counter()
    assert set(cells) == LABELS
    baseline = cells["json/http"]
    paired_keys = set(baseline) - {"catalog_workspace_sha256"}
    git_digest = hashlib.sha256(json.dumps(git, sort_keys=True).encode()).hexdigest()
    for name, cell in cells.items():
        assert {key: cell[key] for key in paired_keys} == {key: baseline[key] for key in paired_keys}, name
        assert cell["exit_status"] == -9 and cell["endpoint_modes"] == ["0600", "0600"]
        assert cell["stale_code"] == "StaleRevision" and cell["retry_revision"] == 1
        assert cell["unchanged_git_projection_after_requests"]
        assert cell["git_projection_sha256"] == [git_digest, git_digest]
        missing = cell["missing"]
        assert missing["code"] == "IoError" and missing["no_new_catalog_state"]
        assert missing["head"] == git["head"] and missing["index_tree"] == git["index_tree"]
        assert set(missing["removed"]) == {path for path in files["worktree"] if path.startswith("consumer/")}
        assert cell["initial_workspaces"] == cell["retained_workspaces"]
        before, after = cell["catalog_workspace_sha256"]
        assert set(before) == {"edited", "sibling"} and before == after
        assert all(len(value) == 64 and int(value, 16) for value in before.values())
        for role, revision, body in (("edited", 1, "local_edit"), ("sibling", 0, "consumer_old")):
            row = cell["retained_workspaces"][role]
            assert row["base"] == projections["consumer"]["head"] and row["revision"] == revision
            assert row["spg"]["manifest"]["dependencies"] == {"dependency": "1.0.0"}
            assert row["spg"]["helper"] == source[body]["canonicalBody"]
            counts["retained_workspaces"] += 1
        assert set(cell["explicit"]) == set(projections)
        for package, versions in projections.items():
            received = cell["explicit"][package]
            assert received["receipt"]["snapshot_id"] == versions["worktree"]
            assert received["receipt"]["version"] == VERSIONS["worktree"]
            assert received["spg"]["manifest"]["dependencies"] == seen["worktree"][package]["dependencies"]
            assert received["spg"]["helper"] == seen["worktree"][package]["helper"]
            assert received["spg"]["main"] == seen["worktree"][package]["main"]
            assert versions["index"] not in cell["after_snapshot_ids"]
            counts["worktree_imports"] += 1
        assert set(cell["before_snapshot_ids"]) == {values["head"] for values in projections.values()}
        assert set(cell["after_snapshot_ids"]) == {
            values[label] for label in ("head", "worktree") for values in projections.values()
        }
        counts.update({"actual_daemon_interruptions": 1, "exact_retries": 1, "stale_refusals": 1,
                       "missing_input_refusals": 1, "unchanged_git_projections": 1, "store_frontend_cells": 1,
                       "observed_files_in_missing_view": len(files["worktree"]) - len(missing["removed"])})
    return counts, {"files_per_view": {name: len(rows) for name, rows in files.items()},
                    "missing_code": baseline["missing"]["code"], "matching_store_and_client_cells": len(cells),
                    "versions": data["versions"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archives", type=Path, nargs="*", default=sorted(HERE.glob("evidence-*.json")))
    args = parser.parse_args()
    assert len(args.archives) == 2
    total = Counter()
    cohorts = {}
    for path in args.archives:
        fixture = str(read(path)["fixture"])
        assert fixture not in cohorts
        counts, details = summarize(path)
        cohorts[fixture] = details
        total.update(counts)
    assert set(cohorts) == {"37", "91"}
    print(json.dumps({"counts": total, "cohorts": cohorts}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

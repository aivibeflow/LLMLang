"""Check the matched recovery cells against a separate state and source oracle."""

import argparse
from copy import deepcopy
import gzip
from hashlib import sha1, sha256
import json
from pathlib import Path

FIXTURE = json.loads((Path(__file__).resolve().parent / "fixture.json").read_bytes())
BASE = "153976c60f209f761da543f3a8b7e3e3760287f9"
DEPENDENCIES = {FIXTURE["dependency"]["name"]: FIXTURE["dependency"]["version"]}


def json_tables(package):
    for name, raw in package["tables"].items():
        assert sha256(raw.encode()).hexdigest() == package["files"][name]
    return {name: json.loads(raw) for name, raw in package["tables"].items()}


def git_blob(raw):
    payload = raw.encode()
    return sha1(f"blob {len(payload)}\x00".encode() + payload).hexdigest()


def git_view(initial, dirty, final):
    assert initial["status"] == [] and initial["index"] == initial["tree"]
    for field in ("head", "tree", "index", "index_rows", "tracked_fixture", "dependency"):
        assert dirty[field] == initial[field]
    assert dirty == final
    assert dirty["status"]
    indexed = {row.split("\t")[1]: row.split()[1] for row in dirty["index_rows"]}
    for name, raw in dirty["tracked_fixture"].items():
        assert git_blob(raw) == indexed["fixture/" + name]
        assert raw == initial["fixture"]["tables"][name]
    files = initial["fixture"]["files"]
    working = dirty["fixture"]["files"]
    changed = {name for name in files.keys() | working.keys() if files.get(name) != working.get(name)}
    assert changed and all(row.startswith((" M fixture/", " D fixture/", "?? fixture/")) for row in dirty["status"])
    assert changed == {row[11:] for row in dirty["status"]}


def pins(identities, old=False):
    suffix = "" if old else "_v2"
    return {name: identities[name + suffix] for name in ("main", "add", "contract")}


def check_spg(spg, role, expected_pins):
    assert spg["name"] == "fixture" and spg["manifest"]["dependencies"] == DEPENDENCIES
    assert spg["version"] == FIXTURE[role]["version"]
    rows = spg["tables"]["functions"]
    assert rows[expected_pins["add"]]["canonicalBody"] == FIXTURE[role]["canonicalBody"]
    body = rows[expected_pins["main"]]["canonicalBody"]
    assert body == '{ return call("%s", "%s"); }' % (expected_pins["add"], expected_pins["contract"])
    edge = {"caller": expected_pins["main"], "callee": expected_pins["add"],
            "required_contract_hash": expected_pins["contract"]}
    assert edge in spg["call_graph"]["edges"]


def check_package(package, role, expected_pins, snapshot, spg=None):
    tables = json_tables(package)
    metadata = tables["package.json"]
    assert metadata["snapshot_id"] == snapshot
    assert metadata["selection"]["entry_point"] == expected_pins["main"]
    assert metadata["selection"]["version"] == FIXTURE[role]["version"]
    assert tables["manifest.json"]["dependencies"] == DEPENDENCIES
    rows = {row["implHash"]: row for row in tables["functions.json"]}
    assert rows[expected_pins["add"]]["canonicalBody"] == FIXTURE[role]["canonicalBody"]
    edges = {(row["callerImplHash"], row["calleeImplHash"], row["callerRequiredContractHash"])
             for row in tables["verification_obligations.json"] if row["kind"] == "call_compatibility"}
    assert (expected_pins["main"], expected_pins["add"], expected_pins["contract"]) in edges
    if spg is not None:
        check_spg(spg, role, expected_pins)
        assert rows == spg["tables"]["functions"]


def check_view(view, base, role_pins, edit, committed):
    assert view["state"] == ("committed" if committed else "open")
    assert view["base_snapshot"] == base and view["revision"] == 1
    assert view["entry_point"] == role_pins["main"]
    assert view["workspace_id"] == edit["workspace_id"]
    assert view["snapshot_id"] == committed and view["manifest"]["dependencies"] == DEPENDENCIES


def catalog_pin(row, name, version, dependencies):
    assert row["name"] == name
    assert row["selection"]["version"] == version and row["dependencies"] == dependencies


def cell_result(cell, cohort, order):
    edits = cohort["edits"]
    old = cohort["publications"]["fixture"]["snapshot_id"]
    dep = cohort["publications"]["dependency"]["snapshot_id"]
    external = cohort["external"]["snapshot_id"]
    selected = cell["selected"]
    import_first = order == "import_first"
    winner = "b" if import_first else "a"
    assert cell["permissions"] == {"mode_before": 0o600, "mode_after": 0o600, "anonymous_before": 401,
                                   "anonymous_after": 401, "retired_after": 401}
    assert cell["process_exit"] == -9
    assert set(cell["tools"]["commit_workspace"]["properties"]) == {
        "workspace_id", "expected_revision", "run_process_cases"}
    assert set(cell["tools"]["import_package"]["properties"]) == {"path"}
    assert not any(name.startswith(("worktree", "repository", "mapping", "operation")) for name in cell["tools"])
    before, after, final = cell["before"], cell["restarted"], cell["final_catalog"]
    assert before == after and before["pending"] is None and final["pending"] is None
    catalog_pin(after["snapshots"][old], "fixture", "1.0.0", DEPENDENCIES)
    catalog_pin(after["snapshots"][dep], "dependency", "1.0.0", {})
    assert [k for k, v in after["snapshots"].items() if v["selection"].get("version") == "2.0.0"] == []
    assert set(final["snapshots"]) == set(after["snapshots"]) | {selected}
    assert all(final["snapshots"][key] == row for key, row in after["snapshots"].items())
    assert selected not in after["snapshots"] and (selected == external) == import_first
    catalog_pin(final["snapshots"][selected], "fixture", "2.0.0", DEPENDENCIES)
    assert cell["open_before"] == cell["open_after"]
    assert cell["accepted"] == cell["replayed"]
    assert cell["final_retry"] == cell["accepted"][winner]
    mutation_rows = [row for row in cell["attempts"] if row["step"] not in ("inspect", "read_spg")]
    rows = {row["step"]: row for row in mutation_rows}
    assert len(mutation_rows) == len(rows) == 12
    assert set(rows) == {"apply_a", "apply_b", "replay_a", "replay_b", "stale_before", "stale_after",
                         "changed_before", "changed_after", "external_import", "commit_a", "commit_b",
                         "final_retry"}
    assert rows["final_retry"]["arguments"] == edits[winner] and not rows["final_retry"]["error"]
    for phase in ("before", "after"):
        stale = rows[f"stale_{phase}"]
        assert stale["arguments"] == edits["a"] | {"idempotency_key": "fresh-stale"}
        assert stale["error"] and stale["response"]["code"] == "StaleRevision"
        changed = rows[f"changed_{phase}"]
        assert changed["arguments"] == edits["a"] | {"expected_revision": 1}
        assert changed["error"] and changed["response"]["code"] == "Conflict"
        assert "idempotency key" in changed["response"]["message"]

    for role, edit in edits.items():
        accepted = cell["accepted"][role]
        role_pins = pins(accepted["identities"])
        request = json.dumps([edit["expected_revision"], edit["operations"]],
                             separators=(",", ":"), sort_keys=True, ensure_ascii=False).encode()
        receipt = after["workspaces"][role]["receipts"][edit["idempotency_key"]]
        assert receipt["digest"] == sha256(request).hexdigest()
        assert isinstance(receipt["principal_uid"], int) and receipt["principal_uid"] >= 0
        assert receipt["operations"] == edit["operations"] and receipt["result"] == accepted
        assert final["workspaces"][role]["receipts"] == after["workspaces"][role]["receipts"]
        assert after["workspaces"][role]["dependencies"] == final["workspaces"][role]["dependencies"] == DEPENDENCIES
        for step in (f"apply_{role}", f"replay_{role}"):
            assert rows[step]["arguments"] == edit and not rows[step]["error"]
        check_view(cell["open_after"][role]["view"], old, role_pins, edit, None)
        check_spg(cell["open_after"][role]["spg"], role, role_pins)
        check_view(cell["open_final"][role]["view"], old, role_pins, edit,
                   selected if role == "a" and not import_first else None)
        assert cell["open_after"][role]["spg"] == cell["open_final"][role]["spg"]

    sequence = ["external_import", "commit_a", "commit_b"] if import_first else [
        "commit_a", "external_import", "commit_b"]
    assert [row["step"] for row in cell["attempts"] if row["step"] in sequence] == sequence
    assert not rows[sequence[0]]["error"] and rows[sequence[0]]["response"]["snapshot_id"] == selected
    for step in sequence[1:]:
        assert rows[step]["error"] and rows[step]["response"]["code"] == "Conflict"
        assert "binding version already identifies another snapshot" in rows[step]["response"]["message"]
    assert rows["external_import"]["arguments"]["path"].endswith("/git/fixture")
    for role in ("a", "b"):
        assert rows[f"commit_{role}"]["arguments"] == {
            "workspace_id": edits[role]["workspace_id"], "expected_revision": 1}
    if import_first:
        assert rows["external_import"]["response"]["verification_status"] == "unchecked"
        assert cell["export"] is None
    git_view(cell["initial_git"], cell["dirty_git"], cell["final_git"])
    old_pins = pins(cohort["baseline_pins"], old=True)
    check_package(cell["retained_export"], "baseline", old_pins, old, cell["old_spg"])
    assert cell["retained_export"] == cell["initial_git"]["fixture"]
    dep_tables = json_tables(cell["dirty_git"]["dependency"])
    assert dep_tables["package.json"]["snapshot_id"] == dep
    assert FIXTURE["dependency"]["canonicalBody"] in {
        row["canonicalBody"] for row in dep_tables["functions.json"]}
    b_pins = pins(cohort["external_authoring"]["identities"])
    assert b_pins == pins(cell["accepted"]["b"]["identities"])
    check_package(cell["dirty_git"]["fixture"], "b", b_pins, external)
    selected_package = cell["dirty_git"]["fixture"] if import_first else cell["export"]
    check_package(selected_package, winner, pins(cell["accepted"][winner]["identities"]), selected,
                  cell["selected_spg"])
    return {
        "winner": winner, "external_import": "unchecked" if import_first else "Conflict",
        "commit_a": "Conflict" if import_first else "published", "commit_b": "Conflict",
        "selected_body": FIXTURE[winner]["canonicalBody"], "dirty_paths": len(cell["dirty_git"]["status"]),
    }


def verify(data):
    assert "failure" not in data and data["seed"] == "37" and data["source"] == BASE
    assert set(data["backends"]) == {"json", "sqlite"}
    summary = {}
    for backend, group in data["backends"].items():
        cells, cohort = group["cells"], group["input"]
        edits = cohort["edits"]
        assert set(edits) == {"a", "b"}
        assert edits["a"]["workspace_id"] != edits["b"]["workspace_id"]
        for edit in edits.values():
            assert edit["expected_revision"] == 0 and edit["idempotency_key"] == "paired-edit"
        assert set(cells) == {"import_first", "commit_first"} and cohort["external_verified"] == "VERIFIED"
        summary[backend] = {}
        for order, pair in cells.items():
            assert set(pair) == {"bundled", "independent"}
            left, right = pair["bundled"], pair["independent"]
            for key in ("permissions", "initial_git", "dirty_git", "tools", "before", "restarted",
                        "accepted", "open_before", "open_after", "old_spg", "selected_spg"):
                assert left[key] == right[key], key
            expected = cell_result(left, cohort, order)
            assert expected == cell_result(right, cohort, order)
            summary[backend][order] = expected | {
                "bundled_subject": left["selected"], "independent_subject": right["selected"]}
    return {"pairs": 4, "cells": 8, "permission_401s": 24, "applied_edits": 16,
            "stored_receipt_retries": 24, "stale_revision_refusals": 16,
            "changed_key_refusals": 16, "version_conflicts": 16, "orders": summary}


def controls(data):
    def missing(items):
        del items["json"]["import_first"]["bundled"]

    def state(items):
        items["sqlite"]["commit_first"]["independent"]["restarted"]["pending"] = {"bad": True}

    def input_change(items):
        attempts = items["json"]["commit_first"]["bundled"]["attempts"]
        next(row for row in attempts if row["step"] == "apply_b")["arguments"]["expected_revision"] = 1

    def wrong_snapshot(items):
        items["sqlite"]["import_first"]["independent"]["selected"] = "0" * 64

    for mutate in (missing, state, input_change, wrong_snapshot):
        changed = deepcopy(data)
        mutate({backend: row["cells"] for backend, row in changed["backends"].items()})
        try:
            verify(changed)
        except AssertionError:
            continue
        raise AssertionError(f"Accepted altered evidence: {mutate.__name__}")
    return 4


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    data = json.loads(gzip.decompress(args.raw.read_bytes()))
    summary = verify(data)
    summary["controls_refused"] = controls(data)
    print(json.dumps(summary, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

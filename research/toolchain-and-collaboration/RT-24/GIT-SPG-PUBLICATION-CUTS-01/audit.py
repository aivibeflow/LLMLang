"""Reconstruct the four paired outcomes from the recorded raw objects and replies."""

import argparse
from base64 import b64decode
from copy import deepcopy
from hashlib import sha1, sha256
import json
from pathlib import Path


def oid(kind, data):
    return sha1(f"{kind} {len(data)}\x00".encode() + data).hexdigest()


def expand(ref, trees, prefix=""):
    data = b64decode(trees[ref], validate=True)
    assert oid("tree", data) == ref
    blobs = {}
    while data:
        entry, tail = data.split(b"\x00", 1)
        mode, leaf = entry.decode().split(" ", 1)
        child, data = tail[:20].hex(), tail[20:]
        path = prefix + leaf
        if mode == "40000":
            blobs.update(expand(child, trees, path + "/"))
        else:
            assert mode == "100644"
            blobs[path] = child
    return blobs


def verify_git(data, parent):
    view = data["view"]
    commit_bytes = b64decode(data["commit_bytes_b64"], validate=True)
    assert oid("commit", commit_bytes) == view["commit"]
    headers = commit_bytes.split(b"\n\n", 1)[0].splitlines()
    assert headers[0].decode() == "tree " + view["tree"]
    assert [item[7:].decode() for item in headers if item.startswith(b"parent ")] == (
        [parent] if parent else [])
    blobs = expand(view["tree"], data["trees_b64"])
    assert blobs == {path: row["oid"] for path, row in data["files"].items()}
    assert view["tree"] == view["index"] and view["status"] == ""
    assert view["worktree"] == {path.removeprefix("payload/"): row["sha256"]
                                for path, row in data["files"].items()}
    wire = {}
    for path, row in data["files"].items():
        if "bytes_b64" in row:
            raw = b64decode(row["bytes_b64"], validate=True)
            assert oid("blob", raw) == row["oid"] and sha256(raw).hexdigest() == row["sha256"]
            wire[path] = json.loads(raw)
    return wire


def check_selected(observed, parent, version, value, pins, dependency):
    wire = verify_git(observed["git"], parent)
    fixture = "payload/fixture/"
    meta = wire[fixture + "package.json"]
    assert meta["snapshot_id"] == observed["fixture"]["snapshot_id"]
    assert observed["fixture"]["version"] == version
    assert meta["selection"]["entry_point"] == pins["main"]
    assert meta["selection"]["version"] == version
    assert observed["fixture"]["verification_status"] == "unchecked"
    assert observed["dependency"]["snapshot_id"] == dependency == wire["payload/dependency/package.json"]["snapshot_id"]
    assert observed["dependency"]["version"] == "1.0.0"
    assert wire[fixture + "manifest.json"]["dependencies"] == {"dependency": "1.0.0"}
    functions = {row["implHash"]: row["canonicalBody"] for row in wire[fixture + "functions.json"]}
    assert functions[pins["add"]] == f"{{ return {value}; }}"
    for role in ("main", "add"):
        raw = observed["functions"][role]["row"]
        assert raw["canonical_body"] == functions[pins[role]]
    assert pins["add"] in functions[pins["main"]] and pins["contract"] in functions[pins["main"]]
    edges = {(row["callerImplHash"], row["calleeImplHash"], row["callerRequiredContractHash"])
             for row in wire[fixture + "verification_obligations.json"]
             if row["kind"] == "call_compatibility" and "callerRequiredContractHash" in row}
    assert (pins["main"], pins["add"], pins["contract"]) in edges
    return meta["snapshot_id"]


def check(data):
    assert "failure" not in data and data["seed"] == "37"
    assert set(data["pairs"]) == {"json", "sqlite"}
    outcome = {}
    for backend, pair in data["pairs"].items():
        fixture, arms = pair["input"], pair["arms"]
        assert set(arms) == {"after_pending", "after_export"}
        assert fixture["verification_status"] == "VERIFIED"
        assert fixture["original_pins"]["main"] != fixture["candidate_pins"]["main"]
        assert fixture["original_pins"]["add"] != fixture["candidate_pins"]["add"]
        assert fixture["original_pins"]["contract"] != fixture["candidate_pins"]["contract"]
        assert set(fixture["schemas"]["commit_workspace"]["properties"]) == {
            "workspace_id", "expected_revision", "run_process_cases"}
        assert set(fixture["schemas"]["import_package"]["properties"]) == {"path"}
        assert "synchronized_commit" not in fixture["tool_names"]
        assert not any("worktree" in name or "mapping" in name for name in fixture["tool_names"])
        pair_result = {}
        for label, arm in arms.items():
            late = label == "after_export"
            assert arm["arm"] == label and arm["scope"] == fixture["candidate"]
            assert arm["before"] == arm["at_cut"] == arm["reopened"] == arm["predecessor"]["git"]["view"]
            assert arm["unsupported"]["code"] == "InvalidArguments"
            assert "expected_git_parent" in arm["unsupported"]["message"]
            assert arm["unknown_tool"]["reply"]["error"] == {"code": -32602, "message": "Unknown tool"}
            paused = arm["pause"]
            assert paused["trace"]["step"] == "commit_workspace/" + (
                "publish package" if late else "write pending journal")
            assert paused["trace"]["status"] == "passed"
            assert paused["process_exit"] == -9
            assert paused["transport"] in {"RemoteDisconnected", "ConnectionResetError"}
            assert paused["workspace"] is None and paused["inventory"]
            assert paused["pending"] not in paused["catalog"]
            assert (paused["staged"], paused["exported"]) == (not late, late)
            resumed = arm["recovered"]
            assert resumed["pending"] is None
            assert resumed["exported"] == late
            assert set(resumed["catalog"]) == (
                set(paused["catalog"]) | ({paused["pending"]} if late else set()))
            assert resumed["workspace"]["state"] == ("committed" if late else "open")
            assert resumed["workspace"]["base_snapshot"] == fixture["baseline"]
            assert resumed["workspace"]["revision"] == fixture["candidate"]["expected_revision"]
            assert resumed["sibling"]["state"] == "open"
            assert resumed["sibling"]["entry_point"] == fixture["sibling_pins"]["main"]
            assert resumed["replayed_edit"]["identities"]["main_v2"] == fixture["candidate_pins"]["main"]
            assert resumed["replayed_edit"]["identities"]["add_v2"] == fixture["candidate_pins"]["add"]
            assert resumed["replayed_edit"]["identities"]["contract_v2"] == fixture["candidate_pins"]["contract"]
            original = check_selected(arm["predecessor"], None, "1.0.0", 42,
                                      fixture["original_pins"], fixture["dependency"])
            assert original == fixture["baseline"]
            target = check_selected(arm["target"], arm["before"]["commit"], "2.0.0", 43,
                                    fixture["candidate_pins"], fixture["dependency"])
            assert target != original
            changed_inventory = sorted(
                key for key in paused["inventory"].keys() | arm["recovered_inventory"].keys()
                if paused["inventory"].get(key) != arm["recovered_inventory"].get(key)
            )
            if late:
                assert resumed["workspace"]["snapshot_id"] == target == paused["pending"]
                assert resumed["retry"]["code"] == "Conflict"
                pins = fixture["candidate_pins"]
                assert {"caller": pins["main"], "callee": pins["add"],
                        "required_contract_hash": pins["contract"]} in resumed["lookup"]["call_graph"]["edges"]
                assert paused["inventory"] == arm["recovered_inventory"]
            else:
                assert resumed["workspace"]["snapshot_id"] is None
                assert resumed["lookup"]["code"] == "MissingReference"
                assert resumed["retry"]["snapshot_id"] == target
                assert paused["pending"] != target
                assert changed_inventory == ["package.json", "verification_runs.dump",
                                             "verification_runs.index.json", "verification_runs.json"]
            assert arm["recovered_inventory"] == {
                path.removeprefix("payload/fixture/"): row["sha256"]
                for path, row in arm["target"]["git"]["files"].items()
                if path.startswith("payload/fixture/")}
            assert arm["stale_ref_exit"] != 0 and arm["after_stale"] == arm["target"]["git"]["view"]
            assert "expected" in arm["stale_ref_stderr"]
            pair_result[label] = {"predecessor_git": arm["before"]["commit"],
                                  "target_git": arm["after_stale"]["commit"],
                                  "predecessor_snapshot": original, "target_snapshot": target,
                                  "target_at_cut": paused["pending"],
                                  "target_visible_after_restart": late,
                                  "export_files": len(arm["recovered_inventory"]),
                                  "changed_export_files": changed_inventory,
                                  "retry": "Conflict" if late else "published"}
        first, last = arms["after_pending"], arms["after_export"]
        assert first["before"] == last["before"] and first["scope"] == last["scope"]
        for arm in (first, last):
            edits = [row for row in arm["transcript"] if row.get("tool") == "apply_change_set"]
            assert len(edits) == 1 and edits[0]["arguments"] == fixture["edit_request"]
        outcome[backend] = pair_result
    return {"cells": 4, "cold_imported_git_generations": 8, "coordinated_cuts": 0,
            "unsupported_argument_probes": 4, "unknown_tool_probes": 4,
            "stale_git_ref_refusals": 4, "pairs": outcome}


def controls(data):
    def remove_arm(changed):
        del changed["pairs"]["json"]["arms"]["after_export"]

    def duplicate_arm(changed):
        arms = changed["pairs"]["json"]["arms"]
        arms["after_export"] = arms["after_pending"]

    def change_restart(changed):
        changed["pairs"]["sqlite"]["arms"]["after_export"]["recovered"]["exported"] = False

    def change_git(changed):
        changed["pairs"]["sqlite"]["arms"]["after_pending"]["reopened"]["commit"] = "0" * 40

    for mutation in (remove_arm, duplicate_arm, change_restart, change_git):
        changed = deepcopy(data)
        mutation(changed)
        try:
            check(changed)
        except AssertionError:
            continue
        raise AssertionError(f"Accepted altered evidence: {mutation.__name__}")
    return 4


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    data = json.loads(args.raw.read_bytes())
    result = check(data)
    result["refused_evidence_controls"] = controls(data)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

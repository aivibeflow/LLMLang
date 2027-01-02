"""Verify four ordinary package histories and match their pinned candidate interruption rows."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
from shutil import copytree, rmtree
import subprocess
import sys
from tempfile import TemporaryDirectory

BASELINE = "e021792caf17a37c5006d9309cae531a00cdcd77"
RT24 = Path("research/toolchain-and-collaboration/RT-24")
ARCHIVE = RT24 / "SNAPSHOT-MAPPING-RECOVERY-01"
COMMON = RT24 / "COMMON-IDENTITY-HISTORIES-01"
TRACKED = RT24 / "GIT-TRACKED-PACKAGE-RECOVERY-01"
PAIRS = {
    "independent_duplicate": ("initial", "duplicate"),
    "split": ("initial", "split"),
    "merge": ("merge_before", "merge"),
    "scoped_move": ("initial", "move"),
}
SELECTIONS = {
    "initial": {"public_a": 42},
    "duplicate": {"public_a": 42, "public_b": 42},
    "split": {"public_legacy": 43, "public_modern": 44},
    "merge_before": {"public_legacy": 43, "public_modern": 44},
    "merge": {"public_joined": 45},
    "move": {"other_a": 42},
}


def pinned_inputs(checkout, server, candidate_replay):
    """Compare all source files and the whole candidate replay byte-for-byte."""
    paths = [TRACKED / n for n in ("check.py", "protocol.json")]
    paths.extend(folder / n for folder in (ARCHIVE, COMMON) for n in ("run.py", "evidence.json"))
    paths.append(ARCHIVE / "scope.md")
    inputs = {}
    for path in paths:
        original = subprocess.check_output(["git", "-C", checkout, "show", f"{BASELINE}:{path}"])
        assert original == (checkout / path).read_bytes()
        inputs[str(path)] = sha256(original).hexdigest()
    replay = candidate_replay.read_bytes()
    assert sha256(replay).hexdigest() == inputs[str(ARCHIVE / "evidence.json")]
    cases = json.loads(replay)
    common = json.loads((checkout / COMMON / "evidence.json").read_bytes())["histories"]
    assert all(cases["archived_history_outcomes"][name] == common[name] for name in PAIRS)
    archive = {label: {"history": common[label], "policies": cases["recovery_cases"][label]} for label in PAIRS}
    spec = importlib.util.spec_from_file_location("ordinary_structural_fixture", checkout / TRACKED / "check.py")
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    ordinary, fixtures = fixture.pinned_inputs(checkout, server)
    return fixture, ordinary, inputs | fixtures, archive


def binding(mcp, key, name, implementation):
    """Create one ordinary named public binding using an unrestricted public contract."""
    return [
        {"op": "put_interface", "id": key, "name": name, "public_contract": mcp.local("display")},
        {"op": "bind", "interface": mcp.local(key), "implementation": implementation,
         "expected_implementation": None},
    ]


def unbind(name, provider):
    """Remove a logical selection with an exact expected implementation."""
    return {"op": "unbind", "name": name, "expected_implementation": provider}


def value(mcp, number):
    """Create a bounded scalar implementation with its explicit result contract."""
    return [mcp.contract(f"contract_{number}", number),
            mcp.implementation(f"value_{number}", mcp.constant(number), mcp.local(f"contract_{number}"))]


def extend(ordinary, client, previous, version, label, operations):
    """Fork a workspace from the exact parent snapshot and select a distinct package version."""
    workspace = client.call("open_workspace", {"snapshot_id": previous["snapshot_id"]})
    return ordinary.apply(client, workspace, label, [
        {"op": "set_version", "version": version, "expected_version": previous["version"]}, *operations])


def inspect(client, package, caller_ids):
    """Compare public SPG rows to regular JSON export rows and recover exact call edges."""
    root = Path(package["package_path"])
    rows = {table: json.loads((root / f"{table}.json").read_text())
            for table in ("versions", "interfaces", "bindings", "functions")}
    graphs = {table: client.call("inspect_spg", {"snapshot_id": package["snapshot_id"], "table": table})
              for table in ("functions", "bindings")}
    functions = {row["implHash"]: row for row in rows["functions"]}
    assert graphs["functions"]["tables"]["functions"] == functions
    bindings = graphs["bindings"]["tables"]["bindings"].values()
    assert sorted(map(json.dumps, bindings)) == sorted(map(json.dumps, rows["bindings"]))
    names = {row["interfaceHash"]: row["name"] for row in rows["interfaces"]}
    version, = [row["versionHash"] for row in rows["versions"] if row["version"] == package["version"]]
    selected = {}
    for row in rows["bindings"]:
        name = names[row["interfaceHash"]]
        if row["versionHash"] == version and name.startswith(("public_", "other_")):
            assert name not in selected and row["arch"] == row["os"] == ""
            selected[name] = {"interface": row["interfaceHash"], "implementation": row["implHash"],
                              "canonicalBody": functions[row["implHash"]]["canonicalBody"]}
    edges = {}
    for caller in caller_ids:
        edge, = [e for e in graphs["functions"]["call_graph"]["edges"] if e["caller"] == caller]
        assert edge["callee"] in functions and edge["required_contract_hash"] in functions[caller]["canonicalBody"]
        edges[caller] = edge
    return {"snapshot": package["snapshot_id"], "version": package["version"],
            "selected": selected, "callers": edges}


def refuse(ordinary, client, published, label, number, caller, interface, target, required):
    """Try an exact ordinary caller rewrite under its unchanged incompatible contract."""
    mcp = ordinary.mcp
    changed = extend(ordinary, client, published, f"9.{number}.0", label, [
        mcp.implementation("retargeted", mcp.call_expression(target, required), required),
        {"op": "bind", "interface": interface, "implementation": mcp.local("retargeted"),
         "expected_implementation": caller},
    ])
    result = client.call("commit_workspace", mcp.scope(changed), succeeds=False)
    failures = sorted({entry["kind"] for entry in result["verification"]["failures"]})
    assert result["code"] == "VerificationFailed" and "provider-guarantee" in failures
    return {"original_caller": caller, "proposed_caller": changed["identities"]["retargeted"],
            "proposed_callee": target, "required_contract": required, "code": result["code"], "kinds": failures}


def author(ordinary, server, catalog):
    """Author the four structural transitions through maintained workspace operations."""
    mcp = ordinary.mcp
    with mcp.server(server, catalog) as client:
        tools = {tool["name"]: tool["inputSchema"] for tool in client.request("tools/list")["tools"]}
        workspace = mcp.create(client, "structural_mapping_fixture")
        start = ordinary.apply(client, workspace, "base-42", mcp.first_operations() + [
            {"op": "put_contract", "id": "display", "rules": []},
            *binding(mcp, "provider_a", "public_a", mcp.local("add")),
        ])
        ids = start["identities"]
        initial, initial_status = ordinary.publish(client, start)
        display = ids["display"]

        def bound(key, name, implementation):
            """Bind using the already published public contract ID."""
            declaration, select = binding(mcp, key, name, implementation)
            return [{**declaration, "public_contract": display}, select]

        add = ids["add"]
        duplicate = extend(ordinary, client, initial, "1.1.0", "ordinary-duplicate",
                           bound("provider_b", "public_b", add))
        split = extend(ordinary, client, initial, "2.0.0", "ordinary-split", [
            unbind("public_a", add), *value(mcp, 43), *value(mcp, 44),
            *bound("legacy", "public_legacy", mcp.local("value_43")),
            *bound("modern", "public_modern", mcp.local("value_44")),
        ])
        duplicate_commit, duplicate_status = ordinary.publish(client, duplicate)
        split_commit, split_status = ordinary.publish(client, split)
        split_ids = split["identities"]
        callers = []
        for number in (43, 44):
            need = split_ids[f"contract_{number}"]
            target = split_ids[f"value_{number}"]
            callers.extend([
                mcp.implementation(f"caller_{number}", mcp.call_expression(target, need), need),
                *bound(f"probe_{number}", f"probe_{number}", mcp.local(f"caller_{number}")),
            ])
        merge_base = extend(ordinary, client, split_commit, "2.1.0", "merge-two-caller-base", callers)
        merge_before, merge_before_status = ordinary.publish(client, merge_base)
        merge = extend(ordinary, client, merge_before, "3.0.0", "ordinary-merge", [
            unbind("public_legacy", split_ids["value_43"]), unbind("public_modern", split_ids["value_44"]),
            *value(mcp, 45), *bound("joined", "public_joined", mcp.local("value_45")),
        ])
        merge_commit, merge_status = ordinary.publish(client, merge)
        opened = client.call("open_workspace", {"snapshot_id": initial["snapshot_id"]})
        move_attempt = mcp.apply_request(opened["workspace_id"], opened["revision"], "foreign-package-move", [
            {"op": "set_version", "version": "1.2.0", "expected_version": initial["version"]},
            unbind("public_a", add), *bound("elsewhere", "other.a", add),
        ])
        rejected_move = client.call("apply_change_set", move_attempt, succeeds=False)
        assert rejected_move["code"] == "ValidationFailed"
        assert rejected_move["message"] == "export must belong to the package namespace"
        move = extend(ordinary, client, initial, "1.2.0", "ordinary-in-package-relabel", [
            unbind("public_a", add), *bound("elsewhere", "other_a", add),
        ])
        move_commit, move_status = ordinary.publish(client, move)
        old = [ids["main"]]
        pair = [merge_base["identities"][f"caller_{number}"] for number in (43, 44)]
        published = {
            "initial": (initial, initial_status, old), "duplicate": (duplicate_commit, duplicate_status, old),
            "split": (split_commit, split_status, old), "merge_before": (merge_before, merge_before_status, pair),
            "merge": (merge_commit, merge_status, pair), "move": (move_commit, move_status, old),
        }
        observations = {name: inspect(client, commit, caller_ids)
                        for name, (commit, _, caller_ids) in published.items()}
        failures = {
            "split": [refuse(ordinary, client, split_commit, f"split-retarget-{n}", n,
                             ids["main"], ids["public"], split_ids[f"value_{n}"], ids["contract"])
                      for n in (43, 44)],
            "merge": [refuse(ordinary, client, merge_commit, f"merge-retarget-{n}", n,
                             merge_base["identities"][f"caller_{n}"], merge_base["identities"][f"probe_{n}"],
                             merge["identities"]["value_45"], split_ids[f"contract_{n}"]) for n in (43, 44)],
        }
        assert observations == {name: inspect(client, commit, caller_ids)
                                for name, (commit, _, caller_ids) in published.items()}
        return published, observations, failures, rejected_move, sorted(tools["commit_workspace"]["properties"])


def track(fixture, scratch, published, projections):
    """Create eight genuine parent-and-target Git trees containing complete exports."""
    histories = {}
    for label, pair in PAIRS.items():
        repo = scratch / label
        repo.mkdir()
        fixture.git(repo, "init", "--quiet", "-b", "main", "--object-format=sha1")
        latest = None
        rows = []
        for state in pair:
            commit, verified, _ = published[state]
            path = Path(commit["package_path"])
            observation = projections[state]
            payload = repo / fixture.PAYLOAD
            if payload.exists():
                rmtree(payload)
            copytree(path, payload)
            (repo / fixture.MAPPING).write_text(json.dumps(observation, indent=2, sort_keys=True) + "\n")
            written = fixture.inventory(payload)
            assert written == fixture.inventory(path), (label, state, "copy/source")
            # Rebuild the disposable index, including files replaced by copytree.
            fixture.git(repo, "read-tree", "--empty")
            git_record = fixture.commit(repo, state)
            assert written == fixture.inventory(payload), (label, state, "committed checkout")
            assert written == fixture.inventory(path), (label, state, "source after commit")
            for filename, fingerprint in written.items():
                committed = fixture.git(repo, "show", f"{git_record['commit']}:{fixture.PAYLOAD}/{filename}")
                assert sha256(committed).hexdigest() == fingerprint["sha256"], (label, state, filename,
                    fixture.git(repo, "ls-files", "--stage", f"{fixture.PAYLOAD}/{filename}"))
            if latest is not None:
                assert fixture.git_text(repo, "rev-parse", f"{git_record['commit']}^") == latest
            latest = git_record["commit"]
            rows.append({"generation": git_record, "verified": verified, "mapping": observation,
                         "files": written})
        histories[label] = rows
    return histories


def recover(fixture, ordinary, server, scratch, histories):
    """Cold-import every selected Git tree, one clean consumer at a time."""
    for label, rows in histories.items():
        for row in rows:
            with TemporaryDirectory(prefix="consumer-", dir=scratch) as directory:
                fresh = Path(directory)
                clone = fresh / "clone"
                fixture.git(scratch, "clone", "--quiet", "--no-local", str(scratch / label), str(clone))
                payload = fixture.verify_tree(clone, row["generation"])
                assert payload == row["files"], (label, row["generation"]["name"],
                                                      sorted(set(payload) ^ set(row["files"])),
                                                      sorted(name for name in payload.keys() & row["files"].keys()
                                                             if payload[name] != row["files"][name]))
                mapping = json.loads((clone / fixture.MAPPING).read_text())
                assert mapping == row["mapping"]
                catalog = fresh / "catalog"
                try:
                    with ordinary.mcp.server(server, catalog) as client:
                        package = client.call("import_package", {"path": str(clone / fixture.PAYLOAD)})
                        assert package["verification_status"] == "unchecked"
                        observation = inspect(client, package | {"package_path": str(clone / fixture.PAYLOAD)},
                                              mapping["callers"])
                        assert observation == mapping
                        row["recovered"] = observation
                        row["import_status"] = package["verification_status"]
                finally:
                    ordinary.mcp.stop_suite_daemon(catalog)
        before, after = rows
        assert before["mapping"] != after["recovered"] and after["mapping"] != before["recovered"]
        assert before["recovered"]["callers"] == after["recovered"]["callers"]
        for name, row in zip(PAIRS[label], rows, strict=True):
            assert {address: item["canonicalBody"] for address, item in row["recovered"]["selected"].items()} == {
                address: f"{{ return {number}; }}" for address, number in SELECTIONS[name].items()}
    return histories


def main():
    """Publish the exact artifacts and recover both sides of every selected history."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--candidate-replay", type=Path, required=True)
    args = parser.parse_args()
    server = args.server.resolve()
    fixture, ordinary, sources, archive = pinned_inputs(args.checkout.resolve(), server, args.candidate_replay)
    with TemporaryDirectory(prefix="llmlang-four-histories-") as folder:
        scratch = Path(folder)
        try:
            with TemporaryDirectory(prefix="producer-", dir=scratch) as directory:
                catalog = Path(directory) / "author"
                try:
                    published, projections, failures, rejected_move, schema = author(ordinary, server, catalog)
                    histories = track(fixture, scratch, published, projections)
                finally:
                    ordinary.mcp.stop_suite_daemon(catalog)
            assert not catalog.exists()
            recover(fixture, ordinary, server, scratch, histories)
        finally:
            ordinary.mcp.shutdown_suite_daemons()
    print(json.dumps({"experiment": "ORDINARY-STRUCTURAL-HISTORIES-01", "baseline": BASELINE,
                      "sources_sha256": sources, "archive": archive, "histories": histories,
                      "verification_refusals": failures, "foreign_namespace_refusal": rejected_move,
                      "commit_workspace_fields": schema,
                      "producer_removed": True, "server": fixture.fingerprint(server),
                      "git": fixture.git_text(args.checkout.resolve(), "--version"), "python": sys.version.split()[0],
                      "python_seed": os.environ.get("PYTHONHASHSEED")}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

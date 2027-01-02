"""Check the separate ordinary package and Git boundaries on three RT-24 projections."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
import mcp_e2e as mcp


PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["source_commit"]
DIMENSIONS = {"repository", "worktree", "mapping", "generation", "expected_parent", "reference", "git_tree"}
OLD_RECEIPT = "research/toolchain-and-collaboration/RT-24/SNAPSHOT-MAPPING-RECOVERY-01/evidence.json"


def digest(data):
    """Identify exact serialized bytes."""
    return hashlib.sha256(data).hexdigest()


def git(root, *args, env=None):
    """Invoke a scoped Git command and return its stdout bytes."""
    return subprocess.check_output(["git", "-C", str(root), *args], env=env)


def apply(client, workspace, label, operations):
    """Apply edits against the exact workspace revision returned by MCP."""
    request = mcp.apply_request(workspace["workspace_id"], workspace["revision"], label, operations)
    return client.call("apply_change_set", request)


def publish(client, workspace):
    """Use the ordinary verification and workspace-commit gates."""
    review = client.call("verify_workspace", mcp.scope(workspace))["report"]
    assert review["ok"], review
    committed = client.call("commit_workspace", mcp.scope(workspace))
    return committed, review["report"]["status"]


def observe_package(client, commit, caller, provider_interface):
    """Cross-check public SPG inspection against independently parsed export rows."""
    snapshot = commit["snapshot_id"]
    path = Path(commit["package_path"])
    graph = client.call("inspect_spg", {"snapshot_id": snapshot, "table": "functions"})
    edge, = [edge for edge in graph["call_graph"]["edges"] if edge["caller"] == caller]
    functions = json.loads((path / "functions.json").read_text())
    indexed = {function["implHash"]: function for function in functions}
    assert graph["tables"]["functions"] == indexed
    caller_body = indexed[caller]["canonicalBody"]
    assert edge["callee"] in caller_body and edge["required_contract_hash"] in caller_body, caller_body
    bindings = json.loads((path / "bindings.json").read_text())
    selected, = [row["implHash"] for row in bindings if row["interfaceHash"] == provider_interface]
    runs = json.loads((path / "verification_runs.json").read_text())
    return {
        "snapshot": snapshot, "version": commit["version"],
        "export_files": {file.name: digest(file.read_bytes()) for file in sorted(path.glob("*.json"))},
        "verification_runs": sorted(
            ({"id": row["runId"], "checked_at": row["checkedAt"], "obligation": row["obligationHash"],
              "remaining_record_sha256": digest(json.dumps({key: value for key, value in row.items()
                                                            if key not in {"runId", "checkedAt"}},
                                                           sort_keys=True).encode())} for row in runs),
            key=lambda row: (row["obligation"], row["remaining_record_sha256"], row["id"]),
        ),
        "selected": selected, "selected_body": indexed[selected]["canonicalBody"],
        "caller_body": caller_body, "edge": edge,
    }


def write_packages(server, root):
    """Author and publish two package versions, retaining the caller pinned to 42."""
    with mcp.server(server, root / "author") as client:
        tools = {tool["name"]: tool["inputSchema"] for tool in client.request("tools/list")["tools"]}
        assert set(PROTOCOL["public_tools"]) - {"tools/list"} <= tools.keys()
        workspace_keys = tools["commit_workspace"]["properties"]
        assert DIMENSIONS.isdisjoint(workspace_keys)
        assert not any(word in name for word in ("worktree", "mapping", "synchronized_commit") for name in tools)
        raw = mcp.create(client, "mapping_fixture")
        base = apply(client, raw, "base", mcp.first_operations() + [
            {"op": "put_contract", "id": "display", "rules": []},
            {"op": "put_interface", "id": "provider", "name": "provider", "public_contract": mcp.local("display")},
            {"op": "bind", "interface": mcp.local("provider"), "implementation": mcp.local("add"),
             "expected_implementation": None},
        ])
        ids = base["identities"]
        first, first_status = publish(client, base)
        reopened = client.call("open_workspace", {"snapshot_id": first["snapshot_id"]})
        different = apply(client, reopened, "select-alternate", [
            {"op": "set_version", "version": "2.0.0", "expected_version": "1.0.0"},
            mcp.contract("other", 43),
            mcp.implementation("alternate", mcp.constant(43), mcp.local("other")),
            {"op": "bind", "interface": ids["provider"], "implementation": mcp.local("alternate"),
             "expected_implementation": ids["add"]},
        ])
        second, second_status = publish(client, different)
        one = observe_package(client, first, ids["main"], ids["provider"])
        two = observe_package(client, second, ids["main"], ids["provider"])
        assert one["snapshot"] != two["snapshot"]
        assert one["selected"] == ids["add"] and two["selected"] == different["identities"]["alternate"]
        assert one["selected"] != two["selected"]
        assert [one["selected_body"], two["selected_body"]] == ["{ return 42; }", "{ return 43; }"]
        assert one["edge"] == two["edge"] == {
            "caller": ids["main"], "callee": ids["add"], "required_contract_hash": ids["contract"],
        }
        assert one["caller_body"] == two["caller_body"]
        control = client.call("open_workspace", {"snapshot_id": second["snapshot_id"]})
        retarget = apply(client, control, "retarget-exact-caller", [
            {"op": "set_version", "version": "3.0.0", "expected_version": "2.0.0"},
            mcp.implementation("retargeted", mcp.call_expression(two["selected"], ids["contract"]), ids["contract"]),
            {"op": "bind", "interface": ids["public"], "implementation": mcp.local("retargeted"),
             "expected_implementation": ids["main"]},
            {"op": "set_entry_point", "implementation": mcp.local("retargeted"),
             "expected_implementation": ids["main"]},
        ])
        rejected = client.call("commit_workspace", mcp.scope(retarget), succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        failures = rejected["verification"]["failures"]
        assert failures, rejected
        assert observe_package(client, first, ids["main"], ids["provider"]) == one
        assert observe_package(client, second, ids["main"], ids["provider"]) == two
        return (first, second), {
            "tools": sorted(tools), "commit_workspace_properties": sorted(workspace_keys),
            "versions": [one, two], "verify_workspace_status": [first_status, second_status],
            "caller_rewrite_required_for_preservation": False,
            "incompatible_retarget": {
                "attempted_caller": retarget["identities"]["retargeted"],
                "attempted_callee": two["selected"], "required_contract": ids["contract"],
                "code": rejected["code"], "failure_kinds": sorted({failure["kind"] for failure in failures}),
            },
        }, ids["provider"]


def git_histories(root, package_observations):
    """Write, rename, remove, and recreate an ordinary external tracked alias."""
    repo = root / "repo"
    repo.mkdir()
    env = {**os.environ, "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
           "GIT_AUTHOR_NAME": "RT-24 replay", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
           "GIT_COMMITTER_NAME": "RT-24 replay", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
           "GIT_AUTHOR_DATE": "2000-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2000-01-01T00:00:00Z"}
    git(repo, "init", "-q", "-b", "main", "--object-format=sha1", env=env)
    before, after = package_observations
    fixture = {"alias": "entry_a", "snapshot": before["snapshot"],
               "provider": before["selected"], "caller": before["edge"]}
    path = "fixture-mapping.json"
    file = repo / path

    def encode(value):
        return (json.dumps(value, sort_keys=True) + "\n").encode()

    def commit(label):
        git(repo, "add", "-A", env=env)
        git(repo, "-c", "commit.gpgsign=false", "commit", "-qm", label, env=env)
        return {
            "commit": git(repo, "rev-parse", "HEAD", env=env).decode().strip(),
            "tree": git(repo, "rev-parse", "HEAD^{tree}", env=env).decode().strip(),
        }

    original = encode(fixture)
    file.write_bytes(original)
    initial = commit("original")
    renamed_fixture = {**fixture, "alias": "entry_b"}
    file.write_bytes(encode(renamed_fixture))
    changed = file.read_bytes()
    blob = git(repo, "show", f"{initial['commit']}:{path}", env=env)
    dirty = git(repo, "status", "--porcelain=v1", env=env).decode().rstrip("\n")
    assert blob == original and changed != blob and dirty == " M fixture-mapping.json"
    assert json.loads(changed)["snapshot"] == fixture["snapshot"]
    assert json.loads(changed)["caller"] == fixture["caller"]
    renamed = commit("external alias rename")
    assert renamed["tree"] != initial["tree"]
    file.unlink()
    deleted = commit("remove alias occurrence")
    file.write_bytes(changed)
    recreated = commit("recreate same alias bytes")
    assert recreated["tree"] == renamed["tree"] and recreated["commit"] != renamed["commit"]
    assert deleted["tree"] != recreated["tree"]
    assert renamed_fixture["snapshot"] != after["snapshot"]
    assert renamed_fixture["provider"] != after["selected"]

    clone = root / "fresh-clone"
    git(root, "clone", "--quiet", "--no-hardlinks", str(repo), str(clone), env=env)
    assert (clone / path).read_bytes() == changed
    assert git(clone, "rev-parse", "HEAD", env=env).decode().strip() == recreated["commit"]
    return {
        "source_alias": fixture, "renamed_alias": renamed_fixture,
        "initial": initial, "renamed": renamed, "deleted": deleted, "recreated": recreated,
        "exact_original_blob_sha256": digest(blob), "changed_blob_sha256": digest(changed),
        "worktree_status_before_rename_commit": dirty,
        "old_blob_equals_changed_worktree": blob == changed,
        "stale_alias_snapshot_equals_changed_package": renamed_fixture["snapshot"] == after["snapshot"],
        "fresh_clone_reconstructed_final_bytes": True,
    }


def recover_packages(server, root, published, observed, interface):
    """Import published packages into a fresh catalog and recheck exact graph bindings."""
    with mcp.server(server, root / "fresh-catalog") as client:
        recovered = []
        for artifact, expect in zip(published, observed, strict=True):
            restored = client.call("import_package", {"path": artifact["package_path"]})
            fresh = observe_package(client, {**artifact, **restored}, expect["edge"]["caller"], interface)
            assert fresh == expect, (fresh, expect)
            recovered.append(fresh["snapshot"])
        return recovered


def compare_archive():
    """Read immutable archived scheme relations and count recovery records separately."""
    raw = git(ROOT, "show", f"{PIN}:{OLD_RECEIPT}")
    prior = json.loads(raw)
    projection = {}
    for history in PROTOCOL["cohort"]:
        schemes = prior["recovery_cases"][history]
        assert set(schemes) == {"explicit_lineage", "scoped_slot", "stable_entity"}
        projection[history] = {}
        for scheme, case in schemes.items():
            mapping = case["mapping"]
            caller, = mapping["callers"]
            assert caller["preserved_pin"] == caller["old_pin"]
            assert caller["selected_caller_hash"] == caller["old_caller_hash"]
            assert set(case["exits"]) == {"partial_export", "prepared", "published", "finalized"}
            projection[history][scheme] = {
                "old_snapshot": mapping["before"]["snapshot"], "new_snapshot": mapping["candidate"]["snapshot"],
                "old_pin": caller["old_pin"], "retarget_proposal": caller["retarget_proposal"],
                "mapping_revision": mapping["mapping_revision"],
                "recorded_exits": sorted(case["exits"]),
            }
    return {"source_sha256": digest(raw), "projections": projection,
            "archive_only_recovery_cut_count": sum(len(s["exits"]) for h in prior["recovery_cases"].values()
                                                  for s in h.values())}


def main():
    """Execute pinned package and Git observations and emit a deterministic receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    options = parser.parse_args()
    with options.server.open("rb") as executable:
        checksum = hashlib.file_digest(executable, "sha256").hexdigest()
    assert checksum == PROTOCOL["prepared_server_sha256"], checksum
    reviewed_paths = ("draft/src", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    assert not git(ROOT, "diff", "--name-only", PROTOCOL["prepared_server_source_commit"], PIN,
                   "--", *reviewed_paths)
    with tempfile.TemporaryDirectory(prefix="ordinary-mapping-") as scratch:
        root = Path(scratch)
        try:
            packages, observed, interface = write_packages(options.server.resolve(), root)
            histories = git_histories(root, observed["versions"])
            recovered = recover_packages(options.server.resolve(), root, packages, observed["versions"], interface)
        finally:
            mcp.shutdown_suite_daemons()
    receipt = {
        "registry_study_id": PROTOCOL["registry_study_id"], "criterion": PROTOCOL["criterion"],
        "source_commit": PIN, "server_source_commit": PROTOCOL["prepared_server_source_commit"],
        "server_sha256": checksum, "python": sys.version.split()[0], "git": git(ROOT, "--version").decode().strip(),
        "archive": compare_archive(), "ordinary_toolchain": observed, "ordinary_git": histories,
        "fresh_catalog_snapshot_ids": recovered, "native_combined_interruption_recovery_observations": 0,
    }
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

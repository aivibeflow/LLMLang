"""Observe exact ordinary portable dependency lifecycle and separate retained policies."""

import argparse
import importlib.util
import json
import os
from hashlib import sha256
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASE = "489f4f227125481d5ae194185a82c8ef04a6b109"
RT = Path("research/formal-verification/RT-32")
PORTABLE = RT / "PORTABLE-PROVIDER-CLOSURE-01"
POLICIES = RT / "CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01"


def source_pins(checkout):
    """Read the study record at BASE and require unchanged executable and policy inputs."""
    names = [PORTABLE / item for item in ("check.py", "protocol.json", "bodies.json", "conditional-caller.bpl",
                                         "replay-37.json", "replay-91.json")]
    names.extend(POLICIES / item for item in ("check.py", "cases.json", "Fixture.lean", "WrongBinding.lean",
                                             "evidence.json"))
    names.extend(Path(item) for item in ("draft/src/server/main.rs", "draft/src/server/lib.rs",
                                         "draft/src/server/provider_admission.rs", "draft/src/server/verification_runs.rs",
                                         "draft/adr/082-native-verification-ir-and-vcg.md",
                                         "draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md"))
    registry = Path("research/research-management/registry/stage-2.json")
    pins = {}
    for path in [*names, registry]:
        exact = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
        if path != registry and (checkout / path).read_bytes() != exact:
            raise ValueError(f"replay input differs from {BASE}: {path}")
        pins[str(path)] = sha256(exact).hexdigest()
    return pins


def inputs(checkout, server, policy_replay):
    """Pin primary ordinary inputs and the independent historical policy result."""
    pins = source_pins(checkout)
    model = policy_replay.read_bytes()
    assert sha256(model).hexdigest() == pins[str(POLICIES / "evidence.json")]
    spec = importlib.util.spec_from_file_location("portable_provider", checkout / PORTABLE / "check.py")
    prior = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(prior)
    sources, targets = prior.pinned(checkout, server)
    return prior, pins | sources, targets, json.loads(model)


def import_exact(client, artifact):
    """Install a genuinely ordinarily published package by exact snapshot."""
    reply = client.call("import_package", {"path": str(artifact["path"])})
    assert reply["snapshot_id"] == artifact["snapshot"] and reply["verification_status"] == "unchecked"
    return reply


def snapshot_refusal(client, snapshot):
    """Confirm that an unsuccessful import did not introduce an alternate snapshot."""
    reply = client.call("inspect_spg", {"snapshot_id": snapshot, "table": "functions"}, succeeds=False)
    assert reply["code"] == "MissingReference"
    return reply["code"]


def attachment(prior, client, workspace, target):
    """Read the active exact dependency and ordinary caller rows."""
    observed = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    assert observed["revision"] == workspace["revision"]
    assert observed["manifest"]["dependencies"] == {prior.PROVIDER: target}
    view = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "table": "functions"})
    caller, = view["tables"]["functions"].values()
    return {"revision": observed["revision"], "version": observed["version"], "dependency": target,
            "body": caller["canonicalBody"], "implementation": caller["implHash"],
            "provided_contract": caller["providedContractHash"]}


def current_preview(mcp, prior, client, workspace, supports):
    """Record local, transitive and current exact ordinary proof evidence separately."""
    scope = mcp.scope(workspace)
    reply = client.call("verify_workspace", scope, succeeds=supports)
    details = reply if supports else reply["verification"]
    report = details["report"]["report"]
    check, = report["checks"]
    assert check["body"] == check["refinement"] == "verified"
    if supports:
        assert report["status"] == report["scalar_status"] == "VERIFIED"
        expect = prior.inspect_run_rows(mcp, client, workspace, details["run_ids"])
        context = [{"kind": row["kind"], "contextHash": row["verification_context_hash"],
                    "obligationHash": row["obligation_hash"]} for row in expect]
        local, closure = report["scalar_status"], report["status"]
    else:
        assert report["status"] == "REJECTED" and report["conditional_status"] == "VERIFIED"
        assert reply["code"] == "UnsupportedProfile" and not details.get("run_ids")
        context = []
        local, closure = report["conditional_status"], reply["code"]
    return {"local": local, "closure": closure, "query_sha256": report["boogie_source_sha256"],
            "roles": {name: check[name] for name in ("body", "refinement")},
            "admitted_context": context}


def repin(mcp, prior, client, workspace, before, after, accepted):
    """Request an ordinary immutable dependency binding update."""
    operations = [{"op": "pin_dependency", "name": prior.PROVIDER, "version": after, "expected_version": before}]
    request = mcp.apply_request(workspace["workspace_id"], workspace["revision"], f"pin-{before}-{after}", operations)
    return client.call("apply_change_set", request, succeeds=accepted)


def history(prior, mcp, path):
    """Independently identify every retained ordinary published package member."""
    return {"files": {str(file.relative_to(path)): prior.digest(file)
                      for file in sorted(path.rglob("*")) if file.is_file()},
            "runs": [{"run": run["runId"], "role": target["kind"], "status": run["status"],
                      "obligation": run["obligationHash"]}
                     for run, target in mcp.published_verification_runs(path)]}


def ordinary(mcp, prior, server, scratch, targets):
    """Observe ordinary controls in one consumer generation stream."""
    with mcp.server(server, scratch / "providers") as client:
        providers = prior.providers(mcp, client)
    mcp.stop_suite_daemon(scratch / "providers")
    with patch.dict(prior.PROTOCOL, {"cases": [{"version": "1", "variant": "equal_result_through_local_leaf"}]}):
        with mcp.server(server, scratch / "conflicting-producer") as client:
            conflict = prior.providers(mcp, client)["1"]
        mcp.stop_suite_daemon(scratch / "conflicting-producer")
    assert conflict["snapshot"] != providers["1"]["snapshot"]
    providers["conflicting_1"] = conflict
    selections = {version: prior.projection(artifact, targets) for version, artifact in providers.items()}
    assert len({row["required_contract"] for row in selections.values()}) == 1
    expected_path = scratch / "consumer"
    with mcp.server(server, scratch / "conflict-clean-catalog") as clean:
        admissible = prior.consumer(mcp, clean, scratch / "conflict-clean-catalog", conflict, "1", False)
    mcp.stop_suite_daemon(scratch / "conflict-clean-catalog")
    with mcp.server(server, expected_path) as client:
        declarations = {tool["name"]: tool["inputSchema"] for tool in client.request("tools/list")["tools"]}
        names = ("verify_workspace", "commit_workspace", "import_package", "apply_change_set")
        assert set(declarations["verify_workspace"]["properties"]) == {"workspace_id", "expected_revision", "run_process_cases"}
        assert declarations["verify_workspace"] == declarations["commit_workspace"]
        assert set(declarations["import_package"]["properties"]) == {"path"}
        assert not any(any(term in name for term in ("revocation", "issuer", "admit_proof", "publication_policy"))
                       for name in declarations)
        original = prior.consumer(mcp, client, expected_path, providers["1"], "1", True)
        original_path = expected_path / "packages/portable_closure_consumer/1"
        old_history = history(prior, mcp, original_path)
        assert len(old_history["runs"]) == 4
        reopened = client.call("open_workspace", {"snapshot_id": original["snapshot"]})
        first = prior.apply(mcp, client, reopened, "new-consumer-version", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
        ])
        first["identities"] = {"probe": original["caller"]}
        before_scope = attachment(prior, client, first, "1")
        before = current_preview(mcp, prior, client, first, True)
        old = mcp.scope(first)
        missing = repin(mcp, prior, client, first, "1", "2", False)
        assert missing["code"] == "MissingDependency" and attachment(prior, client, first, "1") == before_scope
        refused_import = client.call("import_package", {"path": str(conflict["path"])}, succeeds=False)
        assert refused_import["code"] == "Conflict"
        ignored = snapshot_refusal(client, conflict["snapshot"])
        assert attachment(prior, client, first, "1") == before_scope
        after_rejected_controls = current_preview(mcp, prior, client, first, True)
        assert before == after_rejected_controls

        import_exact(client, providers["2"])
        second = repin(mcp, prior, client, first, "1", "2", True)
        second["identities"] = first["identities"]
        delegated_scope = attachment(prior, client, second, "2")
        stale = {tool: client.call(tool, old, succeeds=False) for tool in ("verify_workspace", "commit_workspace")}
        assert {fault["code"] for fault in stale.values()} == {"StaleRevision"}
        delegated = current_preview(mcp, prior, client, second, False)
        refusal = client.call("commit_workspace", mcp.scope(second), succeeds=False)
        assert refusal["code"] == "UnsupportedProfile"
        assert "snapshot_id" not in refusal and not (original_path.parent / "2").exists()
        retained = history(prior, mcp, original_path)
        assert retained == old_history

        import_exact(client, providers["3"])
        third = repin(mcp, prior, client, second, "2", "3", True)
        third["identities"] = first["identities"]
        restored_scope = attachment(prior, client, third, "3")
        restored = current_preview(mcp, prior, client, third, True)
        assert restored["admitted_context"] != before["admitted_context"]
        latest = client.call("commit_workspace", mcp.scope(third))
        assert latest["version"] == "2" and latest["snapshot_id"] != original["snapshot"]
        current_history = history(prior, mcp, original_path.parent / "2")
        assert current_history["files"] != old_history["files"]
        assert history(prior, mcp, original_path) == old_history
        exact_caller = client.call("inspect_spg", {"snapshot_id": original["snapshot"], "table": "functions"})
        assert exact_caller["tables"]["functions"][original["caller"]]["canonicalBody"] == before_scope["body"]
    phase = {"1": {"binding": before_scope, **before, "publication": "prior-version-published"},
             "2": {"binding": delegated_scope, **delegated, "publication": refusal["code"]},
             "3": {"binding": restored_scope, **restored, "publication": "published"}}
    assert len({item["binding"]["implementation"] for item in phase.values()}) == 1
    assert len({item["query_sha256"] for item in phase.values()}) == 1
    return {"phase": phase, "missing": {"stage": "apply_change_set", **missing},
            "conflicting": {"stage": "import_package", "refusal": refused_import, "lookup": ignored,
                            "separate_catalog_consumer": admissible},
            "stale_revision": stale, "provider_selections": selections, "schema_tool_names": sorted(declarations),
            "public_schema_fields": {name: sorted(declarations[name]["properties"]) for name in names},
            "old_published": {"snapshot": original["snapshot"], "history": old_history, "unchanged": True},
            "new_published": {"snapshot": latest["snapshot_id"], "history": current_history}}


def main():
    """Replay local ordinary lifecycle controls and the original candidate policies."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--policy-replay", type=Path, required=True)
    args = parser.parse_args()
    root, server = args.checkout.resolve(), args.server.resolve()
    prior, pins, targets, model = inputs(root, server, args.policy_replay)
    import mcp_e2e as mcp

    boogie = Path(os.environ["BOOGIE"]).resolve()
    z3 = Path(os.environ["Z3"]).resolve()
    with TemporaryDirectory(prefix="llmlang-ordinary-premise-") as folder:
        scratch = Path(folder)
        options = {"BOOGIE": str(root / prior.CAPTURE), "LLMLANG_REAL_BOOGIE": str(boogie),
                   "LLMLANG_BPL_CAPTURE": folder}
        try:
            with patch.dict(os.environ, options):
                outcome = ordinary(mcp, prior, server, scratch, targets)
        finally:
            mcp.shutdown_suite_daemons()
        query, = {row["query_sha256"] for row in outcome["phase"].values()}
        query_path = scratch / f"{query}.bpl"
        assert query_path.read_bytes() == (root / PORTABLE / "conditional-caller.bpl").read_bytes()
        replay = subprocess.check_output([boogie, "/proverOpt:SOLVER=z3", f"/proverOpt:PROVER_PATH={z3}",
                                         "/trace", query_path], text=True)
        assert re.search(r"finished with 2 verified, 0 errors", replay)
    print(json.dumps({"experiment": "ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01", "baseline": BASE,
                      "sources_sha256": pins, "python_seed": os.environ.get("PYTHONHASHSEED"),
                      "tools": {"server": prior.digest(server), "boogie": prior.digest(boogie), "z3": prior.digest(z3)},
                      "ordinary": outcome, "detached_local_query": {"verified": 2, "sha256": query},
                      "candidate_policy_rows": model["independent_policy_observations"]}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

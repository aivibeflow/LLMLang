"""Prove a record invariant, replay its real Alethe, and publish its certificate."""

import argparse
import base64
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from alethe_unit import publication
from mcp_e2e import (
    apply_request, local, published_verification_runs, scope, server,
    shutdown_suite_daemons, stop_suite_daemon,
)
from state_mutation_target import binary, field


def author(client, name, kind):
    record = f"{name}.Account"
    draft = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    return client.call("apply_change_set", apply_request(draft["workspace_id"], draft["revision"], "author", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_state_contract", "id": "nonnegative", "kind": "structure",
         "state_signature": {"roles": [{"name": "self",
             "shape": {"fields": [{"path": ["balance"], "type": kind}]}}]},
         "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                    "predicate": binary("ge", field("balance"), {"op": "int", "value": 0})}]},
        {"op": "put_structure", "id": "account", "name": record, "parents": [],
         "fields": [{"name": "balance", "type": kind}], "copy_policy": "copyable",
         "contract_hash": local("nonnegative")},
        {"op": "bind_structure", "name": record, "structure": local("account"), "expected_structure": None},
        {"op": "put_function", "id": "make", "signature": f"(amount: {kind}) -> Structure<{record}>",
         "canonical_body": f"{{ record::{name}::Account {{ balance: amount }} }}",
         "provided_contract": local("plain")},
        {"op": "put_interface", "id": "make_api", "name": "make", "public_contract": local("plain")},
        {"op": "bind", "interface": local("make_api"), "implementation": local("make"),
         "expected_implementation": None},
    ]))


def check(client, workspace):
    reply = client.call("verify_workspace", scope(workspace))["report"]
    proof, = reply["report"]["state_construction_checks"]
    return reply["ok"], proof


def test(executable, root):
    state = root / "state"
    with server(executable, state, state_store="json") as client:
        positive = author(client, "certificate_unsigned", "U64")
        before_proof = (state / "state.json").read_text()
        ok, fresh = check(client, positive)
        assert ok and fresh["certificate_evidence"]["source"] == "generated", fresh
        assert fresh["solver_check"] is True
        original = fresh["checked_certificate"]
        assert original["format"] == "alethe/carcara-qf-lia-v1"
        payload = base64.b64decode(original["payload"], validate=True)
        assert 0 < len(payload) < 10_000
        key = fresh["certificate_evidence"]["query_digest"]
        cached = state / "proof-cache" / "certificates" / key
        assert cached.read_bytes() == payload
        cached.unlink()

        ok, replay = check(client, positive)
        assert ok and replay["certificate_evidence"]["source"] == "replayed", replay
        assert replay["checked_certificate"] == original
        assert replay["verification_run_reuse"]["source"] == "local"
        assert replay["solver_check"] is False

        committed = client.call("commit_workspace", scope(positive))
        expected = {"local_rows": 1, "package_rows": 0, "certificates_rechecked": 1,
                    "solver_checks_avoided": 1, "package_solver_checks_avoided": 0}
        assert {k: committed["cache_stats"]["verification_runs"][k] for k in expected} == expected
        published = [(run, obligation) for run, obligation in published_verification_runs(committed["package_path"])
                     if obligation["kind"] == "structure_contract_check"]
        (run, obligation), = published
        assert run["status"] == "VERIFIED" and run["certificate"] == original
        assert replay["verification_run_reuse"]["run_id"] == run["runId"]
        assert obligation["callerImplHash"] == positive["identities"]["make"]
        # Independent, stricter regression profile for the authored U64 identity.
        # Keep the existing Carcara replays and signed-range controls mandatory.
        manifest = json.loads((Path(committed["package_path"]) / "manifest.json").read_bytes())
        refs = publication(manifest, positive["identities"], fresh, run, obligation, (64,), 0)
        print(json.dumps({"manifest": manifest, "identities": positive["identities"],
                          "fresh": fresh, "run": run, "obligation": obligation,
                          "resolution": refs}, sort_keys=True), flush=True)

        # Change the state input range from U64 to I64. Derivation must use the
        # current signed range, which can violate the nonnegative invariant.
        negative = author(client, "certificate_signed", "I64")
        ok, rejected = check(client, negative)
        assert not ok and rejected["status"] == "REJECTED" and rejected["solver_check"] is True
        assert rejected["certificate_query_digest"] != key

    # Even with a matching history index, a certificate depending on the old
    # range is inapplicable. Use a fresh daemon so no local receipt can help.
    stop_suite_daemon(state)
    seed = json.loads((state / "state.json").read_text())
    work = seed["workspaces"][negative["workspace_id"]]["program"]
    obligations = work["tables"]["verification_obligations"]
    wrong_range, = (row for row in work["tables"]["verification_runs"].values()
                    if obligations[row["obligation_hash"]]["kind"] == "structure_contract_check")
    wrong_range.update(status="VERIFIED", certificate=original)
    seeded = root / "wrong-range"
    seeded.mkdir(mode=0o700)
    (seeded / "state.json").write_text(json.dumps(seed))
    with server(executable, seeded, state_store="json") as client:
        failure = client.call("commit_workspace", scope(negative), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        proof, = failure["verification"]["report"]["report"]["state_construction_checks"]
        assert proof["status"] == "REJECTED" and proof["solver_check"] is True
        assert "verification_run_reuse" not in proof

    # A locally replayed proof can become a local run even when the ordinary
    # artifact cache is the only evidence present before the first request.
    replay_state = root / "local-artifact"
    replay_state.mkdir(mode=0o700)
    (replay_state / "state.json").write_text(before_proof)
    replayed_file = replay_state / "proof-cache" / "certificates" / key
    replayed_file.parent.mkdir(parents=True)
    replayed_file.write_bytes(payload)
    with server(executable, replay_state, state_store="json") as client:
        ok, replay = check(client, positive)
        assert ok and replay["certificate_evidence"]["source"] == "replayed"
        assert "verification_run_reuse" not in replay
        replayed_file.unlink()
        ok, replay = check(client, positive)
        assert ok and replay["verification_run_reuse"]["source"] == "local"

    missing_producer = str(root / "missing-cvc5")
    for name, checker in (("imported", os.environ.get("LLMLANG_CERTIFICATE_CARCARA", "carcara")),
                          ("incorrect-checker", "false")):
        # Replaying an existing certificate needs the checker only.
        with patch.dict(os.environ, LLMLANG_CERTIFICATE_CVC5=missing_producer, LLMLANG_CERTIFICATE_CARCARA=checker):
            with server(executable, root / name) as client:
                imported = client.call("import_package", {"path": committed["package_path"]})
                workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
                ok, proof = check(client, workspace)
                assert ok, proof
                if name == "imported":
                    assert proof["solver_check"] is False and proof["checked_certificate"] == original
                    evidence = proof["verification_run_reuse"]
                    assert evidence["source"] == "package" and evidence["run_id"] == run["runId"], evidence
                else:
                    assert proof["solver_check"] is True and "verification_run_reuse" not in proof, proof


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        try:
            test(args.server.resolve(), Path(directory))
        finally:
            shutdown_suite_daemons()

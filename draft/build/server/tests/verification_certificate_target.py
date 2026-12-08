"""Prove a record invariant, replay its real Alethe, and publish its certificate."""

import argparse
import base64
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import apply_request, local, published_verification_runs, scope, server, shutdown_suite_daemons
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
    with server(executable, state) as client:
        positive = author(client, "certificate_unsigned", "U64")
        ok, fresh = check(client, positive)
        assert ok and fresh["certificate_evidence"]["source"] == "generated", fresh
        original = fresh["checked_certificate"]
        assert original["format"] == "alethe/carcara-qf-lia-v1"
        payload = base64.b64decode(original["payload"], validate=True)
        assert 0 < len(payload) < 10_000
        key = fresh["certificate_evidence"]["query_digest"]
        cached = state / "proof-cache" / "certificates" / key
        assert cached.read_bytes() == payload

        ok, replay = check(client, positive)
        assert ok and replay["certificate_evidence"]["source"] == "replayed"
        assert replay["checked_certificate"] == original

        # Substitute a valid certificate for a different exact query.
        other_query = root / "other.smt2"
        other_query.write_text("(set-logic QF_LIA)\n(declare-const x Int)\n(assert (= x 5))\n"
                               "(assert (not (= x 5)))\n(check-sat)\n(exit)\n")
        cvc5 = os.environ.get("LLMLANG_CERTIFICATE_CVC5", "cvc5")
        tool = subprocess.run([cvc5, "--produce-proofs", "--proof-format-mode=alethe",
                               "--proof-alethe-res-pivots", "--dump-proofs", str(other_query)],
                              check=True, capture_output=True, timeout=5)
        assert tool.stdout.startswith(b"unsat\n(\n") and tool.stdout.endswith(b")\n")
        cached.write_bytes(tool.stdout[len(b"unsat\n(\n"):-2])
        ok, repaired = check(client, positive)
        assert ok and repaired["certificate_evidence"]["source"] == "generated", repaired
        assert repaired["checked_certificate"] == original

        committed = client.call("commit_workspace", scope(positive))
        published = [(run, obligation) for run, obligation in published_verification_runs(committed["package_path"])
                     if obligation["kind"] == "structure_contract_check"]
        assert len(published) == 4, published
        assert all(run["status"] == "VERIFIED" and run["certificate"] == original
                   and obligation["callerImplHash"] == positive["identities"]["make"]
                   for run, obligation in published), published

        negative = author(client, "certificate_signed", "I64")
        ok, rejected = check(client, negative)
        assert not ok and rejected["status"] == "REJECTED" and "checked_certificate" not in rejected
        assert client.call("commit_workspace", scope(negative), succeeds=False)["code"] == "VerificationFailed"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        try:
            test(args.server.resolve(), Path(directory))
        finally:
            shutdown_suite_daemons()

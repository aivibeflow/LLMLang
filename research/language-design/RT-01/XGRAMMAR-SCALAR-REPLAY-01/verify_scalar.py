"""Run admitted scalar reply controls through the exact Toolchain publication path."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

BASELINE = "6c5241cd98c42f4d2e5cc346fae43f213aebecf6"


def validate(client, label, body, stale):
    """Compare the expected commit outcome after publishing an exact scalar edit."""
    workspace = client.call("create_package", {"name": label, "language_version": "2.5.8.1.1"})
    first = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                        "goal", [
                            {"op": "set_version", "version": "1", "expected_version": None},
                            {"op": "put_contract", "id": "goal",
                             "rules": [{"kind": "ensures", "predicate": "result == 42"}]},
                        ]))
    goal = first["identities"]["goal"]
    old_revision = workspace["revision"]
    revision = old_revision if stale else first["revision"]
    request = apply_request(workspace["workspace_id"], revision, label, [
        {"op": "put_function", "id": "answer", "signature": "() -> I64",
         "canonical_body": body, "provided_contract": goal},
        {"op": "put_interface", "id": "api", "name": "answer", "public_contract": goal},
        {"op": "bind", "interface": local("api"), "implementation": local("answer"),
         "expected_implementation": None},
    ])
    edit = client.call("apply_change_set", request, succeeds=not stale)
    if stale:
        assert edit["code"] == "StaleRevision", edit
        current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert current["revision"] == first["revision"], current
        return {"edit": edit["code"], "commit": None}
    correct = body == "{ return 42; }"
    commit = client.call("commit_workspace", scope(edit), succeeds=correct)
    if correct:
        assert commit["snapshot_id"], commit
        return {"edit": "accepted", "commit": "published"}
    assert commit["code"] == "VerificationFailed", commit
    return {"edit": "accepted", "commit": commit["code"]}


def main():
    """Bind the three exact grammar witness replies to server outcomes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve())
    parser.add_argument("grammar_receipt", type=Path)
    args = parser.parse_args()
    ledger = json.loads(args.grammar_receipt.read_text())
    controls = [
        ("current_correct", "{ return 42; }", False),
        ("current_wrong", "{ return 41; }", False),
        ("stale_correct", "{ return 42; }", True),
    ]
    observations = {}
    with TemporaryDirectory(prefix="llmlang-grammar-gate-") as directory:
        try:
            with server(args.server, Path(directory) / "server") as client:
                for name, body, stale in controls:
                    fields = {"op": "replace_body", "body": body, "expected_revision": "r0" if stale else "r1"}
                    assert any(row["grammar"] and json.loads(row["payload"]) == fields for row in ledger["rows"])
                    observations[name] = {"reply": fields, **validate(client, name, body, stale)}
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "baseline": BASELINE, "server_sha256": sha256(args.server.read_bytes()).hexdigest(),
        "grammar_receipt_sha256": sha256(args.grammar_receipt.read_bytes()).hexdigest(),
        "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "observations": observations,
    }, indent=2))


if __name__ == "__main__":
    main()

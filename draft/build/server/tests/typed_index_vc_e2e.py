"""Check conditional query generation and the publication boundary over ordinary MCP."""

import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def lookup(client, name, body, multiplier):
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    rules = [
        {"kind": "requires", "predicate": "slice::len(data) <= 17usize"},
        {"kind": "requires", "predicate": "0 <= pos and pos < (slice::len(data) as I64)"},
        {"kind": "ensures", "predicate": f"result == {multiplier} * pos + (data[pos] as I64)"},
    ]
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "spec", "rules": rules},
        {"op": "put_function", "id": "read", "signature": "(data: ByteSlice, pos: I64) -> I64",
         "canonical_body": body, "provided_contract": local("spec")},
        {"op": "put_interface", "id": "api", "name": name + ".read", "public_contract": local("spec")},
        {"op": "bind", "interface": local("api"), "implementation": local("read"),
         "expected_implementation": None},
    ]
    work = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, operations))
    preview = client.call("verify_workspace", scope(work))["report"]
    assert not preview["ok"] and preview["report"]["status"] == "UNSUPPORTED"
    rejected = client.call("commit_workspace", scope(work), succeeds=False)
    assert rejected["code"] == "VerificationFailed" and rejected["verification"]["report"] == preview
    check, = [c for c in preview["report"]["unsupported"] if "typed_index" in c]
    assert check["implementation_hash"] == work["identities"]["read"]
    report = check["typed_index"]
    assert report["admitting"] is False and report["domain"]["maximum_length"] == 17
    return report


def exercise(client):
    direct = "{ return 32 * pos + (data[pos as Usize] as I64); }"
    subjects = set()
    for name, body, multiplier, expected in [
        ("straight", direct, 32, "unsat"),
        ("changed_rule", direct, 31, "sat"),
        ("negative", direct.replace("pos as", "(pos - 1) as"), 32, "sat"),
        ("overflow", direct.replace("pos as", "(pos + 9223372036854775807 - 9223372036854775807) as"), 32, "sat"),
        ("wrong_slot", direct.replace("pos as", "(pos - pos) as"), 32, "sat"),
        ("redirect", direct.replace("{ ", "{ if pos > 0 { return -1; } "), 32, "sat"),
        ("redirected_slot", """{
            let next = pos + 1;
            if next >= (slice::len(data) as I64) { return -1; }
            let alias = next;
            return 32 * pos + (data[alias as Usize] as I64);
        }""", 32, "sat"),
        ("local", direct.replace("{ ", "{ let offset = pos + 1 - 1; ").replace("pos as", "offset as"), 32, "unsat"),
    ]:
        report = lookup(client, name, body, multiplier)
        assert report["subject"] not in subjects
        subjects.add(report["subject"])
        sites = report["obligations"]
        assert {s["kind"] for s in sites if s["path"].startswith("/body/")} >= {
            "evaluation", "conversion", "pre_load", "selection", "loaded", "result",
        }
        if name == "redirected_slot":
            origin, = [s for s in sites if s["kind"] == "pre_redirect"]
            assert origin["path"] == "/body/statements/0/initializer"
            assert origin["load"].startswith("/body/statements/3/value/")
        # The external verdict is only a differential control on generated VCs.
        verdict = subprocess.run([os.getenv("Z3", "z3"), "-in", "-smt2"], text=True, check=True,
                                 input=report["query"] + "(check-sat)\n", stdout=subprocess.PIPE, timeout=10)
        assert verdict.stdout.strip() == expected, name
        if expected == "sat":
            assert "conditional_evidence" not in report
        if name == "straight":
            evidence = report["conditional_evidence"]
            assert evidence["certificate_evidence"]["query_digest"] == report["subject"]
        print(name, expected)


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        try:
            with server(Path(sys.argv[1]).resolve(), Path(root) / "catalog") as client:
                exercise(client)
        finally:
            shutdown_suite_daemons()

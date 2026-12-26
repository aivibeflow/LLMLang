"""Build the exact scalar LLMLang decision and expose its reported identities."""

import ctypes as c
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons


def build(binary, work):
    """Prove and publish one exact typed body, then bind the native C ABI entry."""
    body = json.loads((HERE / "decision.body.json").read_bytes())["canonicalBody"].strip()
    contract = json.loads((HERE / "contract.json").read_text())
    with server(binary, work, state_store="sqlite") as client:
        workspace = client.call("create_package", {"name": "t51_joint", "language_version": "2.5.8.1.1"})
        edit = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "source", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "goal", "rules": [
                {"kind": kind, "predicate": clause} for kind in ("requires", "ensures") for clause in contract[kind]
            ]},
            {"op": "put_function", "id": "decide", "signature": contract["signature"], "canonical_body": body,
             "provided_contract": local("goal")},
            {"op": "put_interface", "id": "api", "name": "decide", "public_contract": local("goal")},
            {"op": "bind", "interface": local("api"), "implementation": local("decide"), "expected_implementation": None},
            {"op": "put_export", "interface": local("api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_decide"}},
        ]))
        identities = edit["identities"]
        uri = f"llmlang://workspace/{edit['workspace_id']}/object/functions/{identities['decide']}"
        record = read_object(client, uri)
        assert record["row"]["canonical_body"] == body
        report = client.call("verify_workspace", scope(edit))["report"]
        assert report["ok"] and report["report"]["status"] == "VERIFIED", report
        publication = client.call("commit_workspace", scope(edit))
        native = client.call("build_package", {
            "snapshot_id": publication["snapshot_id"], "target": "linux-x86_64", "artifact_kind": "c_shared",
            "optimize": False,
        })
    shutdown_suite_daemons()
    path = Path(native["artifact"])
    library = c.CDLL(str(path))
    function = library.llmlang_c_decide
    function.argtypes = (c.c_int64, c.c_int64, c.c_int64)
    function.restype = c.c_int64
    return function, {"identities": identities, "source": record["row"], "content_hash": record["content_hash"],
                      "verification": report["report"]["status"], "elf_sha256": sha256(path.read_bytes()).hexdigest()}


def unpack(value):
    """Decode the checked local result label and two 0–5 balance lanes."""
    code, balances = divmod(value, 36)
    assert 0 <= code <= 2
    return ("Posted", "Insufficient", "Full")[code], *divmod(balances, 6)

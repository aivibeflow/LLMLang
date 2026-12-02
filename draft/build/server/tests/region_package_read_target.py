"""Read an exact managed region through an imported provider package."""

import json
import os
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

from associated_operations_target import EDITION, PLAIN, function, package_bytes, publish_as, version
from mcp_e2e import apply_request, local, read_object, scope, server
import run_timing


OWNER = "package_region_reader"
ROLES = {"source": "left", "destination": "right"}


def author_reader(client):
    workspace = client.call("create_package", {"name": OWNER, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]

    def declare(key, name, fields):
        qualified = f"{OWNER}.{name}"
        return [
            {"op": "put_structure", "id": key, "name": qualified, "copy_policy": "copyable",
             "parents": [], "fields": fields},
            {"op": "bind_structure", "name": qualified, "structure": local(key), "expected_structure": None},
        ]

    def domain(key, expected):
        def balance(role):
            return {"op": "field", "role": role, "state": "current", "path": ["balance"]}
        return {
            "op": "put_state_contract", "id": key, "kind": "domain",
            "state_signature": {"compatibility": "runtime", "roles": [
                {"name": name, "shape": {"struct_impl_hash": local("account")}} for name in ROLES
            ]},
            "rules": [{"kind": "invariant", "check_boundary": "transaction_commit", "predicate": {
                "op": "binary", "operator": expected,
                "left": {"op": "binary", "operator": "add",
                         "left": balance("source"), "right": balance("destination")},
                "right": {"op": "int", "value": 13},
            }}],
        }

    ledger = [{"name": field, "type": {"struct_impl_hash": local("account")}} for field in ("left", "right")]
    declarations = client.call("apply_change_set", apply_request(workspace_id, 0, "managed-declarations", [
        version("1"), PLAIN,
        *declare("account", "Account", [{"name": "balance", "type": "I64"}]),
        *declare("record", "Ledger", ledger),
        *declare("similar", "SimilarLedger", ledger),
        domain("domain", "eq"), domain("different_domain", "ge"),
    ]))
    ids = declarations["identities"]
    assert ids["domain"] != ids["different_domain"] and ids["record"] != ids["similar"], ids
    argument = json.dumps({"managed_region": {
        "domain_contract_hash": ids["domain"],
        "record": {"struct_impl_hash": ids["record"]},
        "mode": "shared", "role_mapping": ROLES,
    }}, sort_keys=True, separators=(",", ":"))
    signature = f"(handle: {argument}) -> I64"
    edited = client.call("apply_change_set", apply_request(
        workspace_id, declarations["revision"], "managed-reader", [
            function("read_source", signature, "{ region_read(handle, |view| view.left.balance) }", ids["plain"]),
            *publish_as("read_source", contract=ids["plain"]),
            function("read_unneeded", signature, "{ region_read(handle, |view| view.right.balance) }", ids["plain"]),
            *publish_as("read_unneeded", contract=ids["plain"]),
        ],
    ))
    ids = {**ids, **edited["identities"]}
    reader = read_object(client, f"llmlang://workspace/{workspace_id}/object/functions/{ids['read_source']}")
    ids["signature"] = reader["row"]["function_signature_hash"]
    return client.call("commit_workspace", scope(edited)), ids


def author_consumer(client, provider, ids, variant):
    workspace = client.call("create_package", {"name": f"managed_reader_{variant}", "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    mapping = ROLES if variant != "swapped" else {"source": "right", "destination": "left"}
    tuples = ", ".join(f'("{role}", "{member}")' for role, member in mapping.items())
    domain = ids["different_domain" if variant == "different_domain" else "domain"]
    record = ids["similar" if variant == "different_record" else "record"]
    record_name = "SimilarLedger" if variant == "different_record" else "Ledger"
    body = f'''{{
        match region_admit("{domain}", "{record}", record::{OWNER}::{record_name} {{
            left: record::{OWNER}::Account {{ balance: 9i64 }},
            right: record::{OWNER}::Account {{ balance: 4i64 }},
        }}, [{tuples}]) {{
            Some(region) => if {OWNER}::read_source(&region) == 9i64 {{ 0 }} else {{ 1 }},
            None => 2,
        }}
    }}'''
    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "managed-consumer", [
        version("1"), PLAIN,
        {"op": "pin_dependency", "name": OWNER, "version": provider["version"], "expected_version": None},
        function("main", "() -> ExitStatus", body), *publish_as("main"),
    ]))
    return client.call("commit_workspace", scope(edited)), edited["identities"]["main"]


def check_region_package_reads(executable, root, python):
    with server(executable, root / "managed-reader-author", python) as client:
        provider, ids = author_reader(client)
        accepted, entry = author_consumer(client, provider, ids, "exact")
        wrong = [author_consumer(client, provider, ids, variant)[0]
                 for variant in ("swapped", "different_domain", "different_record")]

    snapshots = [provider, accepted, *wrong]
    original = [package_bytes(package) for package in snapshots]
    manifest = json.loads((Path(accepted["package_path"]) / "manifest.json").read_text())
    assert manifest["dependencies"] == {OWNER: provider["version"]}, manifest

    capture = root / "managed-reader-generated.rs"
    compiler = root / "managed-reader-rustc"
    compiler.write_text(
        f"#!{sys.executable}\n"
        "import os, sys\n"
        "from pathlib import Path\n"
        "source = Path(sys.argv[-1])\n"
        "if source.suffix == '.rs' and source.is_file():\n"
        f"    Path({str(capture)!r}).write_bytes(source.read_bytes())\n"
        f"compiler = {os.environ.get('RUSTC', 'rustc')!r}\n"
        "os.execvp(compiler, [compiler, *sys.argv[1:]])\n",
    )
    compiler.chmod(0o700)
    with patch.dict(os.environ, RUSTC=str(compiler)):
        with server(executable, root / "managed-reader-import", python) as client:
            for package in snapshots:
                imported = client.call("import_package", {"path": package["package_path"]})
                assert imported["snapshot_id"] == package["snapshot_id"], imported
            uri = f"llmlang://snapshot/{accepted['snapshot_id']}/object"
            node = read_object(client, f"{uri}/functions/{entry}")
            callees = [edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"] if edge["relation"] == "Callee"]
            assert callees == [ids["read_source"]], node
            sig = read_object(client, f"{uri}/function_signatures/{ids['signature']}")
            signature = sig["row"]["function_signature_content"]
            handle = json.loads(signature.removeprefix("(handle: ").removesuffix(") -> I64"))
            assert handle["managed_region"] == {
                "domain_contract_hash": ids["domain"], "record": {"struct_impl_hash": ids["record"]},
                "mode": "shared", "role_mapping": ROLES,
            }, sig
            for relation, pin in (("ManagedDomain", "domain"), ("Structure", "record")):
                assert any(edge["relation"] == relation and edge["uri"].endswith(ids[pin])
                           for edge in sig["outgoing"]), sig
            for optimize in (False, True):
                capture.unlink(missing_ok=True)
                built = client.call("build_package", {
                    "snapshot_id": accepted["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
                source = capture.read_text()
                assert f"llmlang_source_{ids['read_source']}" in source
                assert f"llmlang_source_{ids['read_unneeded']}" not in source
                with run_timing.step("scenario", "imported managed-reader execution"):
                    subprocess.run([built["artifact"]], check=True, timeout=10)
            for package in wrong:
                failure = client.call("build_package", {
                    "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                }, succeeds=False)
                assert failure["code"] == "BuildFailed", failure
                assert "mismatched types" in failure["message"] and "Region<" in failure["message"], failure
    assert [package_bytes(package) for package in snapshots] == original

"""Exercise local managed region admission and reads through the MCP server."""

from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, read_object, scope, server


def check_region_admission(executable, root, python):
    root = Path(root)
    with server(executable, root / "region-admission-author", python) as client:
        published = author(client)
    with server(executable, root / "region-admission-builder", python) as client:
        imported = client.call("import_package", {"path": published["package_path"]})
        assert imported["snapshot_id"] == published["snapshot_id"], imported
        for optimize in (False, True):
            output = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            subprocess.run([output["artifact"]], check=True, timeout=10)


def author(client):
    workspace = client.call("create_package", {"name": "region_admission", "language_version": "2.5.8.1.1"})

    def record(id, name, fields):
        return {"op": "put_structure", "id": id, "name": f"region_admission.{name}",
                "parents": [], "fields": fields, "copy_policy": "copyable"}

    def member(name, revision):
        return {"name": name, "type": {"struct_impl_hash": local(revision)}}

    def field(role):
        return {"op": "field", "role": role, "state": "current", "path": ["balance"]}

    def binary(operator, left, right):
        return {"op": "binary", "operator": operator, "left": left, "right": right}

    declarations = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "region-types", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        record("account", "Account", [{"name": "balance", "type": "I64"}]),
        record("other", "Other", [{"name": "balance", "type": "I64"}]),
        record("ledger", "Ledger", [member("left", "account"), member("right", "account"), member("other", "other")]),
        *({"op": "bind_structure", "name": f"region_admission.{name}", "structure": local(id),
           "expected_structure": None} for id, name in (("account", "Account"), ("other", "Other"), ("ledger", "Ledger"))),
        {"op": "put_state_contract", "id": "domain", "kind": "domain",
         "state_signature": {"compatibility": "runtime", "roles": [
             {"name": name, "shape": {"struct_impl_hash": local("account")}}
             for name in ("source", "destination")
         ]},
         "rules": [{"kind": "invariant", "check_boundary": "transaction_commit", "predicate": binary(
             "eq", binary("add", field("source"), field("destination")), {"op": "int", "value": 13},
         )}]},
    ]))
    ids = declarations["identities"]
    mapping = '[("source", "left"), ("destination", "right")]'

    def expression(amount=9, roles=mapping, domain=ids["domain"]):
        return f'''region_admit("{domain}", "{ids["ledger"]}", record::region_admission::Ledger {{
            left: record::region_admission::Account {{ balance: {amount}i64 }},
            right: record::region_admission::Account {{ balance: 4i64 }},
            other: record::region_admission::Other {{ balance: 0i64 }},
        }}, {roles})'''

    def function(source):
        return {"op": "put_function", "id": "entry", "signature": "() -> ExitStatus",
                "canonical_body": source, "provided_contract": ids["plain"]}

    for label, source, error in [
        ("aliased-roles", f'{{ let candidate = {expression(roles=mapping.replace("right", "left"))}; 0 }}',
         "overlapping region members"),
        ("wrong-revision", f'{{ let candidate = {expression(roles=mapping.replace("right", "other"))}; 0 }}',
         "requires its exact record revision"),
        ("not-a-domain", f'{{ let candidate = {expression(domain=ids["plain"])}; 0 }}',
         "requires an exact domain contract"),
        ("escaping-view", f'''{{
            match {expression()} {{
                Some(region) => {{ let alias = region_read(&region, |view| &view.left.balance); 0 }},
                None => 1,
            }}
        }}''', "managed read requires an inline callback with a field projection"),
    ]:
        rejected = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], declarations["revision"], label, [function(source)],
        ), succeeds=False)
        assert error in rejected["message"], rejected

    program = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], declarations["revision"], "admit-and-read", [
            function(f'''{{
                match {expression()} {{
                    Some(region) => {{
                        if region_read(&region, |view| view.left.balance) != 9i64 {{ return 1; }}
                        if region_read(&region, |view| view.right.balance) != 4i64 {{ return 2; }}
                    }},
                    None => return 3,
                }}
                match {expression(amount=8)} {{
                    Some(_) => 4,
                    None => 0,
                }}
            }}'''),
            {"op": "put_interface", "id": "main", "name": "main", "public_contract": ids["plain"]},
            {"op": "bind", "interface": local("main"), "implementation": local("entry"),
             "expected_implementation": None},
        ]))
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{program['identities']['entry']}"
    edges = read_object(client, uri)["outgoing"]
    assert any(edge["relation"] == "ManagedDomain" and edge["uri"].endswith(ids["domain"]) for edge in edges), edges
    assert any(edge["relation"] == "Structure" and edge["uri"].endswith(ids["ledger"]) for edge in edges), edges
    return client.call("commit_workspace", scope(program))

"""Exercise local managed region admission, reads and updates through MCP."""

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

    def field(role, phase="current"):
        return {"op": "field", "role": role, "state": phase, "path": ["balance"]}

    def binary(operator, left, right):
        return {"op": "binary", "operator": operator, "left": left, "right": right}

    declarations = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "region-types", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        record("account", "Account", [{"name": "balance", "type": "I64"}]),
        record("journal", "Journal", [{"name": "entries", "type": "I64"}]),
        record("ledger", "Ledger", [member("left", "account"), member("right", "account"), member("journal", "journal")]),
        *({"op": "bind_structure", "name": f"region_admission.{name}", "structure": local(id),
           "expected_structure": None} for id, name in (("account", "Account"), ("journal", "Journal"), ("ledger", "Ledger"))),
        {"op": "put_state_contract", "id": "domain", "kind": "domain",
         "state_signature": {"compatibility": "runtime", "roles": [
             {"name": name, "shape": {"struct_impl_hash": local("account")}}
             for name in ("source", "destination")
         ]},
         "rules": [
             {"kind": "invariant", "check_boundary": "transaction_commit", "predicate": binary(
                 "eq", binary("add", field("source"), field("destination")), {"op": "int", "value": 13},
             )},
             {"kind": "transition", "check_boundary": "transaction_commit", "predicate": binary(
                 "ge", field("destination", "after"), field("destination", "before"),
             )},
         ]},
    ]))
    ids = declarations["identities"]
    mapping = '[("source", "left"), ("destination", "right")]'

    def expression(amount=9, roles=mapping, domain=ids["domain"]):
        return f'''region_admit("{domain}", "{ids["ledger"]}", record::region_admission::Ledger {{
            left: record::region_admission::Account {{ balance: {amount}i64 }},
            right: record::region_admission::Account {{ balance: 4i64 }},
            journal: record::region_admission::Journal {{ entries: 0i64 }},
        }}, {roles})'''

    def function(source):
        return {"op": "put_function", "id": "entry", "signature": "() -> ExitStatus",
                "canonical_body": source, "provided_contract": ids["plain"]}

    def rejected_update(call):
        return f'''{{
            match {expression()} {{
                Some(mut region) => {{ {call}; 0 }},
                None => 1,
            }}
        }}'''

    def published_snapshot(exit_code):
        return f'''
            if region_read(&region, |view| view.left.balance) != 6i64
                || region_read(&region, |view| view.right.balance) != 7i64
                || region_read(&region, |view| view.journal.entries) != 1i64
            {{ return {exit_code}; }}
        '''

    for label, source, error in [
        ("aliased-roles", f'{{ let candidate = {expression(roles=mapping.replace("right", "left"))}; 0 }}',
         "overlapping region members"),
        ("wrong-revision", f'{{ let candidate = {expression(roles=mapping.replace("right", "journal"))}; 0 }}',
         "requires its exact record revision"),
        ("not-a-domain", f'{{ let candidate = {expression(domain=ids["plain"])}; 0 }}',
         "requires an exact domain contract"),
        ("escaping-view", f'''{{
            match {expression()} {{
                Some(region) => {{ let alias = region_read(&region, |view| &view.left.balance); 0 }},
                None => 1,
            }}
        }}''', "managed read requires an inline callback with a field projection"),
        ("raw-handle-field", rejected_update("let hidden = region.published"),
         "managed region handles are opaque"),
        ("raw-handle-write", f'''{{
            if let Some(mut region) = {expression()} {{
                region.published.left.balance = 12i64;
            }}
            0
        }}''', "managed region handles are opaque"),
        ("raw-handle-alias", f'''{{
            let admission = {expression()};
            let Some(region) = admission else {{ return 1; }};
            let alias = &region;
            let hidden = r#alias.published;
            0
        }}''', "managed region handles are opaque"),
        ("shared-update", rejected_update(
            "region_update(&region, 0i64, |draft, amount| { draft.left.balance = amount; true })"),
         "managed update requires an exclusive local region"),
        ("nested-update", rejected_update(
            "region_update(&mut region, 0i64, |draft, amount| { "
            "region_update(&mut region, amount, |nested, value| { nested.left.balance = value; true }); "
            "true })"),
         "managed update requires an exclusive local region"),
        ("reentrant-read", rejected_update(
            "region_update(&mut region, 0i64, |draft, amount| { "
            "draft.left.balance = amount; region_read(&region, |view| view.left.balance) == 9i64 })"),
         "managed update requires an exclusive local region"),
        ("guard-cannot-accept", rejected_update(
            "region_update(&mut region, 0i64, |draft, amount| { "
            "if amount == 0i64 { return true; } draft.left.balance = amount; false })"),
         "managed update requires an exclusive local region"),
        ("guard-cannot-reenter", rejected_update(
            "region_update(&mut region, 0i64, |draft, amount| { "
            "if region_read(&region, |view| view.left.balance) == amount { return false; } true })"),
         "managed update requires an exclusive local region"),
        ("escaping-update", rejected_update(
            "region_update(&mut region, 0i64, |draft, amount| { &draft.left.balance })"),
         "managed update requires an exclusive local region"),
        ("suspending-update", rejected_update(
            "region_update(&mut region, 0i64, async |draft, amount| { draft.left.balance = amount; true })"),
         "managed update requires an exclusive local region"),
    ]:
        rejected = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], declarations["revision"], label, [function(source)],
        ), succeeds=False)
        assert error in rejected["message"], rejected

    program = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], declarations["revision"], "admit-and-read", [
            function(f'''{{
                match {expression()} {{
                    Some(mut region) => {{
                        {{
                            let region = record::region_admission::Account {{ balance: 12i64 }};
                            if region.balance != 12i64 {{ return 21; }}
                        }}
                        if region_read(&region, |view| view.left.balance) != 9i64 {{ return 1; }}
                        if region_read(&region, |view| view.right.balance) != 4i64 {{ return 2; }}
                        let amount = 3i64;
                        if !region_update(&mut region, amount, |draft, request| {{
                            if request <= 0i64 || request > draft.left.balance {{ return false; }}
                            draft.left.balance = draft.left.balance - request;
                            draft.right.balance = draft.right.balance + request;
                            draft.journal.entries = 1i64;
                            true
                        }}) {{ return 5; }}
                        {published_snapshot(6)}

                        if region_update(&mut region, 2i64, |draft, request| {{
                            draft.left.balance = 5i64;
                            draft.right.balance = draft.right.balance + request;
                            draft.journal.entries = 2i64;
                            true
                        }}) {{ return 9; }}
                        {published_snapshot(7)}
                        if region_update(&mut region, 1i64, |draft, request| {{
                            draft.left.balance = draft.left.balance + request;
                            draft.right.balance = draft.right.balance - request;
                            draft.journal.entries = 3i64;
                            true
                        }}) {{ return 10; }}
                        {published_snapshot(8)}
                        if region_update(&mut region, 1i64, |draft, request| {{
                            draft.left.balance = draft.left.balance - request;
                            draft.right.balance = draft.right.balance + request;
                            draft.journal.entries = 4i64;
                            false
                        }}) {{ return 11; }}
                        {published_snapshot(12)}

                        if region_update(&mut region, 7i64, |draft, request| {{
                            draft.journal.entries = 2 + 3;
                            if request > draft.left.balance {{ return false; }}
                            draft.left.balance = draft.left.balance - request;
                            draft.right.balance = draft.right.balance + request;
                            true
                        }}) {{ return 13; }}
                        {published_snapshot(14)}
                        if region_update(&mut region, 9223372036854775807i64, |draft, request| {{
                            draft.journal.entries = 6i64;
                            draft.left.balance = draft.left.balance - request;
                            draft.right.balance = draft.right.balance + request;
                            true
                        }}) {{ return 15; }}
                        {published_snapshot(16)}
                        if region_update(&mut region, -9223372036854775808i64, |draft, request| {{
                            draft.journal.entries = 7i64;
                            draft.left.balance = -request;
                            true
                        }}) {{ return 17; }}
                        {published_snapshot(18)}
                        if !region_update(&mut region, 9223372036854775807i64, |draft, request| {{
                            (true || draft.right.balance + request > 0i64)
                                && !(false && draft.right.balance + request > 0i64)
                        }}) {{ return 19; }}
                        {published_snapshot(20)}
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

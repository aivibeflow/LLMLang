"""Exercise local managed region admission, reads and updates through MCP."""

import json
import os
from pathlib import Path
import subprocess

from atomic_builtins import publish
from mcp_e2e import DRAFT, apply_request, local, read_object, scope, server, unique_version
import run_timing


def check_region_admission(executable, root):
    root = Path(root)
    with server(executable, root) as client:
        primitives = publish(client.call, host_threads=True)
        published = author(client, primitives["version"])
    with server(executable, root / "fresh-import") as client:
        client.call("import_package", {"path": primitives["package_path"]})
        imported = client.call("import_package", {"path": published["package_path"]})
        assert imported["snapshot_id"] == published["snapshot_id"], imported
        for optimize in (False, True):
            output = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            subprocess.run([output["artifact"]], check=True, timeout=10)
            runtime = DRAFT / "src/server/native_region_runtime.rs"
            fixture = root / "synchronized-region-runtime"
            with run_timing.step("compiler", "managed-region barrier fixture"):
                subprocess.run([os.environ.get("LLMLANG_REAL_RUSTC", os.environ.get("RUSTC", "rustc")),
                                "--test", "--edition=2021", "-C", f"opt-level={3 if optimize else 0}",
                                runtime, "-o", fixture], check=True, timeout=30)
            with run_timing.step("scenario", "managed-region mid-edit barrier"):
                subprocess.run([fixture], check=True, timeout=10)

    with server(executable, root) as client:
        primitives = publish(client.call, host_threads=True, version="2")
        mismatched = author(client, primitives["version"], mismatched_mapping=True,
                            version_suffix="typed-mismatched")
        rejected = client.call("build_package", {
            "snapshot_id": mismatched["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed", rejected
        assert "mismatched types" in rejected["message"] and "Region<" in rejected["message"], rejected


def author(client, builtin_version, *, mismatched_mapping=False, version_suffix=None):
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

    version = unique_version("1", version_suffix) if version_suffix else "1"
    declarations = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "region-types", [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": builtin_version, "expected_version": None},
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

    def typed_read(source, role_mapping=None, result="I64"):
        if role_mapping is None:
            role_mapping = {"source": "left", "destination": "right"}
        argument = json.dumps({"managed_region": {
            "domain_contract_hash": ids["domain"],
            "record": {"struct_impl_hash": ids["ledger"]},
            "mode": "shared", "role_mapping": role_mapping,
        }}, sort_keys=True, separators=(",", ":"))
        result = argument if result is None else result
        return {**function(source), "id": "read_source", "signature": f"(handle: {argument}) -> {result}"}

    bounded_read = "{ region_read(handle, |view| view.left.balance) }"
    for label, rejected_read, error in (
        ("typed-unmapped-role", typed_read(bounded_read, {"source": "left"}),
         "unmapped managed role destination"),
        ("typed-unmapped-field", typed_read("{ region_read(handle, |view| view.journal.entries) }"),
         "must directly read one mapped scalar"),
        ("typed-escape", typed_read("{ region_read(handle, |view| &view.left.balance) }"),
         "must directly read one mapped scalar"),
        ("typed-write", typed_read("{ region_update_shared(&handle, 0i64, |draft, request| { true }); 0i64 }"),
         "must directly read one mapped scalar"),
        ("typed-scalar", typed_read(bounded_read, result="Bool"), "must directly read one mapped scalar"),
        ("typed-return", typed_read("{ handle }", result=None), "requires a synchronous projection"),
    ):
        rejected = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], declarations["revision"], label, [rejected_read],
        ), succeeds=False)
        assert error in rejected["message"], rejected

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
        ("exclusive-shared-update", rejected_update(
            "region_update_shared(&mut region, 0i64, |draft, amount| { draft.left.balance = amount; true })"),
         "shared managed update requires a shared region borrow"),
        ("captured-shared-write", rejected_update(
            "region_update_shared(&region, 0i64, |draft, amount| { "
            "builtin::atomic_new_i64(amount); draft.left.balance = amount; true })"),
         "shared managed update requires a shared region borrow"),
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

    order = '[("source", "right"), ("destination", "left")]' if mismatched_mapping else mapping
    program = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], declarations["revision"], "admit-and-read", [
            typed_read(bounded_read),
            {"op": "put_interface", "id": "reader", "name": "read_source", "public_contract": ids["plain"]},
            {"op": "bind", "interface": local("reader"), "implementation": local("read_source"),
             "expected_implementation": None},
            function(f'''{{
                match {expression(roles=order)} {{
                    Some(mut region) => {{
                        if region_admission::read_source(&region) != 9i64 {{ return 24; }}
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

                        let phase = builtin::atomic_new_i64(0i64);
                        let worker = builtin::thread_run_scoped_i64(|| {{
                            let before = region_read(&region, |view| (
                                view.left.balance, view.right.balance, view.journal.entries,
                            ));
                            builtin::atomic_store_i64(&phase, 1i64, Release);
                            loop {{
                                let next = builtin::atomic_load_i64(&phase, Acquire);
                                if next > 1i64 {{ break; }}
                            }}
                            let after_refusal = region_read(&region, |view| (
                                view.left.balance, view.right.balance, view.journal.entries,
                            ));
                            builtin::atomic_store_i64(&phase, 3i64, Release);
                            loop {{
                                if builtin::atomic_load_i64(&phase, Acquire) > 3i64 {{ break; }}
                            }}
                            let after_commit = region_read(&region, |view| (
                                view.left.balance, view.right.balance, view.journal.entries,
                            ));
                            if before == (6i64, 7i64, 1i64) && after_refusal == before
                                && after_commit == (5i64, 8i64, 2i64)
                                && builtin::atomic_load_i64(&phase, Acquire) == 4i64
                                && region_admission::read_source(&region) == 5i64 {{ 0i64 }}
                            else {{ 1i64 }}
                        }}, || {{
                            loop {{
                                if builtin::atomic_load_i64(&phase, Acquire) == 1i64 {{ break; }}
                            }}
                            let refused = !region_update_shared(&region, 1i64, |draft, request| {{
                                draft.left.balance = draft.left.balance - request;
                                draft.right.balance = draft.right.balance + request;
                                draft.journal.entries = 9223372036854775807i64;
                                draft.journal.entries = draft.journal.entries + request;
                                true
                            }});
                            builtin::atomic_store_i64(&phase, 2i64, Release);
                            loop {{
                                if builtin::atomic_load_i64(&phase, Acquire) == 3i64 {{ break; }}
                            }}
                            let committed = region_update_shared(&region, 1i64, |draft, request| {{
                                draft.left.balance = draft.left.balance - request;
                                draft.right.balance = draft.right.balance + request;
                                draft.journal.entries = 2i64;
                                true
                            }});
                            builtin::atomic_store_i64(&phase, if refused && committed {{ 4i64 }} else {{ 5i64 }}, Release);
                        }});
                        match worker {{
                            Ok(0) => (), _ => return 23,
                        }}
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
    reader = read_object(client, f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{program['identities']['read_source']}")
    signature = read_object(client, f"llmlang://workspace/{workspace['workspace_id']}/object/function_signatures/{reader['row']['function_signature_hash']}")
    assert any(edge["relation"] == "ManagedDomain" and edge["uri"].endswith(ids["domain"])
               for edge in signature["outgoing"]), signature
    assert any(edge["relation"] == "Structure" and edge["uri"].endswith(ids["ledger"])
               for edge in signature["outgoing"]), signature
    if not mismatched_mapping:
        verified = client.call("verify_workspace", scope(program))["report"]
        assert verified["ok"], verified
    return client.call("commit_workspace", scope(program))

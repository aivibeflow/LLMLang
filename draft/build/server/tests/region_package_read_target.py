"""Read an exact managed region through an imported provider package."""

import json
import os
from pathlib import Path
import shlex
import subprocess
from unittest.mock import patch

from associated_operations_target import EDITION, PLAIN, function, package_bytes, publish_as, version
from mcp_e2e import apply_request, local, read_object, scope, server, unique_version
import run_timing


OWNER = "package_region_reader"
FORWARDER = "package_region_forwarder"
ROLES = {"source": "left", "destination": "right"}
SWAPPED = {"source": "right", "destination": "left"}


def managed_argument(ids, mode, mapping=ROLES):
    return json.dumps({"managed_region": {
        "domain_contract_hash": ids["domain"],
        "record": {"struct_impl_hash": ids["record"]},
        "mode": mode, "role_mapping": mapping,
    }}, sort_keys=True, separators=(",", ":"))


def author_reader(client, key):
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

    ledger = [{"name": field, "type": {"struct_impl_hash": local("account")}} for field in ("left", "right", "spare")]
    declarations = client.call("apply_change_set", apply_request(workspace_id, 0, "managed-declarations", [
        version(unique_version("1", key)), PLAIN,
        *declare("account", "Account", [{"name": "balance", "type": "I64"}]),
        *declare("record", "Ledger", ledger),
        *declare("similar", "SimilarLedger", ledger),
        *declare("snapshot", "Balances", [{"name": field, "type": "I64"} for field in ("source", "destination")]),
        domain("domain", "eq"), domain("different_domain", "ge"),
    ]))
    ids = declarations["identities"]
    assert ids["domain"] != ids["different_domain"] and ids["record"] != ids["similar"], ids
    shared = managed_argument(ids, "shared")
    owned = managed_argument(ids, "owned")
    signature = f"(handle: {shared}) -> I64"
    pair_signature = f"(handle: {shared}) -> Structure<{OWNER}.Balances>"
    owned_signature = f"(handle: {owned}) -> I64"

    def snapshot_body(destination):
        return f"""{{ region_read(handle, |view| record::{OWNER}::Balances {{
            source: view.left.balance, destination: view.{destination}.balance,
        }}) }}"""

    denied = client.call("apply_change_set", apply_request(workspace_id, declarations["revision"], "unmapped-result", [
        function("unmapped", pair_signature, snapshot_body("spare"), ids["plain"]),
    ]), succeeds=False)
    assert "must directly read mapped scalars" in denied["message"], denied
    denied = client.call("apply_change_set", apply_request(workspace_id, declarations["revision"], "owned-record", [
        function("owned_snapshot", f"(handle: {owned}) -> Structure<{OWNER}.Balances>",
                 "{ handle }", ids["plain"]),
    ]), succeeds=False)
    assert "owned handle must return a scalar" in denied["message"], denied
    with run_timing.step("scenario", "reject managed owned unmapped read"):
        denied = client.call("apply_change_set", apply_request(workspace_id, declarations["revision"], "owned-unmapped", [
            function("unmapped_owned", owned_signature, "{ region_read(&handle, |view| view.spare.balance) }",
                     ids["plain"]),
        ]), succeeds=False)
    assert "must directly read one mapped scalar" in denied["message"], denied
    edited = client.call("apply_change_set", apply_request(
        workspace_id, declarations["revision"], "managed-reader", [
            function("read_source", signature, "{ region_read(handle, |view| view.left.balance) }", ids["plain"]),
            *publish_as("read_source", contract=ids["plain"]),
            function("read_unneeded", signature, "{ region_read(handle, |view| view.right.balance) }", ids["plain"]),
            *publish_as("read_unneeded", contract=ids["plain"]),
            function("read_pair", pair_signature, snapshot_body("right"), ids["plain"]),
            *publish_as("read_pair", contract=ids["plain"]),
            function("read_owned", owned_signature, "{ region_read(&handle, |view| view.left.balance) }",
                     ids["plain"]),
            *publish_as("read_owned", contract=ids["plain"]),
        ],
    ))
    ids = {**ids, **edited["identities"]}
    reader = read_object(client, f"llmlang://workspace/{workspace_id}/object/functions/{ids['read_source']}")
    ids["signature"] = reader["row"]["function_signature_hash"]
    pair = read_object(client, f"llmlang://workspace/{workspace_id}/object/functions/{ids['read_pair']}")
    ids["pair_signature"] = pair["row"]["function_signature_hash"]
    owned_read = read_object(client, f"llmlang://workspace/{workspace_id}/object/functions/{ids['read_owned']}")
    ids["owned_signature"] = owned_read["row"]["function_signature_hash"]
    return client.call("commit_workspace", scope(edited)), ids


def author_forwarder(client, provider, ids):
    workspace = client.call("create_package", {"name": FORWARDER, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    exact = managed_argument(ids, "owned")
    swapped = managed_argument(ids, "owned", SWAPPED)
    signature = f"(handle: {exact}) -> {exact}"
    changes = [
        version("1"), PLAIN,
        {"op": "pin_dependency", "name": OWNER, "version": provider["version"], "expected_version": None},
    ]
    export = {"op": "put_export", "interface": local("forward_api"),
              "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_owned_region_forward"}}
    publish = publish_as("forward")
    forward = function("forward", signature, "{ return handle; }")
    for label, operations, message in (
        ("changed-mapping", [function("forward", f"(handle: {exact}) -> {swapped}", "{ handle }")],
         "identical owned region parameter"),
        ("changed-body", [function("forward", signature, "{ let temporary = handle; temporary }")],
         "must directly return its owned region parameter"),
        ("C-export", [forward, *publish, export], "no supported C export representation"),
    ):
        with run_timing.step("scenario", f"reject forwarding {label}"):
            denied = client.call("apply_change_set", apply_request(
                workspace_id, 0, label, [*changes, *operations],
            ), succeeds=False)
        assert message in denied["message"], denied
    edited = client.call("apply_change_set", apply_request(
        workspace_id, 0, "forward", [*changes, forward, *publish],
    ))
    forwarder = edited["identities"]["forward"]
    node = read_object(client, f"llmlang://workspace/{workspace_id}/object/functions/{forwarder}")
    return client.call("commit_workspace", scope(edited)), forwarder, node["row"]["function_signature_hash"]


def author_consumer(client, provider, ids, variant, forwarder=None):
    workspace = client.call("create_package", {"name": f"managed_reader_{variant}", "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    mapping = SWAPPED if variant.endswith("swapped") else ROLES
    tuples = ", ".join(f'("{role}", "{member}")' for role, member in mapping.items())
    domain = ids["different_domain" if variant == "different_domain" else "domain"]
    record = ids["similar" if variant == "different_record" else "record"]
    record_name = "SimilarLedger" if variant == "different_record" else "Ledger"
    read = f"if {OWNER}::read_source(&region) == 9i64 {{ 0 }} else {{ 1 }}"
    if variant.startswith("snapshot"):
        read = f"""{{ let snapshot = {OWNER}::read_pair(&region);
            if snapshot.source == 9i64 && snapshot.destination == 4i64 {{ 0 }} else {{ 1 }}
        }}"""
    elif variant.startswith("owned"):
        call = f"{OWNER}::read_owned(region)"
        if variant == "owned_reused":
            read = f"{{ let first = {call}; let second = {call}; if first == second {{ 0 }} else {{ 1 }} }}"
        else:
            read = f"if {call} == 9i64 {{ 0 }} else {{ 1 }}"
    elif variant == "forwarded":
        read = f"""{{ let mut returned = {FORWARDER}::forward(region);
            if region_update(&mut returned, 0i64, |draft, request| {{
                draft.left.balance = 8i64; true
            }}) {{ return 3; }}
            if !region_update(&mut returned, 0i64, |draft, request| {{
                draft.left.balance = 8i64;
                draft.right.balance = 5i64;
                true
            }}) {{ return 4; }}
            if {OWNER}::read_owned(returned) == 8i64 {{ 0 }} else {{ 1 }}
        }}"""
    elif variant.startswith("forwarded"):
        original = "region" if variant == "forwarded_reused" else "returned"
        action = ("let _hidden = returned.published; 0" if variant == "forwarded_raw"
                  else f"if {OWNER}::read_owned({original}) == 9i64 {{ 0 }} else {{ 1 }}")
        read = f"{{ let returned = {FORWARDER}::forward(region); {action} }}"
    body = f'''{{
        match region_admit("{domain}", "{record}", record::{OWNER}::{record_name} {{
            left: record::{OWNER}::Account {{ balance: 9i64 }},
            right: record::{OWNER}::Account {{ balance: 4i64 }},
            spare: record::{OWNER}::Account {{ balance: 77i64 }},
        }}, [{tuples}]) {{
            Some(region) => {read},
            None => 2,
        }}
    }}'''
    dependencies = [{"op": "pin_dependency", "name": OWNER, "version": provider["version"],
                     "expected_version": None}]
    if forwarder is not None:
        dependencies.append({"op": "pin_dependency", "name": FORWARDER, "version": forwarder["version"],
                             "expected_version": None})
    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "managed-consumer", [
        version("1"), PLAIN, *dependencies, function("main", "() -> ExitStatus", body), *publish_as("main"),
    ]))
    return client.call("commit_workspace", scope(edited)), edited["identities"]["main"]


def check_region_package_reads(executable, root):
    # The author block shares the suite catalog; the reads key keeps its
    # provider publication distinct from the factory block's publication of
    # the same package name.
    with server(executable, root) as client:
        provider, ids = author_reader(client, key="reads")
        accepted, entry = author_consumer(client, provider, ids, "exact")
        snapshot, pair_entry = author_consumer(client, provider, ids, "snapshot")
        owned, owned_entry = author_consumer(client, provider, ids, "owned")
        wrong = [author_consumer(client, provider, ids, variant)[0]
                 for variant in ("swapped", "different_domain", "different_record", "snapshot_swapped", "owned_swapped")]
        reused, _ = author_consumer(client, provider, ids, "owned_reused")
        forwarder, forward_hash, forward_sig = author_forwarder(client, provider, ids)
        forwarded, forwarded_entry = author_consumer(client, provider, ids, "forwarded", forwarder)
        forwarded_wrong, _ = author_consumer(client, provider, ids, "forwarded_swapped", forwarder)
        forwarded_reused, _ = author_consumer(client, provider, ids, "forwarded_reused", forwarder)
        forwarded_raw, _ = author_consumer(client, provider, ids, "forwarded_raw", forwarder)

    snapshots = [provider, accepted, snapshot, owned, *wrong, reused,
                 forwarder, forwarded, forwarded_wrong, forwarded_reused, forwarded_raw]
    original = [package_bytes(package) for package in snapshots]
    manifest = json.loads((Path(accepted["package_path"]) / "manifest.json").read_text())
    assert manifest["dependencies"] == {OWNER: provider["version"]}, manifest

    capture = root / "managed-reader-generated.rs"
    compiler = root / "managed-reader-rustc"
    compiler.write_text(
        "#!/bin/sh\n"
        "for source do :; done\n"
        f'case "$source" in *.rs) [ ! -f "$source" ] || cp -- "$source" {shlex.quote(str(capture))};; esac\n'
        f'exec {shlex.quote(os.environ.get("RUSTC", "rustc"))} "$@"\n',
    )
    compiler.chmod(0o700)
    # The generated-source capture requires a daemon that inherited the
    # wrapped RUSTC, so this block keeps its own catalog and daemon.
    with patch.dict(os.environ, RUSTC=str(compiler)):
        with server(executable, root / "managed-reader-import") as client:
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
            pair_uri = f"llmlang://snapshot/{snapshot['snapshot_id']}/object"
            node = read_object(client, f"{pair_uri}/functions/{pair_entry}")
            assert [edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"]
                    if edge["relation"] == "Callee"] == [ids["read_pair"]], node
            sig = read_object(client, f"{pair_uri}/function_signatures/{ids['pair_signature']}")
            for relation, pin in (("ManagedDomain", "domain"), ("Structure", "record"), ("Structure", "snapshot")):
                assert any(edge["relation"] == relation and edge["uri"].endswith(ids[pin])
                           for edge in sig["outgoing"]), sig
            owned_uri = f"llmlang://snapshot/{owned['snapshot_id']}/object"
            node = read_object(client, f"{owned_uri}/functions/{owned_entry}")
            assert [edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"]
                    if edge["relation"] == "Callee"] == [ids["read_owned"]], node
            sig = read_object(client, f"{owned_uri}/function_signatures/{ids['owned_signature']}")
            owned_type = json.loads(sig["row"]["function_signature_content"].removeprefix("(handle: ").removesuffix(") -> I64"))
            assert owned_type == {"managed_region": {**handle["managed_region"], "mode": "owned"}}, sig
            for relation, pin in (("ManagedDomain", "domain"), ("Structure", "record")):
                assert any(edge["relation"] == relation and edge["uri"].endswith(ids[pin])
                           for edge in sig["outgoing"]), sig
            for package, selected in ((accepted, "read_source"), (snapshot, "read_pair"), (owned, "read_owned")):
                for level in (0, 3):
                    capture.unlink(missing_ok=True)
                    with run_timing.step("scenario", f"{selected} build O{level}"):
                        built = client.call("build_package", {
                            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
                        })
                    source = capture.read_text()
                    assert f"llmlang_source_{ids[selected]}" in source
                    for name in ("read_source", "read_pair", "read_owned", "read_unneeded"):
                        if name != selected:
                            assert f"llmlang_source_{ids[name]}" not in source
                    with run_timing.step("scenario", f"{selected} execution O{level}"):
                        subprocess.run([built["artifact"]], check=True, timeout=10)
            forwarded_uri = f"llmlang://snapshot/{forwarded['snapshot_id']}/object"
            node = read_object(client, f"{forwarded_uri}/functions/{forwarded_entry}")
            assert {edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"]
                    if edge["relation"] == "Callee"} == {ids["read_owned"], forward_hash}, node
            sig = read_object(client, f"{forwarded_uri}/function_signatures/{forward_sig}")
            exact = managed_argument(ids, "owned")
            assert sig["row"]["function_signature_content"] == f"(handle: {exact}) -> {exact}", sig
            for relation, pin in (("ManagedDomain", "domain"), ("Structure", "record")):
                assert any(edge["relation"] == relation and edge["uri"].endswith(ids[pin])
                           for edge in sig["outgoing"]), sig
            for level in (0, 3):
                with run_timing.step("scenario", f"owned forwarder library build O{level}"):
                    library = client.call("build_package", {
                        "snapshot_id": forwarder["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
                    })
                assert list(library["exports"]) == [f"{FORWARDER}.forward"], library
                with run_timing.step("scenario", f"owned forwarding consumer build O{level}"):
                    built = client.call("build_package", {
                        "snapshot_id": forwarded["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
                    })
                assert f"llmlang_source_{forward_hash}" in capture.read_text()
                with run_timing.step("scenario", f"owned forwarding consumer execution O{level}"):
                    subprocess.run([built["artifact"]], check=True, timeout=10)
            for package in (*wrong, forwarded_wrong):
                with run_timing.step("scenario", "reject mismatched managed region brand"):
                    failure = client.call("build_package", {
                        "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                    }, succeeds=False)
                assert failure["code"] == "BuildFailed", failure
                assert "mismatched types" in failure["message"] and "Region<" in failure["message"], failure
            for package in (reused, forwarded_reused):
                with run_timing.step("scenario", "reject reuse of moved managed handle"):
                    failure = client.call("build_package", {
                        "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                    }, succeeds=False)
                assert failure["code"] == "BuildFailed" and "use of moved value" in failure["message"], failure
            with run_timing.step("scenario", "reject raw field of returned handle"):
                failure = client.call("build_package", {
                    "snapshot_id": forwarded_raw["snapshot_id"], "target": "linux-x86_64",
                }, succeeds=False)
            assert failure["code"] == "BuildFailed" and "is private" in failure["message"], failure
    assert [package_bytes(package) for package in snapshots] == original


def check_region_factory(executable, root):
    factory_name = "package_region_factory"

    # The author and import blocks share the suite catalog; the factory key
    # keeps the provider publication distinct from the reads block, and the
    # factory package name is unique across the suite.
    with server(executable, root) as client:
        records, ids = author_reader(client, key="factory")
        workspace = client.call("create_package", {"name": factory_name, "language_version": EDITION})
        own = json.loads(managed_argument(ids, "owned"))
        option = json.dumps({"option": own}, sort_keys=True, separators=(",", ":"))
        signature = f"() -> {option}"

        def admission(right="4i64", domain="domain", revision="record", record="Ledger", mapping=ROLES):
            pairs = ", ".join(f'("{role}", "{member}")' for role, member in mapping.items())
            return f'''{{ region_admit("{ids[domain]}", "{ids[revision]}", record::{OWNER}::{record} {{
                left: record::{OWNER}::Account {{ balance: 9i64 }},
                right: record::{OWNER}::Account {{ balance: {right} }},
                spare: record::{OWNER}::Account {{ balance: 77i64 }},
            }}, [{pairs}]) }}'''

        changes = [
            version("1"), PLAIN,
            {"op": "pin_dependency", "name": OWNER, "version": records["version"], "expected_version": None},
        ]
        make = function("make", signature, admission())
        publish_make = publish_as("make")
        c_export = {"op": "put_export", "interface": local("make_api"),
                    "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_region_factory"}}
        for label, operations, message in (
            ("role-mapping", [function("make", signature, admission(mapping=SWAPPED))], "exact domain, record"),
            ("domain", [function("make", signature, admission(domain="different_domain"))], "exact domain, record"),
            ("record", [function("make", signature, admission(revision="similar", record="SimilarLedger"))],
             "exact domain, record"),
            ("computed-candidate", [function("make", signature, admission(right="2i64 + 2i64"))],
             "directly admit a complete I64 literal"),
            ("parameter", [function("make", f"(input: I64) -> {option}", admission())],
             "factory takes no parameters"),
            ("C-export", [make, *publish_make, c_export], "no supported C export representation"),
        ):
            with run_timing.step("scenario", f"reject factory {label}"):
                denied = client.call("apply_change_set", apply_request(
                    workspace["workspace_id"], 0, label, [*changes, *operations],
                ), succeeds=False)
            assert message in denied["message"], denied

        edited = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, "factory", [
                *changes, make, *publish_make,
                function("refuse", signature, admission(right="3i64")), *publish_as("refuse"),
            ],
        ))
        factory_ids = edited["identities"]
        node = read_object(client, f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{factory_ids['make']}")
        signature_hash = node["row"]["function_signature_hash"]
        factory = client.call("commit_workspace", scope(edited))

        def consumer(raw):
            name = "managed_factory_raw" if raw else "managed_factory_use"
            workspace = client.call("create_package", {"name": name, "language_version": EDITION})
            use = ("{ let _hidden = region.published; 0 }" if raw else
                   f"if {OWNER}::read_owned(region) == 9i64 {{ 0 }} else {{ 1 }}")
            body = f"""{{ if let Some(_) = {factory_name}::refuse() {{ return 2; }}
                match {factory_name}::make() {{ Some(region) => {use}, None => 3 }}
            }}"""
            edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "consumer", [
                version("1"), PLAIN,
                {"op": "pin_dependency", "name": OWNER, "version": records["version"], "expected_version": None},
                {"op": "pin_dependency", "name": factory_name, "version": factory["version"], "expected_version": None},
                function("main", "() -> ExitStatus", body), *publish_as("main"),
            ]))
            return client.call("commit_workspace", scope(edited)), edited["identities"]["main"]

        accepted, entry = consumer(False)
        hidden, _ = consumer(True)

    snapshots = [records, factory, accepted, hidden]
    original = [package_bytes(package) for package in snapshots]
    with server(executable, root) as client:
        with run_timing.step("scenario", "managed factory fresh import"):
            for package in snapshots:
                imported = client.call("import_package", {"path": package["package_path"]})
                assert imported["snapshot_id"] == package["snapshot_id"], imported
        uri = f"llmlang://snapshot/{accepted['snapshot_id']}/object"
        signature_row = read_object(client, f"{uri}/function_signatures/{signature_hash}")
        assert signature_row["row"]["function_signature_content"] == signature, signature_row
        for relation, pin in (("ManagedDomain", "domain"), ("Structure", "record")):
            assert any(edge["relation"] == relation and edge["uri"].endswith(ids[pin])
                       for edge in signature_row["outgoing"]), signature_row
        node = read_object(client, f"{uri}/functions/{entry}")
        assert {edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"] if edge["relation"] == "Callee"} == {
            factory_ids["make"], factory_ids["refuse"], ids["read_owned"],
        }, node

        for level in (0, 3):
            with run_timing.step("scenario", f"managed factory library build O{level}"):
                library = client.call("build_package", {
                    "snapshot_id": factory["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
                })
            assert set(library["exports"]) == {f"{factory_name}.make", f"{factory_name}.refuse"}, library
            with run_timing.step("scenario", f"managed factory consumer build O{level}"):
                built = client.call("build_package", {
                    "snapshot_id": accepted["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
                })
            with run_timing.step("scenario", f"managed factory some and none execution O{level}"):
                subprocess.run([built["artifact"]], check=True, timeout=10)
        with run_timing.step("scenario", "reject raw field of factory handle"):
            failure = client.call("build_package", {
                "snapshot_id": hidden["snapshot_id"], "target": "linux-x86_64",
            }, succeeds=False)
        assert failure["code"] == "BuildFailed" and "is private" in failure["message"], failure
    assert [package_bytes(package) for package in snapshots] == original

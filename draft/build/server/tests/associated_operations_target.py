"""Exercise qualified receiver operations and exact structure revisions."""

import json
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, read_object, scope, server


EDITION = "2.5.8.1.1"
OWNER = "ledger_ops"
STRUCTURE = f"{OWNER}.Entry"
ENTRY = f"Structure<{STRUCTURE}>"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}


def version(name, previous=None):
    return {"op": "set_version", "version": name, "expected_version": previous}


def borrow(kind, mode):
    return json.dumps({"borrow": mode, "type": kind}, separators=(",", ":"))


def function(name, signature, body, contract=None):
    return {"op": "put_function", "id": name, "signature": signature,
            "canonical_body": body, "provided_contract": contract or local("plain")}


def publish_as(name, interface_name=None, contract=None):
    return [
        {"op": "put_interface", "id": f"{name}_api", "name": interface_name or name,
         "public_contract": contract or local("plain")},
        {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
         "expected_implementation": None},
    ]


def record(name, fields, previous=None):
    return [
        {"op": "put_structure", "id": name, "name": STRUCTURE, "parents": [], "fields": fields,
         "copy_policy": "forbidden"},
        {"op": "bind_structure", "name": STRUCTURE, "structure": local(name), "expected_structure": previous},
    ]


def check_associated_operations(executable, root):
    # The author, consumer, and roundtrip blocks share the suite catalog; the
    # imports of just-published packages are idempotent there.
    with server(executable, root) as client:
        v1, ids = author_first_version(client)
        v2 = author_new_revision(client, v1, ids)
    before = [package_bytes(snapshot) for snapshot in (v1, v2)]
    with server(executable, root) as fresh:
        for snapshot in (v1, v2):
            loaded = fresh.call("import_package", {"path": snapshot["package_path"]})
            assert loaded["snapshot_id"] == snapshot["snapshot_id"]
        snapshot = author_success(fresh, v1, ids)
        before_dot = package_bytes(snapshot)
        with server(executable, root) as loaded:
            for package in (v1, snapshot):
                restored = loaded.call("import_package", {"path": package["package_path"]})
                assert restored["snapshot_id"] == package["snapshot_id"]
            for optimize in (False, True):
                output = loaded.call("build_package", {
                    "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
                subprocess.run([output["artifact"]], check=True, timeout=10)
        assert before_dot == package_bytes(snapshot)
        check_bad_calls(fresh, v1, v2)
        reject_namespace_collision(fresh, v1)
    assert before == [package_bytes(snapshot) for snapshot in (v1, v2)]
    check_scoped_structures(executable, root)
    check_bound_method_scheduling(executable, root)


def check_bound_method_scheduling(executable, root):
    from atomic_builtins import publish

    owner = "callback_effects"
    entry = f"{owner}.Entry"
    receiver = borrow(f"Structure<{entry}>", "shared")

    def invoke(operation):
        return f"""{{ let entry = record::{owner}::Entry {{ value: 7i64 }};
            let bound = bind_method(&entry, "{operation}");
            call_bound(bound)
        }}"""

    with server(executable, root) as client:
        builtin = publish(client.call, host_threads=True, pinned_fiber=True, blocking_offload=True)
        workspace = client.call("create_package", {"name": owner, "language_version": EDITION})
        workspace_id = workspace["workspace_id"]
        edited = client.call("apply_change_set", apply_request(workspace_id, 0, "bound-method-effects", [
            version("1"), PLAIN,
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            {"op": "put_structure", "id": "entry", "name": entry, "parents": [],
             "fields": [{"name": "value", "type": "I64"}], "copy_policy": "forbidden"},
            {"op": "bind_structure", "name": entry, "structure": local("entry"), "expected_structure": None},
            function("read", f"safe (self: {receiver}) -> I64", "{ self.value }"),
            *publish_as("read", f"{entry}.read"),
            function("blocking_read", f"safe (self: {receiver}) -> I64", "{ callback_effects::join_worker() }"),
            *publish_as("blocking_read", f"{entry}.blocking_read"),
            function("join_worker", "() -> I64", """{
                match builtin::thread_spawn_i64(move || 23i64) {
                    Ok(worker) => match builtin::thread_join_i64(worker) {
                        Ok(value) => value,
                        Err(_) => -1i64,
                    },
                    Err(_) => -2i64,
                }
            }"""), *publish_as("join_worker"),
            function("host_bound", "() -> I64", invoke("blocking_read")), *publish_as("host_bound"),
            function("stackless", "async () -> I64", invoke("read")), *publish_as("stackless"),
            function("fiber", "() -> I64 effects(suspends)", invoke("read")), *publish_as("fiber"),
            function("offload", "async () -> I64", """{
                match builtin::task_offload_i64(move || callback_effects::host_bound()).await {
                    Some(receipt) => receipt.value,
                    None => -3i64,
                }
            }"""), *publish_as("offload"),
            function("main", "() -> ExitStatus", """{
                if callback_effects::host_bound() != 23i64 { return 1; }
                match builtin::task_run_fiber_pair_i64(|| callback_effects::fiber(), callback_effects::stackless()) {
                    Some(pair) if pair.first == 7i64 && pair.second == 7i64 => {},
                    _ => return 2,
                }
                match builtin::task_run_pair_i64(callback_effects::offload(), callback_effects::stackless()) {
                    Some(pair) if pair.first == 23i64 && pair.second == 7i64 => 0,
                    _ => 3,
                }
            }"""), *publish_as("main"),
        ]))
        revision = edited["revision"]
        for label, signature in [
            ("stackless-bound-blocking", "async () -> I64"),
            ("stackful-bound-blocking", "() -> I64 effects(suspends)"),
        ]:
            error = client.call("apply_change_set", apply_request(workspace_id, revision, label, [
                function("bad", signature, invoke("blocking_read"), edited["identities"]["plain"]),
            ]), succeeds=False)
            assert "thread_block" in error["message"], error
            assert ("callback_effects::Entry::blocking_read -> callback_effects::join_worker"
                    " -> builtin::thread_join_i64") in error["message"], error
            assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == revision

        published = client.call("commit_workspace", scope(edited))
        artifact = client.call("build_package", {
            "snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
        })
        subprocess.run([artifact["artifact"]], check=True, timeout=10)


def check_scoped_structures(executable, root):
    owner = "scoped_records"
    name = f"{owner}.Entry"
    kind = f"Structure<{name}>"
    linux = {"arch": "x86_64", "os": "linux"}
    windows = {"arch": "x86_64", "os": "windows"}

    def structure(id, field, target):
        return [
            {"op": "put_structure", "id": id, "name": name, "parents": [],
             "fields": [{"name": field, "type": "I32"}], "copy_policy": "forbidden"},
            {"op": "bind_structure", "name": name, "structure": local(id),
             "expected_structure": None, **target},
        ]

    make_api, make_binding = publish_as("make")
    main_api, main_binding = publish_as("main")
    read_api, read_binding = publish_as("linux_read", f"{name}.read")
    slice_kind = {"slice": "U8"}
    changes = [
        version("1"), PLAIN,
        *structure("entry_linux", "linux_value", linux),
        *structure("entry_windows", "windows_value", {"os": "windows"}),
        {**function("make", f"(bytes: {borrow(slice_kind, 'shared')}) -> Result<{kind},I32>",
                    f"{{ Ok(record::{owner}::Entry {{ linux_value: bytes[0] as I32 }}) }}"), **linux},
        make_api, {**make_binding, **linux},
        {**function("linux_read", f"(self: {borrow(kind, 'shared')}) -> I32",
                    "{ self.linux_value }"), **linux},
        {**function("windows_read", f"(self: {borrow(kind, 'shared')}) -> I32",
                    "{ self.windows_value }"), **windows},
        read_api, {**read_binding, **linux},
        {**read_binding, "implementation": local("windows_read"), **windows},
        {**function("main", "() -> ExitStatus", f"""{{
            match {owner}::make(&[7u8]) {{
                Ok(entry) => entry.read() - 7i32,
                Err(code) => code,
            }}
        }}"""), **linux},
        main_api, {**main_binding, **linux},
    ]
    # The scoped-records author and import blocks also share the suite catalog;
    # the scoped_records publication is unique there.
    with server(executable, root) as client:
        ws = client.call("create_package", {"name": owner, "language_version": EDITION})["workspace_id"]
        rejected = client.call("apply_change_set", apply_request(ws, 0, "missing default", [
            version("1"), PLAIN, *structure("entry_linux", "linux_value", linux),
            function("portable", f"(entry: {kind}) -> I32", "{ entry.linux_value }"),
        ]), succeeds=False)
        assert "no selected structure" in rejected["message"], rejected
        edited = client.call("apply_change_set", apply_request(ws, 0, "scoped", changes))
        snapshot = client.call("commit_workspace", scope(edited))
    with server(executable, root) as client:
        restored = client.call("import_package", {"path": snapshot["package_path"]})
        built = client.call("build_package", {
            "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64",
        })
        subprocess.run([built["artifact"]], check=True, timeout=10)


def package_bytes(snapshot):
    return {path.name: path.read_bytes() for path in Path(snapshot["package_path"]).iterdir() if path.is_file()}


def author_first_version(client):
    workspace = client.call("create_package", {"name": OWNER, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    layout = record("entry", [{"name": "amount", "type": "I64"}])
    for label, operations, diagnostic in (
        ("missing-type", [
            function("read", "() -> I64", "{ return 15i64; }"),
            *publish_as("read", f"{STRUCTURE}.read"),
        ], "requires a selected structure"),
        ("missing-self", [*layout,
            function("read", f"(entry: {borrow(ENTRY, 'shared')}) -> I64", "{ entry.amount }"),
            *publish_as("read", f"{STRUCTURE}.read"),
        ], "requires a first self parameter"),
        ("late-self", [*layout,
            function("read", f"(other: I64, self: {ENTRY}) -> I64", "{ self.amount }"),
        ], "self must be the first parameter"),
        ("foreign-name", [
            function("read", "() -> I64", "{ return 15i64; }"),
            *publish_as("read", "other.Entry.read"),
        ], "export must belong to the package namespace"),
    ):
        rejected = client.call("apply_change_set", apply_request(workspace_id, 0, label, [
            version("1"), PLAIN, *operations,
        ]), succeeds=False)
        assert diagnostic in rejected["message"], rejected
        assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == 0

    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "entry", [
        version("1"), PLAIN, *layout,
        function("make", f"(amount: I64) -> {ENTRY}",
                 f"{{ record::{OWNER}::Entry {{ amount: amount }} }}"),
        *publish_as("make"),
        {"op": "put_structure", "id": "wrapper", "name": f"{OWNER}.Wrapper", "parents": [],
         "fields": [{"name": "entry", "type": {"struct_impl_hash": local("entry")}}],
         "copy_policy": "forbidden"},
        {"op": "bind_structure", "name": f"{OWNER}.Wrapper", "structure": local("wrapper"),
         "expected_structure": None},
        function("make_seen", f"(self: {borrow(ENTRY, 'exclusive')}) -> {ENTRY}", f"""{{
            self.amount = self.amount + 1i64;
            record::{OWNER}::Entry {{ amount: self.amount }}
        }}"""),
        *publish_as("make_seen"),
        function("read", f"(self: {borrow(ENTRY, 'shared')}) -> I64", """{
            let __llmlang_self = 0i64;
            self.amount + __llmlang_self
        }"""),
        *publish_as("read", f"{STRUCTURE}.read"),
        function("add", f"(self: {borrow(ENTRY, 'exclusive')}, amount: I64) -> I64",
                 "{ self.amount = self.amount + amount; self.amount }"),
        *publish_as("add", f"{STRUCTURE}.add"),
        function("encode", f"(self: {borrow(ENTRY, 'exclusive')}, first: I64, second: I64) -> I64",
                 "{ self.amount * 1000000i64 + first * 1000i64 + second }"),
        *publish_as("encode", f"{STRUCTURE}.encode"),
        function("take", f"(self: {ENTRY}) -> I64",
                 "{ self.amount = self.amount + 1i64; self.amount }"),
        *publish_as("take", f"{STRUCTURE}.take"),
        function("unsafe_read", f"(self: {borrow(ENTRY, 'shared')}) -> I64",
                 "{ unsafe { self.amount } }"),
        *publish_as("unsafe_read", f"{STRUCTURE}.unsafe_read"),
    ]))
    ids = edited["identities"]
    different = client.call("apply_change_set", apply_request(workspace_id, edited["revision"],
                            "target-mode", [
        function("owned_read", f"(self: {ENTRY}) -> I64", "{ self.amount }", ids["plain"]),
        {"op": "bind", "interface": ids["read_api"], "implementation": local("owned_read"),
         "expected_implementation": None, "arch": "x86_64", "os": "linux"},
    ]), succeeds=False)
    assert "associated operation types" in different["message"], different
    return client.call("commit_workspace", scope(edited)), ids


def author_new_revision(client, v1, ids):
    workspace = client.call("open_workspace", {"snapshot_id": v1["snapshot_id"]})
    ws = workspace["workspace_id"]
    revised = record("entry_v2", [{"name": "amount", "type": "I64"}, {"name": "fee", "type": "I64"}], ids["entry"])
    rejected = client.call("apply_change_set", apply_request(ws, workspace["revision"], "stale-provider", [
        version("2", "1"), *revised,
    ]), succeeds=False)
    assert "requires the selected structure revision for self" in rejected["message"], rejected
    edited = client.call("apply_change_set", apply_request(ws, workspace["revision"], "new-provider", [
        version("2", "1"), *revised,
        function("read_v2", f"(self: {borrow(ENTRY, 'shared')}) -> I64",
                 "{ self.amount - self.fee }", ids["plain"]),
        {"op": "bind", "interface": ids["read_api"], "implementation": local("read_v2"),
         "expected_implementation": ids["read"]},
        *({"op": "unbind", "name": f"{STRUCTURE}.{name}", "expected_implementation": ids[name]}
          for name in ("add", "encode", "take", "unsafe_read")),
    ]))
    return client.call("commit_workspace", scope(edited))


def consumer_changes(client, name, dependency, body):
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    changes = [version("1"), PLAIN,
               {"op": "pin_dependency", "name": OWNER, "version": dependency["version"],
                "expected_version": None},
               function("main", "() -> ExitStatus", body), *publish_as("main")]
    return workspace, changes


def author_success(client, v1, ids):
    workspace, changes = consumer_changes(client, "associated_success", v1, f"""{{
        let mut first = {OWNER}::make(7i64);
        let second: record::{OWNER}::Entry = {OWNER}::make(7i64);
        if dot_via_self(&mut first, 10i64) != 17i64 {{ return 1; }}
        if {OWNER}::Entry::read(&first) != 17i64 {{ return 2; }}
        if second.read() != 7i64 {{ return 3; }}
        if {OWNER}::make_seen(&mut first).take() != 19i64 {{ return 4; }}
        if first.read() != 18i64 {{ return 5; }}
        let borrowed = &mut first;
        if borrowed.add(1i64) != 19i64 || borrowed.read() != 19i64 {{ return 6; }}
        let mut counter = {OWNER}::make(7i64);
        if {OWNER}::make_seen(&mut counter).add(counter.read()) != 16i64 {{ return 7; }}
        if counter.read() != 8i64 {{ return 8; }}
        if explicit_read(&second) != dot_read(&second) {{ return 9; }}
        let wrapper = record::{OWNER}::Wrapper {{ entry: {OWNER}::make(31i64) }};
        if wrapper.entry.read() != 31i64 {{ return 10; }}
        let mut a = {OWNER}::make(2i64);
        let mut b = {OWNER}::make(7i64);
        {{
            let mut add_a = bind_method(a, "add");
            let mut add_b = bind_method(&mut b, "add");
            if call_bound(add_a, 3i64) != 5i64 {{ return 11; }}
            if call_bound(add_b, 0i64) != 7i64 {{ return 12; }}
            if call_bound(add_a, 4i64) != 9i64 {{ return 13; }}
        }}
        let read_a = bind_method(&a, "read");
        let read_a_again = bind_method(a, "read");
        if call_bound(read_a) != 9i64 || call_bound(read_a_again) != 9i64 {{ return 14; }}
        if call_bound(bind_method(b, "take")) != 8i64 {{ return 15; }}
        let take_observed = bind_method({OWNER}::make_seen(&mut counter), "take");
        if counter.read() != 9i64 {{ return 16; }}
        if call_bound(take_observed) != 10i64 || counter.read() != 9i64 {{ return 17; }}
        if bound_read(&second) != dot_read(&second) {{ return 18; }}
        if evaluate_dot() != 2023234i64 {{ return 19; }}
        if evaluate_qualified() != 2023234i64 {{ return 20; }}
        0
    }}""")
    signature = f"(value: {borrow(ENTRY, 'shared')}) -> I64"
    changes.extend([
        function("explicit_read", signature, f"{{ {OWNER}::Entry::read(value) }}"), *publish_as("explicit_read"),
        function("dot_read", signature, "{ value.read() }"), *publish_as("dot_read"),
        function("bound_read", signature, '{ let bound = bind_method(value, "read"); call_bound(bound) }'),
        *publish_as("bound_read"),
        function("dot_via_self", f"(self: {borrow(ENTRY, 'exclusive')}, amount: I64) -> I64",
                 "{ self.add(amount) }"), *publish_as("dot_via_self"),
    ])
    changes.extend([
        function("mark_argument", f"(trace: {borrow(ENTRY, 'exclusive')}, digit: I64) -> I64",
                 "{ trace.amount = trace.amount * 10i64 + digit; trace.amount }"),
        *publish_as("mark_argument"),
    ])
    # The receiver changes 1 to 2, then the arguments append 3 and 4.
    receiver = f"{OWNER}::make_seen(&mut trace)"
    args = "mark_argument(&mut trace, 3i64), mark_argument(&mut trace, 4i64)"
    for name, call in (
        ("evaluate_dot", f"{receiver}.encode({args})"),
        ("evaluate_qualified", f"{OWNER}::Entry::encode(&mut {receiver}, {args})"),
    ):
        changes.extend([
            function(name, "() -> I64", f"""{{
                let mut trace = {OWNER}::make(1i64);
                let result = {call};
                if trace.amount != 234i64 {{ return -1i64; }}
                result
            }}"""),
            *publish_as(name),
        ])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "methods", changes))
    main = edited["identities"]["main"]
    node = read_object(client, f'llmlang://workspace/{workspace["workspace_id"]}/object/functions/{main}')
    observed = {edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"]}
    assert {ids["read"], ids["add"], ids["take"], ids["make_seen"], ids["plain"],
            edited["identities"]["dot_via_self"]} <= observed, node
    edges = []
    for name in ("explicit_read", "dot_read", "bound_read"):
        implementation = edited["identities"][name]
        node = read_object(client, f'llmlang://workspace/{workspace["workspace_id"]}/object/functions/{implementation}')
        edges.append({edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"]})
    assert edges[0] == edges[1] == edges[2] and {ids["read"], ids["plain"]} <= edges[0], edges
    snapshot = client.call("commit_workspace", scope(edited))
    obligations = json.loads((Path(snapshot["package_path"]) / "verification_obligations.json").read_text())
    expected_calls = {(callee, ids["plain"]) for callee in (
        ids["make"], ids["make_seen"], ids["encode"], edited["identities"]["mark_argument"],
    )}
    for name in ("evaluate_dot", "evaluate_qualified"):
        calls = {
            (row["calleeImplHash"], row["callerRequiredContractHash"])
            for row in obligations
            if row["kind"] == "call_compatibility" and row["callerImplHash"] == edited["identities"][name]
        }
        assert calls == expected_calls, (name, calls, expected_calls)
    return snapshot


def check_bad_calls(client, v1, v2):
    for name, dependency, body, diagnostic in (
        ("associated_stale", v2, f"{{ {OWNER}::Entry::read(&{OWNER}::make(1i64)); 0 }}", "mismatched types"),
        ("associated_shared", v1,
         f"{{ let value = {OWNER}::make(1i64); {OWNER}::Entry::add(&value, 1i64); 0 }}", "mismatched types"),
        ("associated_moved", v1,
         f"{{ let value = {OWNER}::make(1i64); {OWNER}::Entry::take(value); {OWNER}::Entry::read(&value); 0 }}",
         "borrow of moved value"),
        ("bound_escape", v1, f"""{{
            let bound = bind_method({OWNER}::make(1i64), "read");
            call_bound(bound);
            0
        }}""", "temporary value dropped while borrowed"),
        ("bound_consumed", v1, f"""{{
            let bound = bind_method({OWNER}::make(1i64), "take");
            call_bound(bound);
            call_bound(bound);
            0
        }}""", "use of moved value"),
    ):
        workspace, changes = consumer_changes(client, name, dependency, body)
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, changes))
        committed = client.call("commit_workspace", scope(edited))
        rejected = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert diagnostic in rejected["message"], rejected
    for name, dependency, body, diagnostic in (
        ("stale_dot", v2, f"{{ {OWNER}::make(1i64).read(); 0 }}", "selected structure revision"),
        ("wrong_dot_borrow", v1,
         f"{{ let entry = {OWNER}::make(1i64); (&entry).add(2i64); 0 }}", "compatible receiver borrow or owner"),
        ("wrong_bound_borrow", v1,
         f'{{ let entry = {OWNER}::make(1i64); bind_method(&entry, "add"); 0 }}',
         "compatible receiver borrow or owner"),
        ("stale_bound", v2, f'{{ bind_method({OWNER}::make(1i64), "read"); 0 }}',
         "selected structure revision"),
        ("invalid_bound_call", v1, "{ call_bound(|| 1i64); 0 }", "requires a local bound method value"),
        ("malformed_bound_call", v1, "{ call_bound(bind_method()); 0 }",
         "bind_method requires a receiver and an operation string"),
        ("bad_bound_arity", v1,
         f'{{ let bound = bind_method({OWNER}::make(1i64), "take"); call_bound(bound, 1i64); 0 }}',
         "wrong argument count for bound method"),
        ("unsafe_bound", v1,
         f'{{ let entry = {OWNER}::make(1i64); unsafe {{ bind_method(entry, "unsafe_read"); }} 0 }}',
         "unsafe functions require an unsafe block"),
        ("dot_shadow", v1, f"""{{
            let entry = {OWNER}::make(1i64);
            if let Some(entry) = Some(2i64) {{ entry.read(); }}
            0
        }}""", "requires a known record receiver type"),
    ):
        workspace, changes = consumer_changes(client, name, dependency, body)
        rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, changes),
                               succeeds=False)
        assert diagnostic in rejected["message"], rejected
    workspace, changes = consumer_changes(client, "associated_unqualified", v1, f"""{{
        let value = {OWNER}::make(1i64);
        read(&value);
        0
    }}""")
    error = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "short-name", changes),
                        succeeds=False)
    assert "has no interface: read" in error["message"], error


def reject_namespace_collision(client, v1):
    conflicting = client.call("create_package", {"name": STRUCTURE, "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(conflicting["workspace_id"], 0, "collision", [
        version("1"), PLAIN, function("read", "() -> I64", "{ return 19i64; }"), *publish_as("read"),
    ]))
    published = client.call("commit_workspace", scope(edited))
    workspace, changes = consumer_changes(client, "associated_ambiguous", v1, f"""{{
        let value = {OWNER}::make(1i64);
        {OWNER}::Entry::read(&value);
        0
    }}""")
    error = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "ambiguous", [
        *changes,
        {"op": "pin_dependency", "name": STRUCTURE, "version": published["version"],
         "expected_version": None},
    ]), succeeds=False)
    assert "ambiguous native dependency interface" in error["message"], error

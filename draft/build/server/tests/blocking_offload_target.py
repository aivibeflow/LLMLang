"""Drive a blocking C failure alongside a stackless sibling after fresh import."""

import os
from pathlib import Path
import subprocess

from libc_fixtures import EDITION, load_libc
from associated_operations_target import borrow, publish_as
from c_import_target import binding, declaration, make_archive
from local_tasks_target import bind, function
from mcp_e2e import apply_request, local, scope, server
from run_timing import step


def check_effect_reselection(client, opened, ids, scheduling, *, cleanup):
    provider, caller, signature, body = (
        ("release_value", "ordinary_dispose", "() -> I64", "{ return 11; }") if cleanup else
        ("selected", "forward", "(value: I64) -> I64", "{ return value; }")
    )
    original = ids[provider]
    changed = client.call("apply_change_set", apply_request(
        opened["workspace_id"], opened["revision"], "safe-reselection", [
            {"op": "set_version", "version": "safe-reselection", "expected_version": "1"},
            {"op": "put_contract", "id": "plain", "rules": []},
            function("replacement", signature, body),
            {"op": "bind", "interface": ids[provider + "_api"], "implementation": local("replacement"),
             "expected_implementation": original},
        ],
    ))
    replacement = changed["identities"]["replacement"]
    assert replacement != original
    response = client.call("verify_workspace", scope(changed))
    assert response["report"]["ok"], response["report"]
    fresh = response["scheduling_projection"]
    assert fresh["context"] != scheduling["context"]
    row = fresh["functions"][ids[caller]]
    assert [pin for _, pin in row["inline"]] == [replacement]
    assert row["known_may_mask"] == row["unknown_mask"] == 0
    assert scheduling["functions"][ids[caller]]["pins"] != row["pins"]
    if cleanup:
        assert fresh["functions"][ids["clean"]]["unknown_mask"] == 0
        assert scheduling["functions"][ids["clean"]]["unknown_mask"] == 9
    return fresh["context"]


def check_submitted_callback_blocking(client, builtin, *, extended=False):
    workspace = client.call("create_package", {"name": "task_callback", "language_version": EDITION})
    workspace_id = workspace["workspace_id"]

    def function(name, signature, body):
        return {"op": "put_function", "id": name, "signature": signature,
                "canonical_body": body, "provided_contract": local("plain")}

    def bind(name):
        return [
            {"op": "put_interface", "id": f"{name}_api", "name": name, "public_contract": local("plain")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ]

    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "task-callback", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        function("apply", "async <T>(callback: Callable<T,I64>, value: T) -> I64", "{ callback(value) }"),
        *bind("apply"),
        function("ordinary", "safe (value: I64) -> I64", "{ return value; }"), *bind("ordinary"),
        function("blocking", "(value: I64) -> I64", """{
            match builtin::thread_spawn_i64(move || value) {
                Ok(worker) => match builtin::thread_join_i64(worker) {
                    Ok(result) => result,
                    Err(_) => -1i64,
                },
                Err(_) => -2i64,
            }
        }"""), *bind("blocking"),
        function("selected", "(value: I64) -> I64", "{ task_callback::ordinary(value) }"), *bind("selected"),
        function("selected_blocking", "(value: I64) -> I64", "{ task_callback::blocking(value) }"),
        function("forward", "(value: I64) -> I64", "{ task_callback::selected(value) }"), *bind("forward"),
        *([function("entry", "() -> I64 effects(suspends)", "{ 5i64 }"), *bind("entry"),
           function("movable", "() -> I64 effects(suspends, movable)", "{ 7i64 }"), *bind("movable")]
          if extended else []),
        function("offloaded", "async () -> I64", """{
            let _ = task_callback::apply(move |value| task_callback::blocking(value), 29i64);
            let inline_result = task_callback::apply(move |value| task_callback::ordinary(value), 17i64).await;
            if inline_result != 17i64 { return -4i64; }
            match builtin::task_offload_i64(move || task_callback::blocking(31i64)).await {
                Some(receipt) => receipt.value,
                None => -3i64,
            }
        }"""), *bind("offloaded"),
        function("main", "() -> ExitStatus", """{
            if task_callback::blocking(23i64) != 23i64 { return 1; }
            let _cold = task_callback::apply(move |value| task_callback::blocking(value), 29i64);
            let first_control = builtin::task_cancel_new();
            let second_control = builtin::task_cancel_new();
            let first_task = task_callback::apply(move |value| task_callback::blocking(value), 29i64);
            let first_task = task_callback::apply(move |value| task_callback::forward(value), 17i64);
            let moved = first_task;
            let cancelled = builtin::task_cancel_new();
            let sibling = builtin::task_cancel_new();
            let cold = task_callback::apply(move |value| task_callback::ordinary(value), 37i64);
            if !builtin::task_cancel(&cancelled) { return 4; }
            let transfer = cold;
            match builtin::task_run_cancellable_pair_i64(
                &cancelled, transfer, &sibling, task_callback::offloaded()
            ) {
                Some(pair) if pair.first == None && pair.second == Some(31i64) => (),
                _ => return 5,
            }
            if builtin::task_cancel(&sibling) { return 6; }
            let mut iteration = 0u32;
            while iteration < 2u32 {
                let next = task_callback::apply(move |v| task_callback::ordinary(v), 41i64);
                let peer = task_callback::offloaded();
                if iteration == 1u32 {
                    let moved_next = next;
                    match builtin::task_run_pair_i64(moved_next, peer) {
                        Some(pair) if pair.first == 41i64 && pair.second == 31i64 => (),
                        _ => return 7,
                    }
                    break;
                }
                match builtin::task_run_pair_i64(next, peer) {
                    Some(pair) if pair.first == 41i64 && pair.second == 31i64 => (),
                    _ => return 8,
                }
                iteration = iteration + 1u32;
            }
            let bound = task_callback::ordinary(3i64);
            let mut visits = 0i64;
            for outer in 0i64..bound {
                let pending = task_callback::apply(move |v| task_callback::ordinary(v), outer);
                let mut inner = 0i64;
                while inner < bound {
                    inner = inner + 1i64;
                    if inner == 1i64 { continue; }
                    let partner = task_callback::offloaded();
                    match outer {
                        0i64 => {
                            let first = pending;
                            match builtin::task_run_pair_i64(first, partner) {
                                Some(pair) if pair.first == outer && pair.second == 31i64 => (),
                                _ => return 9,
                            }
                            visits = visits + 1i64;
                            break;
                        }
                        _ => (),
                    }
                    let last = pending;
                    match builtin::task_run_pair_i64(last, partner) {
                        Some(pair) if pair.first == outer && pair.second == 31i64 => (),
                        _ => return 10,
                    }
                    visits = visits + 1i64;
                    break;
                }
            }
            if visits != bound { return 11; }
            let once = task_callback::offloaded();
            for index in 0i64..bound {
                if index < 2i64 { continue; }
                match builtin::task_run_pair_i64(once, task_callback::offloaded()) {
                    Some(pair) if pair.first == 31i64 && pair.second == 31i64 => (),
                    _ => return 12,
                }
                break;
            }
            let again = moved;
            match builtin::task_run_cancellable_pair_i64(
                &first_control, again, &second_control, task_callback::offloaded()
            ) {
                Some(pair) if pair.first == Some(17i64) && pair.second == Some(31i64) => (),
                _ => return 3,
            }
            match builtin::task_run_pair_i64(
                task_callback::apply(move |value| task_callback::ordinary(value), 17i64),
                task_callback::offloaded()
            ) {
                Some(pair) if pair.first == 17i64 && pair.second == 31i64 => 0,
                _ => 2,
            }
        }"""), *bind("main"),
    ]))
    refusals = {}
    invalid = function("invalid_driver", "() -> Unit", """{
        builtin::task_run_pair_i64(
            task_callback::apply(move |value| task_callback::blocking(value), 23i64),
            task_callback::apply(move |value| task_callback::ordinary(value), 17i64)
        );
    }""")
    invalid["provided_contract"] = edited["identities"]["plain"]
    rejected = client.call("apply_change_set", apply_request(
        workspace_id, edited["revision"], "blocking-task-callback", [invalid],
    ), succeeds=False)
    refusals["direct"] = rejected
    assert "thread_block" in rejected["message"], rejected
    assert ("task_callback::apply callback -> task_callback::blocking"
            " -> builtin::thread_join_i64") in rejected["message"], rejected
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == edited["revision"]

    blocking_task = "task_callback::apply(move |value| task_callback::blocking(value), 23i64)"
    nonblocking_task = "task_callback::apply(move |value| task_callback::ordinary(value), 17i64)"
    for slot, (first, second) in enumerate([
        (blocking_task, nonblocking_task), (nonblocking_task, blocking_task),
    ], start=1):
        cancellable = function("invalid_cancellable", "() -> Unit", f"""{{
            let first_control = builtin::task_cancel_new();
            let second_control = builtin::task_cancel_new();
            builtin::task_run_cancellable_pair_i64(&first_control, {first}, &second_control, {second});
        }}""")
        cancellable["provided_contract"] = edited["identities"]["plain"]
        rejected_cancellable = client.call("apply_change_set", apply_request(
            workspace_id, edited["revision"], f"blocking-cancellable-callback-{slot}", [cancellable],
        ), succeeds=False)
        refusals[f"cancellable-{slot}"] = rejected_cancellable
        assert "thread_block" in rejected_cancellable["message"], rejected_cancellable
        assert ("task_callback::apply callback -> task_callback::blocking"
                " -> builtin::thread_join_i64") in rejected_cancellable["message"], rejected_cancellable
        assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == edited["revision"]

    for executor, driver in [
        ("pair", "builtin::task_run_pair_i64(task_callback::offloaded(), local_task)"),
        ("cancellable", """builtin::task_run_cancellable_pair_i64(
            &first_control, task_callback::offloaded(), &second_control, local_task)"""),
    ]:
        controls = ("let first_control = builtin::task_cancel_new(); "
                    "let second_control = builtin::task_cancel_new();") if executor == "cancellable" else ""
        aliased = function("invalid_local", "() -> Unit", f"""{{
            {controls}
            let local_task = {blocking_task};
            let _ = {driver};
        }}""")
        aliased["provided_contract"] = edited["identities"]["plain"]
        rejected_local = client.call("apply_change_set", apply_request(
            workspace_id, edited["revision"], f"blocking-local-callback-{executor}", [aliased],
        ), succeeds=False)
        refusals[f"local-{executor}"] = rejected_local
        assert "thread_block" in rejected_local["message"], rejected_local
        assert ("task_callback::apply callback -> task_callback::blocking"
                " -> builtin::thread_join_i64") in rejected_local["message"], rejected_local
        assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == edited["revision"]

    def refuse(label, body, reason, signature="() -> Unit"):
        op = function("invalid_transfer", signature, "{ " + body + " }")
        op["provided_contract"] = edited["identities"]["plain"]
        error = client.call("apply_change_set", apply_request(
            workspace_id, edited["revision"], "transfer-" + label, [op],
        ), succeeds=False)
        assert reason in error["message"], (label, error)
        refusals[label] = error
        assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == edited["revision"]

    prefix = f"let cold = {blocking_task}; let moved = cold; let peer = task_callback::offloaded(); "
    refuse("moved", prefix + "let again = moved; builtin::task_run_pair_i64(peer, again);",
           "task_callback::apply callback -> task_callback::blocking -> builtin::thread_join_i64")
    refuse("duplicate", prefix + "builtin::task_run_pair_i64(moved, moved);", "already moved")
    refuse("old", prefix + "builtin::task_run_pair_i64(cold, peer);", "already moved")
    refuse("borrow", prefix + "let bad = &moved;", "requires a move")
    refuse("opaque", prefix.replace("task_callback::blocking(value)", "{ task_callback::blocking(value) }")
           + "builtin::task_run_pair_i64(moved, peer);", "thread_block")
    refuse("cancelled", prefix + """
        let first = builtin::task_cancel_new();
        let second = builtin::task_cancel_new();
        builtin::task_cancel(&first);
        builtin::task_run_cancellable_pair_i64(&first, moved, &second, peer);
    """, "task_callback::apply callback -> task_callback::blocking -> builtin::thread_join_i64")

    refuse("plain-reuse", "let cold = task_callback::offloaded(); let moved = cold; "
           "builtin::task_run_pair_i64(cold, moved);", "already moved")
    refuse("branch-reuse", prefix.replace("::blocking", "::ordinary")
           + "if flag { builtin::task_run_pair_i64(moved, peer); } builtin::task_run_pair_i64(moved, peer);",
           "already moved", "(flag: Bool) -> Unit")
    refuse("wrapped", "let cold = { " + blocking_task + " }; "
           "builtin::task_run_pair_i64(cold, task_callback::offloaded());", "thread_block")
    for mode, signature in [
        ("async", "async <T>(callback: Callable<T,I64>, value: T) -> I64"),
        ("fiber", "(callback: Callable<I64,I64>, value: I64) -> I64 effects(suspends)"),
    ]:
        refuse("opaque-" + mode, "let result = callback(value); result",
               "cannot establish the effect bound", signature)
    refuse("loop-reuse", prefix.replace("::blocking", "::ordinary")
           + "let mut i = 0u32; while i < 2u32 { builtin::task_run_pair_i64(moved, peer); i = i + 1u32; }",
           "loop backedge")
    refuse("loop-blocking", "let mut i = 0u32; while i < 2u32 { " + prefix
           + "builtin::task_run_pair_i64(moved, peer); i = i + 1u32; }",
           "task_callback::apply callback -> task_callback::blocking -> builtin::thread_join_i64")
    refuse("loop-capture", prefix.replace("::blocking", "::ordinary")
           + "builtin::thread_spawn_i64(move || { builtin::task_run_pair_i64(moved, peer); 0i64 });",
           "implicit closure capture")
    live = prefix.replace("::blocking", "::ordinary")
    submit = "builtin::task_run_pair_i64(moved, peer); "
    dynamic = "(bound: I64) -> Unit"
    refuse("dynamic-continue", live + "for i in 0i64..bound { if i > 1i64 { " + submit
           + "continue; } }", "loop backedge", dynamic)
    refuse("dynamic-break-reuse", live + "for i in 0i64..bound { " + submit + "break; } " + submit,
           "already moved", dynamic)
    refuse("nested-backedge", live + "for i in 0i64..bound { while i > 0i64 { " + submit
           + "break; } }", "loop backedge", dynamic)
    refuse("match-reuse", live + "match bound { 1i64 => { " + submit + "}, _ => (), } " + submit,
           "already moved", dynamic)
    refuse("guard-move", live + "match bound { 1i64 if { " + submit + "false } => (), _ => { " + submit
           + "} }", "already moved", dynamic)
    refuse("nested-block", "for i in 0i64..bound { while i > 0i64 { " + prefix + submit
           + "break; } }", "task_callback::apply callback -> task_callback::blocking", dynamic)
    refuse("early-double", live + "while bound > 0i64 { " + submit + submit + "return; }",
           "already moved", dynamic)
    refuse("reawait", "let cold = task_callback::offloaded(); let first = cold.await; cold.await",
           "already moved", "async () -> I64")
    refuse("loop-suspend", "for i in 0i64..bound { builtin::task_yield().await; }",
           "await", dynamic)
    refuse("nested-thread-block", "for i in 0i64..bound { while i > 0i64 { "
           "task_callback::forward(i); task_callback::blocking(i); break; } }",
           "thread_block", "async (bound: I64) -> Unit")
    if extended:
        for operation, arguments in [
            ("run_movable", "moved"),
            ("run_movable_pair", "peer, moved"),
            ("run_fiber_pair", "|| task_callback::entry(), moved"),
            ("run_cancellable_fiber_pair", "&first, || task_callback::entry(), &second, moved"),
            ("run_movable_fiber_with_peer", "|| task_callback::movable(), moved"),
            ("submit_movable", "scope, moved"),
            ("submit_movable_child", "scope, moved"),
        ]:
            driver = f"builtin::task_{operation}_i64({arguments});"
            if operation.startswith("submit"):
                driver = "builtin::task_run_movable_scope_i64(|scope| { " + prefix + driver + " 0i64 });"
            else:
                driver = prefix + "let first = builtin::task_cancel_new(); let second = builtin::task_cancel_new(); " + driver
            refuse(operation, driver, "task_callback::apply callback -> task_callback::blocking -> builtin::thread_join_i64")

    awaited = function("invalid_await", "async () -> I64", """{
        (task_callback::apply(move |value| task_callback::blocking(value), 23i64)).await
    }""")
    awaited["provided_contract"] = edited["identities"]["plain"]
    rejected_await = client.call("apply_change_set", apply_request(
        workspace_id, edited["revision"], "blocking-awaited-callback", [awaited],
    ), succeeds=False)
    refusals["await"] = rejected_await
    assert "thread_block" in rejected_await["message"], rejected_await
    assert ("awaited task_callback::apply callback -> task_callback::blocking"
            " -> builtin::thread_join_i64") in rejected_await["message"], rejected_await
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == edited["revision"]

    identities = edited["identities"]
    rebound = client.call("apply_change_set", apply_request(
        workspace_id, edited["revision"], "blocking-transitive-callback-rebind", [
            {"op": "bind", "interface": identities["selected_api"],
             "implementation": identities["selected_blocking"],
             "expected_implementation": identities["selected"]},
        ],
    ), succeeds=False)
    refusals["rebind"] = rebound
    assert "thread_block" in rebound["message"], rebound
    assert ("task_callback::apply callback -> task_callback::forward -> task_callback::selected"
            " -> task_callback::blocking -> builtin::thread_join_i64") in rebound["message"], rebound
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == edited["revision"]

    response = client.call("verify_workspace", scope(edited))
    scheduling = response["scheduling_projection"]
    verified = response["report"]
    assert verified["ok"], verified
    report = verified["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED" and not report["checks"], report
    expected = {
        "thread_spawn_i64": ("blocking", False),
        "thread_join_i64": ("blocking", True),
        "task_offload_i64": ("offloaded", False),
        "task_cancel_new": ("main", False),
        "task_cancel": ("main", False),
        "task_run_pair_i64": ("main", True),
        "task_run_cancellable_pair_i64": ("main", True),
    }
    contexts = set()
    for boundary in report["primitive_boundaries"]:
        caller, blocks = expected.pop(boundary["primitive"].removeprefix("builtin__"))
        assert boundary["status"] == "ASSUMED" and boundary["target"] == {"arch": "x86_64", "os": "linux"}
        assert boundary["primitive_contract"]["blocks_current_thread"] is blocks
        assert boundary["primitive_contract_hash"] and boundary["primitive_runtime_digest"]
        edge, = boundary["calls"]
        assert edge["caller_impl_hash"] == identities[caller]
        assert edge["callee_impl_hash"] == boundary["implementation_hash"]
        assert edge["caller_required_contract_hash"] == boundary["contract_hash"]
        assert edge["kind"] == "call_compatibility" and edge["obligation_hash"]
        assert edge["verification_context_hash"]
        contexts.add(edge["verification_context_hash"])
    assert not expected and len(contexts) == 7
    published = client.call("commit_workspace", scope(edited))
    artifact = client.call("build_package", {
        "snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
    })
    subprocess.run([artifact["artifact"]], check=True, timeout=10)
    return published, report, refusals, scheduling, identities


def check_coroutine_host_blocking(executable, root):
    from atomic_builtins import publish

    with server(executable, root) as client:
        builtin = publish(client.call, host_threads=True, blocking_offload=True)
        check_submitted_callback_blocking(client, builtin)
        package = client.call("create_package", {"name": "host_blocking", "language_version": EDITION})
        workspace = package["workspace_id"]
        helpers = client.call("apply_change_set", apply_request(workspace, 0, "host-helpers", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            function("join_worker", "() -> I64", """{
                match builtin::thread_spawn_i64(move || 23i64) {
                    Ok(worker) => match builtin::thread_join_i64(worker) {
                        Ok(value) => value,
                        Err(_) => -1i64,
                    },
                    Err(_) => -2i64,
                }
            }"""), *bind("join_worker"),
            function("forward", "() -> I64", "{ host_blocking::join_worker() }"), *bind("forward"),
            function("scalar", "(input: I64) -> I64", "{ return input; }"), *bind("scalar"),
        ]))
        revision = helpers["revision"]
        ids = helpers["identities"]
        exact_call = f'call("{ids["forward"]}", "{ids["plain"]}")'
        for label, signature, body, first_hop in [
            ("stackless", "async () -> I64", "{ host_blocking::forward() }", "host_blocking::forward"),
            ("stackful", "() -> I64 effects(suspends)", f"{{ {exact_call} }}", ids["forward"]),
            ("mixed", "async () -> I64", """{
                builtin::task_offload_i64(move || host_blocking::forward()).await;
                host_blocking::forward()
            }""", "host_blocking::forward"),
        ]:
            invalid = function("bad", signature, body)
            invalid["provided_contract"] = ids["plain"]
            error = client.call("apply_change_set", apply_request(workspace, revision, label, [invalid]),
                                succeeds=False)
            path = f"{first_hop} -> host_blocking::join_worker -> builtin::thread_join_i64"
            assert "thread_block" in error["message"] and path in error["message"], error
            assert client.call("inspect_workspace", {"workspace_id": workspace})["revision"] == revision

        accepted = client.call("apply_change_set", apply_request(workspace, revision, "allowed", [
            {"op": "put_contract", "id": "plain", "rules": []},
            function("nonblocking_fiber", "() -> I64 effects(suspends)", "{ host_blocking::scalar(7i64) }"),
            function("offloaded", "async () -> I64", """{
                match builtin::task_offload_i64(move || host_blocking::forward()).await {
                    Some(receipt) => receipt.value,
                    None => -3i64,
                }
            }"""), *bind("offloaded"),
            function("main", "() -> ExitStatus", """{
                if host_blocking::forward() != 23i64 { return 1; }
                match builtin::task_run_pair_i64(host_blocking::offloaded(), host_blocking::offloaded()) {
                    Some(pair) if pair.first == 23i64 && pair.second == 23i64 => 0,
                    _ => 2,
                }
            }"""), *bind("main"),
        ]))
        published = client.call("commit_workspace", scope(accepted))
        artifact = client.call("build_package", {
            "snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
        })
        subprocess.run([artifact["artifact"]], check=True, timeout=10)
        return builtin


def check_coroutine_cleanup_blocking(executable, root, builtin=None, *, store=None):
    from atomic_builtins import publish

    from unified_duplicates_e2e import session
    refusals = {}
    with (session(executable, root, store) if store else server(executable, root)) as client:
        if builtin is None:
            builtin = publish(client.call, host_threads=True, blocking_offload=True)
        package = client.call("create_package", {"name": "cleanup_effects", "language_version": EDITION})
        workspace = package["workspace_id"]

        def record(name, cleanup):
            qualified = f"cleanup_effects.{name}"
            return [
                {"op": "put_structure", "id": name, "name": qualified, "parents": [],
                 "fields": [{"name": "value", "type": "I64"}], "copy_policy": "forbidden",
                 "cleanup": cleanup},
                {"op": "bind_structure", "name": qualified, "structure": local(name),
                 "expected_structure": None},
            ]

        blocking = "record::cleanup_effects::Blocking { value: 1i64 }"
        safe = "record::cleanup_effects::Ordinary { value: 2i64 }"
        nested = f"record::cleanup_effects::Envelope {{ inner: {blocking} }}"

        def named_scope(record, result):
            return f"{{ let value = {{ let _guard = {record}; {result}i64 }}; value }}"

        def borrowed_scope(record):
            return f"{{ let result = {{ let guard = {record}; let shared = &guard; shared.value }}; result }}"

        def exclusive_scope(record):
            return f"""{{ let result = {{
                let mut guard = {record};
                (&mut guard).value = 13i64;
                let shared = &guard;
                shared.value
            }}; result }}"""

        setup = client.call("apply_change_set", apply_request(workspace, 0, "cleanup-effects", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            *record("Blocking", "dispose"), *record("Ordinary", "dispose"),
            {"op": "put_structure", "id": "envelope", "name": "cleanup_effects.Envelope", "parents": [],
             "fields": [{"name": "inner", "type": {"struct_impl_hash": local("Blocking")}}],
             "copy_policy": "forbidden"},
            {"op": "bind_structure", "name": "cleanup_effects.Envelope", "structure": local("envelope"),
             "expected_structure": None},
            function("blocking_dispose", f"safe (self: {borrow('Structure<cleanup_effects.Blocking>', 'exclusive')}) -> Unit",
                     "{ self.value = cleanup_effects::join_worker(); }"),
            *publish_as("blocking_dispose", "cleanup_effects.Blocking.dispose"),
            function("ordinary_dispose", f"safe (self: {borrow('Structure<cleanup_effects.Ordinary>', 'exclusive')}) -> Unit",
                     "{ self.value = cleanup_effects::release_value(); }"),
            *publish_as("ordinary_dispose", "cleanup_effects.Ordinary.dispose"),
            function("release_value", "() -> I64", "{ let _ = builtin::task_cancel_new(); 0i64 }"), *bind("release_value"),
            function("join_worker", "() -> I64", """{
                match builtin::thread_spawn_i64(move || 23i64) {
                    Ok(worker) => match builtin::thread_join_i64(worker) {
                        Ok(value) => value,
                        Err(_) => -1i64,
                    },
                    Err(_) => -2i64,
                }
            }"""), *bind("join_worker"),
            function("apply", "async <T>(callback: Callable<T,I64>, value: T) -> I64", "{ callback(value) }"),
            *bind("apply"),
            function("cleanup_callback", "(input: I64) -> I64", named_scope(blocking, 23)),
            *bind("cleanup_callback"),
            function("discard", "() -> I64", f"{{ ({blocking}); 23i64 }}"), *bind("discard"),
            function("clean", "async () -> I64", named_scope(safe, 7)), *bind("clean"),
            function("named_discard", "() -> I64", named_scope(blocking, 23)), *bind("named_discard"),
            function("borrowed_clean", "async () -> I64", borrowed_scope(safe)), *bind("borrowed_clean"),
            function("borrowed_discard", "() -> I64", borrowed_scope(blocking)), *bind("borrowed_discard"),
            function("move_out", "async () -> Structure<cleanup_effects.Blocking>",
                     f"{{ let guard = {blocking}; guard }}"), *bind("move_out"),
            function("exclusive_clean", "async () -> I64", exclusive_scope(safe)), *bind("exclusive_clean"),
            function("exclusive_discard", "() -> I64", exclusive_scope(blocking)), *bind("exclusive_discard"),
            function("exclusive_move_out", "async () -> Structure<cleanup_effects.Blocking>",
                     f"{{ let mut guard = {blocking}; (&mut guard).value = 13i64; guard }}"),
            *bind("exclusive_move_out"),
            function("offloaded", "async () -> I64", """{
                match builtin::task_offload_i64(move || cleanup_effects::exclusive_discard()).await {
                    Some(receipt) => receipt.value,
                    None => -3i64,
                }
            }"""), *bind("offloaded"),
            function("iterations", "async (bound: I64) -> I64", """{
                let mut seen = 0i64;
                for outer in 0i64..bound {
                    let mut i = 0i64;
                    while i < bound {
                        i = i + 1i64;
                        let guard = record::cleanup_effects::Ordinary { value: 17i64 };
                        let moved = guard;
                        if i == 1i64 { continue; }
                        builtin::task_yield().await;
                        if outer == 1i64 { return seen; }
                        seen = seen + 1i64;
                        break;
                    }
                }
                seen
            }"""), *bind("iterations"),
            function("cancel", "async (peer: TaskCancelRef) -> I64", """{
                if !builtin::task_cancel(peer) || builtin::task_cancel(peer) { return -1i64; }
                let view = match builtin::task_completion(peer) {
                    Some(view) => view,
                    None => return -2i64,
                };
                builtin::task_completion_wait(&view).await;
                if builtin::task_completion_is_ready(&view) { 1i64 } else { -3i64 }
            }"""), *bind("cancel"),
            function("main", "() -> ExitStatus", """{
                match builtin::task_run_pair_i64(cleanup_effects::iterations(0i64), cleanup_effects::iterations(3i64)) {
                    Some(pair) if pair.first == 0i64 && pair.second == 1i64 => (),
                    _ => return 3,
                }
                let first = builtin::task_cancel_new();
                let second = builtin::task_cancel_new();
                match builtin::task_run_cancellable_pair_i64(
                    &first, cleanup_effects::iterations(4i64), &second, cleanup_effects::cancel(&first)
                ) {
                    Some(pair) if pair.first == None && pair.second == Some(1i64) => (),
                    _ => return 4,
                }
                if builtin::task_cancel(&first) || builtin::task_cancel(&second) { return 5; }
                if cleanup_effects::named_discard() != 23i64
                    || cleanup_effects::borrowed_discard() != 1i64
                    || cleanup_effects::exclusive_discard() != 13i64 {
                    return 1;
                }
                match builtin::task_run_pair_i64(cleanup_effects::exclusive_clean(), cleanup_effects::offloaded()) {
                    Some(pair) if pair.first == 13i64 && pair.second == 13i64 => 0,
                    _ => 2,
                }
            }"""), *bind("main"),
        ]))
        response = client.call("verify_workspace", scope(setup))
        scheduling = response["scheduling_projection"]
        verified = response["report"]
        assert verified["ok"], verified
        control = client.call("commit_workspace", scope(setup))
        build = {"target": "linux-x86_64", "snapshot_id": control["snapshot_id"]}
        artifact = client.call("build_package", build)
        assert artifact["verification_status"] == "unchecked"
        subprocess.run([artifact["artifact"]], check=True, timeout=10)

        # A private coroutine must be safe even before an exported poll exists.
        opened = client.call("open_workspace", {"snapshot_id": control["snapshot_id"]})
        private = client.call("apply_change_set", apply_request(opened["workspace_id"], opened["revision"],
                              "private-cleanup", [
            {"op": "set_version", "version": "private-1", "expected_version": "1"},
            {"op": "put_contract", "id": "plain", "rules": []},
            function("private_job", "async () -> I64", "{ cleanup_effects::named_discard() }"),
        ]), succeeds=False)
        suffix = "cleanup cleanup_effects.Blocking.dispose -> cleanup_effects::join_worker -> builtin::thread_join_i64"
        assert "thread_block" in private["message"] and "cleanup_effects::named_discard -> " + suffix in private["message"], private
        refusals["private"] = private

        for label, signature, body, prefix in [
            ("moved", "async () -> I64", f"{{ let owned = {blocking}; let moved = owned; 1i64 }}", ""),
            ("exit-before-move", "async (stop: Bool) -> Structure<cleanup_effects.Blocking>",
             f"{{ let guard = {blocking}; if stop {{ return {blocking}; }} guard }}", ""),
            ("cancel-before-move", "async () -> Structure<cleanup_effects.Blocking>",
             f"{{ let guard = {blocking}; builtin::task_yield().await; guard }}", ""),
            ("branch-result", "async (stop: Bool) -> I64",
             "{ let owner = if stop { cleanup_effects::move_out().await } else { " + blocking + " }; 1i64 }", ""),
            ("match-result", "async (stop: Bool) -> I64",
             "{ let _ = match stop { true => return 0i64, false => { cleanup_effects::move_out().await } }; 1i64 }", ""),
            ("poll-discard", "async () -> I64", "{ let _ = cleanup_effects::move_out().await; 1i64 }", ""),
            ("poll-local", "async () -> I64", "{ let owned = cleanup_effects::move_out().await; 1i64 }", ""),
            ("nested-continue", "async (bound: I64) -> I64",
             " { for i in 0i64..bound { while i < bound { let guard = " + nested
             + "; if i == 1i64 { continue; } break; } } 1i64 }", ""),
            ("submitted-cleanup", "() -> Unit", """{
                let cold = cleanup_effects::apply(move |v| cleanup_effects::cleanup_callback(v), 1i64);
                let moved = cold;
                builtin::task_run_pair_i64(moved, cleanup_effects::clean());
            }""", "cleanup_effects::apply callback -> cleanup_effects::cleanup_callback -> "),
            ("stackless", "async () -> I64", f"{{ let _ = {blocking}; 1i64 }}", ""),
            ("nested", "async () -> I64", f"{{ let _ = {nested}; 1i64 }}", ""),
            ("named-stackless", "async () -> I64", named_scope(blocking, 7), ""),
            ("named-stackful", "() -> I64 effects(suspends)", "{ cleanup_effects::named_discard() }",
             "cleanup_effects::named_discard -> "),
            ("borrowed-stackless", "async () -> I64", borrowed_scope(blocking), ""),
            ("borrowed-stackful", "() -> I64 effects(suspends)", "{ cleanup_effects::borrowed_discard() }",
             "cleanup_effects::borrowed_discard -> "),
            ("exclusive-stackless", "async () -> I64", exclusive_scope(blocking), ""),
            ("exclusive-stackful", "() -> I64 effects(suspends)", exclusive_scope(blocking), ""),
            ("exclusive-helper", "() -> I64 effects(suspends)", "{ cleanup_effects::exclusive_discard() }",
             "cleanup_effects::exclusive_discard -> "),
            ("stackful", "() -> I64 effects(suspends)", "{ cleanup_effects::discard() }",
             "cleanup_effects::discard -> "),
        ]:
            opened = client.call("open_workspace", {"snapshot_id": control["snapshot_id"]})
            error = client.call("apply_change_set", apply_request(opened["workspace_id"], opened["revision"], label, [
                {"op": "set_version", "version": label + "-1", "expected_version": "1"},
                {"op": "put_contract", "id": "plain", "rules": []},
                function("bad", signature, body), *bind("bad"),
            ]), succeeds=False)
            assert "thread_block" in error["message"] and prefix + suffix in error["message"], (label, error)
            assert client.call("inspect_workspace", {"workspace_id": opened["workspace_id"]})["revision"] == opened["revision"]
            refusals[label] = error
        ids = setup["identities"]
        for label, operations, reason in [
            ("cleanup-rebind", [
                {"op": "bind", "interface": ids["release_value_api"], "implementation": ids["join_worker"],
                 "expected_implementation": ids["release_value"]},
            ], "cleanup cleanup_effects.Ordinary.dispose -> cleanup_effects::release_value -> builtin::thread_join_i64"),
            ("missing-dispose", [
                *record("Missing", "dispose"),
                function("lost", "async () -> I64",
                         "{ let guard = record::cleanup_effects::Missing { value: 0i64 }; 1i64 }"),
            ], "no selected structure cleanup cleanup_effects.Missing.dispose"),
        ]:
            error = client.call("apply_change_set", apply_request(opened["workspace_id"], opened["revision"], label, [
                {"op": "set_version", "version": label + "-1", "expected_version": "1"},
                {"op": "put_contract", "id": "plain", "rules": []}, *operations,
            ]), succeeds=False)
            assert reason in error["message"], (label, error)
            refusals[label] = error
        return {"snapshot": control["snapshot_id"], "report": verified["report"], "refusals": refusals,
                "identities": setup["identities"], "scheduling": scheduling}


def check_blocking_offload(executable, root):
    source = Path(__file__).with_name("fixtures") / "blocking_offload.c"
    with step("command", "compile-blocking-offload-c"):
        archive = make_archive(root, "blocking_offload", source.read_text(), "-pthread", "-O2")
    # The author and import blocks share the suite catalog: importing the
    # committed snapshots again is idempotent there.
    with server(executable, root) as client:
        packages = load_libc(client.call, key="blocking-offload", blocking_offload=True)
        builtin = packages["builtin"]
        workspace = client.call("create_package", {"name": "blocking_offload", "language_version": EDITION})
        frame = "blocking_offload.OffloadFrame"
        cleanup = declaration("cleanup_c", "record_cancelled_cleanup", archive)
        cleanup["signature"] = "(handle: I32, errno_difference: I32) -> I32"
        cleanup["c_import"]["signature"]["parameters"] = ["int", "int"]
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "blocking-offload", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            {"op": "pin_dependency", "name": "libc", "version": packages["libc"]["version"],
             "expected_version": None},
            declaration("prepare_c", "owner_prepare", archive), *binding("prepare_c", target=True),
            declaration("block_c", "blocking_failure", archive), *binding("block_c", target=True),
            declaration("release_c", "sibling_release", archive), *binding("release_c", target=True),
            declaration("block_libc_c", "blocking_libc_failure", archive), *binding("block_libc_c", target=True),
            declaration("block_cancel_c", "blocking_cancelled_libc_failure", archive),
            *binding("block_cancel_c", target=True),
            declaration("started_c", "cancelled_offload_started", archive), *binding("started_c", target=True),
            cleanup, *binding("cleanup_c", target=True),
            declaration("cleanups_c", "cancelled_cleanups", archive), *binding("cleanups_c", target=True),
            declaration("prepare_read_c", "prepare_cancelled_read", archive), *binding("prepare_read_c", target=True),
            declaration("block_read_c", "blocking_cancelled_libc_read", archive),
            *binding("block_read_c", target=True),
            declaration("read_waiting_c", "cancelled_read_waiting", archive), *binding("read_waiting_c", target=True),
            declaration("release_read_c", "release_cancelled_read", archive), *binding("release_read_c", target=True),
            {"op": "put_structure", "id": "frame", "name": frame, "parents": [],
             "fields": [{"name": "expected_errno", "type": "I32"}, {"name": "read_handle", "type": "I32"}],
             "copy_policy": "forbidden", "cleanup": "dispose"},
            {"op": "bind_structure", "name": frame, "structure": local("frame"),
             "expected_structure": None},
            function("dispose", f"safe (self: {borrow(f'Structure<{frame}>', 'exclusive')}) -> Unit", """{
                let ignored = blocking_offload::cleanup_c(
                    self.read_handle, libc::errno_get() - self.expected_errno);
            }"""), *publish_as("dispose", f"{frame}.dispose"),
            function("block_libc", "(error: I32) -> I64", "{ blocking_offload::block_libc_c(error) as I64 }"),
            *bind("block_libc"),
            function("block_cancel", "(error: I32) -> I64", "{ blocking_offload::block_cancel_c(error) as I64 }"),
            *bind("block_cancel"),
            function("block_read", "(handle: I32) -> I64", "{ blocking_offload::block_read_c(handle) as I64 }"),
            *bind("block_read"),
            function("prepare_read", "(count: I32) -> I32", "{ blocking_offload::prepare_read_c(count) }"),
            *bind("prepare_read"),
            function("block", "(value: I32) -> I64", "{ blocking_offload::block_c(value) as I64 }"),
            *bind("block"),
            function("release", "(value: I32) -> I32", "{ blocking_offload::release_c(value) }"),
            *bind("release"),
            function("started", "(handle: I32) -> I32", """{
                if handle == 0i32 { blocking_offload::started_c(34i32) }
                else { blocking_offload::read_waiting_c(handle) }
            }"""), *bind("started"),
            function("release_cancelled", "(handle: I32) -> I32", """{
                if handle == 0i32 { blocking_offload::release_c(34i32) }
                else { blocking_offload::release_read_c(handle) }
            }"""), *bind("release_cancelled"),
            function("cleanups", "() -> I32", "{ blocking_offload::cleanups_c(0i32) }"), *bind("cleanups"),
            function("left", "async () -> I64", """{
                libc::errno_set(71i32);
                let error = 11i32;
                match builtin::task_offload_i64(move || blocking_offload::block(error)).await {
                    Some(receipt) => {
                        if receipt.value != -1i64 || receipt.errno != error
                            || libc::errno_get() != 71i32 { return -1i64; }
                    }
                    None => return -2i64,
                }
                let shared_error = 9i32;
                // With two workers, repeated invocations must reuse a worker's slot.
                let mut remaining = 3i32;
                let mut delivered = 0i32;
                while remaining > 0i32 {
                    match builtin::task_offload_libc_i64(move || blocking_offload::block_libc(shared_error)).await {
                        Some(receipt) if receipt.value == -1i64 && receipt.errno == shared_error => {
                            delivered = receipt.errno;
                        },
                        _ => return -4i64,
                    }
                    if libc::errno_get() != 71i32 { return -5i64; }
                    remaining -= 1i32;
                }
                libc::errno_set(delivered);
                libc::errno_get() as I64
            }"""), *bind("left"),
            function("right", "async () -> I64", """{
                libc::errno_set(72i32);
                let mut status = blocking_offload::release(34i32);
                while status == 0i32 {
                    builtin::task_yield().await;
                    status = blocking_offload::release(34i32);
                }
                if status == 1i32 && libc::errno_get() == 72i32 { 17i64 } else { -3i64 }
            }"""), *bind("right"),
            function("cancelled", "async (read_handle: I32) -> I64", """{
                libc::errno_set(81i32);
                let _frame = record::blocking_offload::OffloadFrame {
                    expected_errno: 81i32, read_handle: read_handle
                };
                if read_handle == 0i32 {
                    let error = 9i32;
                    let _receipt = builtin::task_offload_libc_i64(move || blocking_offload::block_cancel(error)).await;
                } else {
                    let _receipt = builtin::task_offload_libc_i64(move || blocking_offload::block_read(read_handle)).await;
                }
                -6i64
            }"""), *bind("cancelled"),
            function("cancel_peer", "async (control: TaskCancelRef, read_handle: I32) -> I64", """{
                libc::errno_set(82i32);
                let completion = match builtin::task_completion(control) {
                    Some(completion) => completion,
                    None => return -1i64,
                };
                let mut started = blocking_offload::started(read_handle);
                while started == 0i32 {
                    builtin::task_yield().await;
                    started = blocking_offload::started(read_handle);
                }
                if started != 1i32 || !builtin::task_cancel(control) { return -2i64; }
                builtin::task_yield().await;
                let pending = !builtin::task_completion_is_ready(&completion) && blocking_offload::cleanups() == 0i32;
                if blocking_offload::release_cancelled(read_handle) != 1i32 || !pending { return -3i64; }
                builtin::task_completion_wait(&completion).await;
                if !builtin::task_completion_is_ready(&completion) || blocking_offload::cleanups() != 1i32
                    || libc::errno_get() != 82i32 { return -4i64; }
                if read_handle != 0i32 {
                    let handle = blocking_offload::prepare_read(2i32);
                    if handle <= read_handle { return -5i64; }
                    let _frame = record::blocking_offload::OffloadFrame {
                        expected_errno: 82i32, read_handle: handle
                    };
                    if blocking_offload::release_cancelled(handle) != 1i32 { return -6i64; }
                    match builtin::task_offload_libc_i64(move || blocking_offload::block_read(handle)).await {
                        Some(receipt) if receipt.value == 2i64 && receipt.errno == 91i32
                            && libc::errno_get() == 82i32 => {},
                        _ => return -7i64,
                    }
                }
                19i64
            }"""), *bind("cancel_peer"),
            function("cancelled_offload", "(read_pipe: Bool) -> Bool", """{
                blocking_offload::prepare_c(34i32);
                let handle = if read_pipe { blocking_offload::prepare_read(1i32) } else { 0i32 };
                if read_pipe && handle <= 0i32 { return false; }
                let first = builtin::task_cancel_new();
                let second = builtin::task_cancel_new();
                match builtin::task_run_cancellable_pair_i64(
                    &first, blocking_offload::cancelled(handle), &second, blocking_offload::cancel_peer(&first, handle)) {
                    Some(pair) => match (pair.first, pair.second) {
                        (None, Some(19)) => {
                            let expected = if read_pipe { 2i32 } else { 1i32 };
                            blocking_offload::cleanups() == expected
                        },
                        _ => false,
                    },
                    None => false,
                }
            }"""), *bind("cancelled_offload"),
            function("main", "() -> ExitStatus", """{
                blocking_offload::prepare_c(34i32);
                libc::errno_set(73i32);
                match builtin::task_run_pair_i64(blocking_offload::left(), blocking_offload::right()) {
                    Some(pair) if pair.first == 9i64 && pair.second == 17i64
                        && libc::errno_get() == 73i32 => {},
                    Some(_) => return 4,
                    None => return 5,
                }
                if !blocking_offload::cancelled_offload(false) || libc::errno_get() != 73i32 {
                    return 6;
                }
                if !blocking_offload::cancelled_offload(true) || libc::errno_get() != 73i32 {
                    return 7;
                }
                0
            }"""), *bind("main"),
        ]))
        for key, operation, entry, reason in [
            ("borrowed", "task_offload_i64", "|| blocking_offload::block(11i32)", "zero-argument move closure"),
            ("extra-call", "task_offload_i64", "move || blocking_offload::block(blocking_offload::release(34i32))",
             "zero-argument move closure"),
            ("async", "task_offload_libc_i64", "move || blocking_offload::left()", "concrete synchronous provider returning I64"),
        ]:
            refusal = client.call("apply_change_set", apply_request(workspace["workspace_id"], edited["revision"], key, [
                {**function("bad", "async () -> I64",
                            f"{{ builtin::{operation}({entry}).await; 0i64 }}"),
                 "provided_contract": edited["identities"]["plain"]},
            ]), succeeds=False)
            assert reason in refusal["message"], refusal
        report = client.call("verify_workspace", scope(edited))["report"]["report"]
        for name, errno in (("task_offload_i64", "host"), ("task_offload_libc_i64", "llmlang_libc")):
            boundary, = (row for row in report["primitive_boundaries"] if row["primitive"] == f"builtin__{name}")
            assert boundary["status"] == "ASSUMED"
            contract = boundary["primitive_contract"]
            assert contract["blocks_current_thread"] is False
            assert contract["operation"].endswith(f"_{errno}_errno_receipt")
        application = client.call("commit_workspace", scope(edited))

        for snapshot in (*packages.values(), application):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            target = {"target": "linux-x86_64", "optimize": optimize}
            library = client.call("build_package", {
                **target, "snapshot_id": packages["libc"]["snapshot_id"], "artifact_kind": "c_shared",
            })
            client.install_archives(archive)
            output = client.call("build_package", {
                **target, "snapshot_id": application["snapshot_id"],
            })
            assert {row["symbol"] for row in output["native_imports"].values()} == {
                "owner_prepare", "blocking_failure", "sibling_release", "blocking_libc_failure",
                "blocking_cancelled_libc_failure", "cancelled_offload_started", "record_cancelled_cleanup",
                "cancelled_cleanups",
                "prepare_cancelled_read", "blocking_cancelled_libc_read", "cancelled_read_waiting",
                "release_cancelled_read",
            }
            assert output["runtime_provider"] == library["runtime_provider"]
            label = "optimized" if optimize else "debug"
            with step("command", f"run-blocking-offload-{label}"):
                subprocess.run([output["artifact"]], check=True, timeout=12, env={
                    **os.environ, "LLMLANG_TEST_BLOCKING_LIBC_PATH": library["artifact"],
                })

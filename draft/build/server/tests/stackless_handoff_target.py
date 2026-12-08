"""Publish, import and build a stackless handoff across two Linux workers."""

from pathlib import Path
import subprocess

from atomic_builtins import EDITION, publish
from c_import_target import binding, declaration, file_digest, make_archive
from local_tasks_target import bind, function
from libc_fixtures import publish_scoped_errno
from mcp_e2e import apply_request, scope, server
from run_timing import step


def check_stackless_handoff(executable, root):
    source = Path(__file__).with_name("fixtures") / "stackless_handoff.c"
    with step("command", "compile-stackless-handoff-c"):
        archive = make_archive(root, "stackless_handoff", source.read_text(), "-O2")
    # The author and import blocks share the suite catalog: importing the
    # committed snapshots again is idempotent there.
    with server(executable, root) as client:
        builtin = publish(client.call, host_threads=True, libc=True, movable_scope=True,
                          fiber_local=True, key="stackless-handoff")
        libc = publish_scoped_errno(client.call, builtin)
        workspace = client.call("create_package", {"name": "handoff", "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "handoff", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            {"op": "pin_dependency", "name": "libc", "version": libc["version"],
             "expected_version": None},
            declaration("worker_id_c", "handoff_worker_id", archive), *binding("worker_id_c", target=True),
            declaration("tls_exchange_c", "handoff_tls_exchange", archive), *binding("tls_exchange_c", target=True),
            declaration("completed_c", "handoff_completed_add", archive), *binding("completed_c", target=True),
            declaration("drain_gate_c", "handoff_drain_gate", archive), *binding("drain_gate_c", target=True),
            function("worker_id", "() -> I32", "{ handoff::worker_id_c(0i32) }"), *bind("worker_id"),
            function("tls_exchange", "(value: I32) -> I32", "{ handoff::tls_exchange_c(value) }"),
            *bind("tls_exchange"),
            function("completed", "(count: I32) -> I32", "{ handoff::completed_c(count) }"), *bind("completed"),
            function("drain_gate", "(flags: I32) -> I32", "{ handoff::drain_gate_c(flags) }"), *bind("drain_gate"),
            function("reenter_task_local", "() -> I64", """{
                match builtin::task_local_with_i64(|slot| *slot) {
                    Err(_) => 1i64,
                    Ok(_) => 0i64,
                }
            }"""), *bind("reenter_task_local"),
            function("read_secondary", "() -> I64", """{
                match builtin::task_local_with_secondary_i64(|slot| *slot) {
                    Err(_) => -1i64,
                    Ok(value) => value,
                }
            }"""), *bind("read_secondary"),
            function("move_once", "async (source: I32) -> I64", """{
                if handoff::worker_id() != source || libc::errno_get() != 0i32 { return -1i64; }
                if handoff::tls_exchange(17i32) != 17i32 { return -2i64; }
                if builtin::task_local_with_i64(|slot| {
                    let before = *slot;
                    *slot = 191i64;
                    if before == 0i64 && handoff::reenter_task_local() == 1i64
                        && handoff::read_secondary() == 0i64 { *slot } else { -1i64 }
                }) != Ok(191i64) { return -9i64; }
                if builtin::task_local_with_secondary_i64(|slot| {
                    let before = *slot;
                    *slot = 271i64;
                    if before == 0i64 && handoff::read_secondary() == -1i64
                        && handoff::reenter_task_local() == 0i64 { *slot } else { -1i64 }
                }) != Ok(271i64) { return -13i64; }
                libc::errno_set(91i32);
                builtin::task_sleep_for(2u32).await;
                if handoff::worker_id() != source || handoff::tls_exchange(17i32) != 17i32
                    || libc::errno_get() != 91i32
                    || builtin::task_local_with_i64(|slot| *slot) != Ok(191i64)
                    || handoff::read_secondary() != 271i64 {
                    return -11i64;
                }
                if !builtin::task_switch_worker().await { return -3i64; }
                let destination = handoff::worker_id();
                if destination == source || destination <= 0i32 { return -4i64; }
                if handoff::tls_exchange(44i32) != 0i32 { return -5i64; }
                if libc::errno_get() != 91i32 { return -6i64; }
                if builtin::task_local_with_i64(|slot| *slot) != Ok(191i64)
                    || handoff::read_secondary() != 271i64 { return -10i64; }
                if builtin::task_switch_worker().await { return -7i64; }
                builtin::task_yield().await;
                builtin::task_sleep_for(2u32).await;
                if handoff::worker_id() != destination || handoff::tls_exchange(44i32) != 44i32 {
                    return -8i64;
                }
                if libc::errno_get() != 91i32
                    || builtin::task_local_with_i64(|slot| *slot) != Ok(191i64)
                    || handoff::read_secondary() != 271i64 {
                    return -12i64;
                }
                91i64
            }"""), *bind("move_once"),
            function("first_in_batch", "async (source: I32, worker: AtomicRef<I64>) -> I64", """{
                if handoff::worker_id() != source || libc::errno_get() != 0i32 { return -1i64; }
                if handoff::read_secondary() != 0i64 { return -11i64; }
                if builtin::task_local_with_i64(|slot| { *slot = 161i64; *slot }) != Ok(161i64) {
                    return -9i64;
                }
                libc::errno_set(61i32);
                if !builtin::task_switch_worker().await { return -2i64; }
                let destination = handoff::worker_id();
                if destination == source || handoff::tls_exchange(41i32) != 0i32 { return -3i64; }
                builtin::atomic_store_i64(worker, destination as I64, SeqCst);
                while builtin::atomic_load_i64(worker, SeqCst) != -1i64 {
                    builtin::task_yield().await;
                }
                if builtin::task_local_with_i64(|slot| *slot) != Ok(161i64)
                    || libc::errno_get() != 61i32 || handoff::tls_exchange(42i32) != 42i32 {
                    return -4i64;
                }
                61i64
            }"""), *bind("first_in_batch"),
            function("second_in_batch", "async (source: I32, worker: AtomicRef<I64>) -> I64", """{
                if handoff::worker_id() != source || libc::errno_get() != 0i32 { return -5i64; }
                if builtin::task_local_with_i64(|slot| {
                    let initial = *slot;
                    *slot = 162i64;
                    initial
                }) != Ok(0i64) { return -10i64; }
                libc::errno_set(62i32);
                let mut destination = builtin::atomic_load_i64(worker, SeqCst);
                while destination == 0i64 {
                    builtin::task_yield().await;
                    destination = builtin::atomic_load_i64(worker, SeqCst);
                }
                if handoff::worker_id() != source || handoff::tls_exchange(17i32) != 17i32
                    || !builtin::task_switch_worker().await {
                    builtin::atomic_store_i64(worker, -1i64, SeqCst);
                    return -6i64;
                }
                let independent = handoff::worker_id() as I64 == destination
                    && handoff::tls_exchange(42i32) == 41i32 && libc::errno_get() == 62i32
                    && builtin::task_local_with_i64(|slot| *slot) == Ok(162i64);
                builtin::atomic_store_i64(worker, -1i64, SeqCst);
                if independent { 62i64 } else { -7i64 }
            }"""), *bind("second_in_batch"),
            function("dynamic_child", "async (caller: I32, value: I32) -> I64", """{
                let source = handoff::worker_id();
                if source == caller || libc::errno_get() != 0i32 { return -1i64; }
                libc::errno_set(value);
                if !builtin::task_switch_worker().await { return -2i64; }
                let destination = handoff::worker_id();
                builtin::task_yield().await;
                if destination == source || destination == caller
                    || libc::errno_get() != value { return -3i64; }
                if value == 2i32 {
                    handoff::drain_gate(1i32);
                    while handoff::drain_gate(0i32) != 3i32 {
                        builtin::task_yield().await;
                    }
                    if libc::errno_get() != value { return -4i64; }
                }
                handoff::completed(value) as I64
            }"""), *bind("dynamic_child"),
            function("cancel_child", "async () -> I64", """{
                let source = handoff::worker_id();
                libc::errno_set(64i32);
                if !builtin::task_switch_worker().await { return -1i64; }
                if handoff::worker_id() == source || libc::errno_get() != 64i32 { return -2i64; }
                handoff::drain_gate(4i32);
                while handoff::drain_gate(0i32) == 7i32 {
                    builtin::task_yield().await;
                }
                handoff::completed(16i32) as I64
            }"""), *bind("cancel_child"),
            function("receipt_child", "async (stage: I32, release: I32) -> I64", """{
                libc::errno_set(41i32);
                if !builtin::task_switch_worker().await { return -1i64; }
                handoff::drain_gate(stage);
                while handoff::drain_gate(0i32) & release == 0i32 {
                    builtin::task_yield().await;
                }
                libc::errno_get() as I64
            }"""), *bind("receipt_child"),
            function("observe_receipt", "async (view: TaskCompletion) -> I64", """{
                handoff::drain_gate(128i32);
                builtin::task_completion_wait(&view).await;
                handoff::drain_gate(256i32) as I64
            }"""), *bind("observe_receipt"),
            function("block_on_receipt", "(view: TaskCompletion) -> I64", """{
                let initial = builtin::task_completion_block_for(&view, 0u32);
                handoff::drain_gate(512i32);
                if initial != Some(false) { return -1i64; }
                if builtin::task_completion_block_for(&view, 5000u32) == Some(true)
                    && builtin::task_completion_block_for(&view, 0u32) == Some(true) {
                    43i64
                } else { -2i64 }
            }"""), *bind("block_on_receipt"),
            function("park_for_cancellation", "async () -> I64", """{
                builtin::task_sleep_for(60_000u32).await;
                -1i64
            }"""), *bind("park_for_cancellation"),
            function("sibling_after_cancel", "async () -> I64", """{
                handoff::drain_gate(1024i32);
                while handoff::drain_gate(0i32) & 2048i32 == 0i32 {
                    builtin::task_yield().await;
                }
                builtin::task_yield().await;
                if builtin::task_current_cancel_requested() != Some(false) { return -1i64; }
                53i64
            }"""), *bind("sibling_after_cancel"),
            function("observe_current_request", "async (exit_early: Bool, entered: I32, release: I32) -> I64", """{
                if builtin::task_current_cancel_requested() != Some(false) { return -1i64; }
                if !builtin::task_switch_worker().await { return -2i64; }
                if builtin::task_current_cancel_requested() != Some(false) { return -3i64; }
                if !builtin::task_cancel_checkpoint().await { return -5i64; }
                handoff::drain_gate(entered);
                while handoff::drain_gate(0i32) & release == 0i32 {}
                if builtin::task_current_cancel_requested() != Some(true)
                    || builtin::task_current_cancel_requested() != Some(true) { return -4i64; }
                if exit_early {
                    builtin::task_cancel_checkpoint().await;
                    return -6i64;
                }
                83i64
            }"""), *bind("observe_current_request"),
            function("request_case", "(exit_early: Bool, entered: I32, release: I32) -> Bool", """{
                let queried = builtin::task_run_movable_scope_i64(|scope| {
                    if builtin::task_current_cancel_requested() != None { return -1i64; }
                    let mut child = match builtin::task_submit_movable_child_i64(
                        scope, handoff::observe_current_request(exit_early, entered, release)) {
                        Some(child) => child,
                        None => return -2i64,
                    };
                    let view = builtin::task_movable_child_completion(&child);
                    while handoff::drain_gate(0i32) & entered == 0i32
                        && !builtin::task_completion_is_ready(&view) {}
                    let requested = builtin::task_cancel_movable_child_i64(&child);
                    handoff::drain_gate(release);
                    if !requested { return -3i64; }
                    while !builtin::task_completion_is_ready(&view) {}
                    let outcome = builtin::task_take_movable_result_i64(&mut child);
                    match builtin::task_take_movable_result_i64(&mut child) {
                        Err(_) => {},
                        _ => return -4i64,
                    }
                    match (exit_early, outcome) {
                        (true, Ok(Some(None))) => 83i64,
                        (false, Ok(Some(Some(83i64)))) => 83i64,
                        _ => -5i64,
                    }
                });
                queried == Some(83i64)
            }"""), *bind("request_case"),
            function("main", "() -> ExitStatus", """{
                let source = handoff::worker_id();
                if source <= 0i32 || handoff::tls_exchange(17i32) != 0i32 { return 1; }
                match builtin::task_local_with_i64(|slot| *slot) {
                    Err(_) => {},
                    Ok(_) => return 10,
                }
                if handoff::read_secondary() != -1i64 { return 11; }
                libc::errno_set(73i32);
                match builtin::task_run_movable_i64(handoff::move_once(source)) {
                    Some(91i64) => {},
                    Some(_) => return 2,
                    None => return 3,
                }
                let worker = builtin::atomic_new_i64(0i64);
                match builtin::task_run_movable_pair_i64(
                    handoff::first_in_batch(source, &worker), handoff::second_in_batch(source, &worker)) {
                    Some(pair) => { if pair.first != 61i64 || pair.second != 62i64 { return 6; } }
                    None => return 7,
                }
                let submitted = builtin::task_run_movable_scope_i64(|scope| {
                    if !builtin::task_submit_movable_i64(scope, handoff::dynamic_child(source, 1i32)) {
                        return -1i64;
                    }
                    while handoff::completed(0i32) == 0i32 {}
                    if !builtin::task_submit_movable_i64(scope, handoff::dynamic_child(source, 2i32)) {
                        return -2i64;
                    }
                    while handoff::drain_gate(0i32) == 0i32 {}
                    let closed = builtin::task_close_movable_admission(scope)
                        && !builtin::task_close_movable_admission(scope)
                        && !builtin::task_submit_movable_i64(scope, handoff::dynamic_child(source, 8i32));
                    let still_running = handoff::completed(0i32) == 1i32;
                    let released = handoff::drain_gate(2i32) == 1i32;
                    if !closed || !still_running || !released {
                        return -3i64;
                    }
                    3i64
                });
                if submitted != Some(3i64) || handoff::completed(0i32) != 3i32 { return 8; }
                let cancelled = builtin::task_run_movable_scope_i64(|scope| {
                    if !builtin::task_submit_movable_i64(scope, handoff::cancel_child()) { return -1i64; }
                    while handoff::drain_gate(0i32) != 7i32 {}
                    if !builtin::task_cancel_movable_scope(scope)
                        || builtin::task_cancel_movable_scope(scope)
                        || builtin::task_close_movable_admission(scope)
                        || builtin::task_submit_movable_i64(scope, handoff::dynamic_child(source, 8i32)) {
                        return -2i64;
                    }
                    5i64
                });
                if cancelled != Some(5i64) || handoff::completed(0i32) != 3i32 { return 9; }
                let claims = builtin::task_run_movable_scope_i64(|scope| {
                    let mut finished = match builtin::task_submit_movable_child_i64(
                        scope, handoff::receipt_child(8i32, 16i32)) {
                        Some(child) => child,
                        None => return -1i64,
                    };
                    let view = builtin::task_movable_child_completion(&finished);
                    let other_view = builtin::task_movable_child_completion(&finished);
                    let thread_view = builtin::task_movable_child_completion(&finished);
                    while handoff::drain_gate(0i32) & 8i32 == 0i32 {}
                    if !builtin::task_submit_movable_i64(scope, handoff::observe_receipt(other_view)) {
                        handoff::drain_gate(16i32);
                        return -2i64;
                    }
                    while handoff::drain_gate(0i32) & 128i32 == 0i32 {}
                    let pending = match builtin::task_take_movable_result_i64(&mut finished) {
                        Ok(None) => !builtin::task_completion_is_ready(&view)
                            && handoff::drain_gate(0i32) & 256i32 == 0i32,
                        _ => false,
                    };
                    if !pending {
                        handoff::drain_gate(16i32);
                        return -2i64;
                    }
                    let observer = match builtin::thread_spawn_i64(move || handoff::block_on_receipt(thread_view)) {
                        Ok(observer) => observer,
                        Err(_) => {
                            handoff::drain_gate(16i32);
                            return -11i64;
                        }
                    };
                    while handoff::drain_gate(0i32) & 512i32 == 0i32 {}
                    handoff::drain_gate(16i32);
                    match builtin::thread_join_i64(observer) {
                        Ok(43i64) => {},
                        _ => return -12i64,
                    }
                    match builtin::task_take_movable_result_i64(&mut finished) {
                        Ok(Some(Some(41i64))) => {},
                        _ => return -4i64,
                    }
                    match builtin::task_take_movable_result_i64(&mut finished) {
                        Err(_) => {},
                        _ => return -5i64,
                    }
                    if !builtin::task_completion_is_ready(&view) { return -6i64; }
                    while handoff::drain_gate(0i32) & 256i32 == 0i32 {}
                    let mut stopped = match builtin::task_submit_movable_child_i64(
                        scope, handoff::receipt_child(32i32, 64i32)) {
                        Some(child) => child,
                        None => return -7i64,
                    };
                    let stopped_view = builtin::task_movable_child_completion(&stopped);
                    while handoff::drain_gate(0i32) & 32i32 == 0i32 {}
                    if !builtin::task_cancel_movable_scope(scope) { return -8i64; }
                    while !builtin::task_completion_is_ready(&stopped_view) {}
                    match builtin::task_take_movable_result_i64(&mut stopped) {
                        Ok(Some(None)) => {},
                        _ => return -9i64,
                    }
                    match builtin::task_submit_movable_child_i64(scope, handoff::move_once(source)) {
                        None => 7i64,
                        Some(_) => -10i64,
                    }
                });
                if claims != Some(7i64) { return 10; }
                let one_child = builtin::task_run_movable_scope_i64(|scope| {
                    let mut target = match builtin::task_submit_movable_child_i64(
                        scope, handoff::park_for_cancellation()) {
                        Some(child) => child,
                        None => return -1i64,
                    };
                    let target_view = builtin::task_movable_child_completion(&target);
                    let mut sibling = match builtin::task_submit_movable_child_i64(
                        scope, handoff::sibling_after_cancel()) {
                        Some(child) => child,
                        None => {
                            builtin::task_cancel_movable_scope(scope);
                            return -2i64;
                        },
                    };
                    let sibling_view = builtin::task_movable_child_completion(&sibling);
                    while handoff::drain_gate(0i32) & 1024i32 == 0i32 {}
                    if !builtin::task_cancel_movable_child_i64(&target)
                        || builtin::task_cancel_movable_child_i64(&target) {
                        builtin::task_cancel_movable_scope(scope);
                        return -3i64;
                    }
                    while !builtin::task_completion_is_ready(&target_view) {}
                    handoff::drain_gate(2048i32);
                    if builtin::task_cancel_movable_child_i64(&target) { return -4i64; }
                    match builtin::task_take_movable_result_i64(&mut target) {
                        Ok(Some(None)) => {},
                        _ => return -5i64,
                    }
                    match builtin::task_take_movable_result_i64(&mut target) {
                        Err(_) => {},
                        _ => return -6i64,
                    }
                    while !builtin::task_completion_is_ready(&sibling_view) {}
                    if builtin::task_cancel_movable_child_i64(&sibling) { return -7i64; }
                    match builtin::task_take_movable_result_i64(&mut sibling) {
                        Ok(Some(Some(53i64))) => {},
                        _ => return -8i64,
                    }
                    if !builtin::task_submit_movable_i64(scope, handoff::dynamic_child(source, 1i32)) {
                        return -9i64;
                    }
                    8i64
                });
                if one_child != Some(8i64) || handoff::completed(0i32) != 4i32 { return 12; }
                if !handoff::request_case(false, 4096i32, 8192i32)
                    || !handoff::request_case(true, 16384i32, 32768i32) { return 13; }
                if handoff::worker_id() != source || handoff::tls_exchange(17i32) != 17i32 { return 4; }
                if libc::errno_get() != 73i32 { return 5; }
                0
            }"""), *bind("main"),
        ]))
        invalid_closure = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], edited["revision"], "movable-scope-arity", [
                {**function("invalid", "() -> I64",
                            "{ builtin::task_run_movable_scope_i64(|| 1i64); 0i64 }"),
                 "provided_contract": edited["identities"]["plain"]},
            ],
        ), succeeds=False)
        assert "movable scope requires a one-argument admission closure" in invalid_closure["message"], invalid_closure
        blocking_worker = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], edited["revision"], "blocking-completion-worker", [
                {**function("invalid", "async (view: TaskCompletion) -> I64", """{
                    builtin::task_completion_block_for(&view, 0u32);
                    0i64
                }"""), "provided_contract": edited["identities"]["plain"]},
            ],
        ), succeeds=False)
        assert "can block the OS thread and requires a synchronous body" in blocking_worker["message"], blocking_worker
        local_operations = ("task_local_with_i64", "task_local_with_secondary_i64")
        for label, body, expected in (
            ("fls-arity", "{ builtin::task_local_with_i64(|| 1i64); 0i64 }",
             "task-local access requires one scoped parameter name"),
            ("fls-alias", "{ builtin::task_local_with_i64(|slot| { let alias = slot; *alias }); 0i64 }",
             "must use the scoped parameter only as a dereferenced I64"),
            ("fls-reborrow", "{ builtin::task_local_with_i64(|slot| { let alias = &mut *slot; *alias }); 0i64 }",
             "must use the scoped parameter only as a dereferenced I64"),
            ("fls-ref-pattern", "{ builtin::task_local_with_i64(|slot| { let ref alias = *slot; *alias }); 0i64 }",
             "must use the scoped parameter only as a dereferenced I64"),
            ("fls-closure-capture", "{ builtin::task_local_with_i64(|slot| { let read = || *slot; 0i64 }); 0i64 }",
             "must use the scoped parameter only as a dereferenced I64"),
            ("fls-await", "{ builtin::task_local_with_i64(|slot| { builtin::task_yield().await; *slot }); 0i64 }",
             "await requires an async function body"),
            ("fls-raw", "{ builtin__task_local_with_i64(|slot| *slot); 0i64 }",
             "may only be used in package builtin"),
        ):
            for operation in local_operations:
                rejected = client.call("apply_change_set", apply_request(
                    workspace["workspace_id"], edited["revision"], f"{label}-{operation}", [
                        {**function("invalid", "async () -> I64", body.replace("task_local_with_i64", operation)),
                         "provided_contract": edited["identities"]["plain"]},
                    ],
                ), succeeds=False)
                assert expected in rejected["message"], rejected
        report = client.call("verify_workspace", scope(edited))["report"]["report"]
        boundaries = {row["primitive"]: row for row in report["primitive_boundaries"]}
        for operation, blocks in [
            ("task_run_movable_i64", True), ("task_run_movable_pair_i64", True), ("task_switch_worker", False),
            ("task_run_movable_scope_i64", True), ("task_submit_movable_i64", False),
            ("task_local_with_i64", False), ("task_local_with_secondary_i64", False),
            ("task_close_movable_admission", False), ("task_cancel_movable_scope", False),
            ("task_submit_movable_child_i64", False), ("task_movable_child_completion", False),
            ("task_cancel_movable_child_i64", False),
            ("task_current_cancel_requested", False),
            ("task_cancel_checkpoint", False),
            ("task_take_movable_result_i64", False),
            ("task_completion_block_for", True),
        ]:
            row = boundaries[f"builtin__{operation}"]
            assert row["status"] == "ASSUMED", row
            assert row["primitive_contract"]["blocks_current_thread"] is blocks, row
        builtin_workspace = client.call("open_workspace", {"snapshot_id": builtin["snapshot_id"]})
        for operation in local_operations:
            local_boundary = boundaries[f"builtin__{operation}"]
            forged = client.call("apply_change_set", apply_request(
                builtin_workspace["workspace_id"], builtin_workspace["revision"], f"forged-{operation}", [
                    {"op": "put_function", "id": "forged",
                     "signature": "(callback: FiberLocalAccessI64) -> Result<I64,FiberLocalError>",
                     "canonical_body": f"{{ (builtin__{operation}(callback)) }}",
                     "provided_contract": local_boundary["contract_hash"], "arch": "x86_64", "os": "linux"},
                ],
            ), succeeds=False)
            assert "requires its exact registered Linux x86-64 declaration" in forged["message"], forged
        application = client.call("commit_workspace", scope(edited))
        refused = client.call("create_package", {"name": "handoff_refusal", "language_version": EDITION})
        nontransferable = client.call("apply_change_set", apply_request(
            refused["workspace_id"], 0, "handoff-refusal", [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
                function("borrow", "async (control: TaskCancelRef) -> I64", """{
                    builtin::task_switch_worker().await;
                    if builtin::task_cancel_requested(control) { 1i64 } else { 0i64 }
                }"""), *bind("borrow"),
                function("main", "() -> ExitStatus", """{
                    let control = builtin::task_cancel_new();
                    builtin::task_run_movable_i64(handoff_refusal::borrow(&control));
                    0
                }"""), *bind("main"),
            ],
        ))
        refused = client.call("commit_workspace", scope(nontransferable))
        rejected = client.call("build_package", {
            "snapshot_id": refused["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed" and "cannot be sent between threads safely" in rejected["message"], rejected
        borrowed = client.call("create_package", {"name": "handoff_borrowed", "language_version": EDITION})
        borrowed = client.call("apply_change_set", apply_request(
            borrowed["workspace_id"], 0, "movable-scope-borrowed-capture", [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
                function("read_later", "async (value: AtomicRef<I64>) -> I64", """{
                    builtin::task_yield().await;
                    builtin::atomic_load_i64(value, SeqCst)
                }"""), *bind("read_later"),
                function("main", "() -> ExitStatus", """{
                    let value = builtin::atomic_new_i64(0i64);
                    builtin::task_run_movable_scope_i64(|scope| {
                        builtin::task_submit_movable_i64(scope, handoff_borrowed::read_later(&value));
                        0i64
                    });
                    0
                }"""), *bind("main"),
            ],
        ))
        borrowed = client.call("commit_workspace", scope(borrowed))
        rejected = client.call("build_package", {
            "snapshot_id": borrowed["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed" and "does not live long enough" in rejected["message"], rejected
        escaped = client.call("create_package", {"name": "handoff_escaped_child", "language_version": EDITION})
        escaped = client.call("apply_change_set", apply_request(
            escaped["workspace_id"], 0, "movable-child-escape", [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
                function("child", "async () -> I64", "{ 15i64 }"), *bind("child"),
                function("main", "() -> ExitStatus", """{
                    let mut escaped = None;
                    builtin::task_run_movable_scope_i64(|scope| {
                        escaped = builtin::task_submit_movable_child_i64(scope, handoff_escaped_child::child());
                        0i64
                    });
                    match escaped { Some(_) => 1, None => 0 }
                }"""), *bind("main"),
            ],
        ))
        escaped = client.call("commit_workspace", scope(escaped))
        rejected = client.call("build_package", {
            "snapshot_id": escaped["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed" and "borrowed data escapes outside of closure" in rejected["message"], rejected

        for snapshot in (builtin, libc, application):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            output = client.call("build_package", {
                "snapshot_id": application["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                "native_archives": {file_digest(archive): str(archive)},
            })
            assert {row["symbol"] for row in output["native_imports"].values()} == {
                "handoff_worker_id", "handoff_tls_exchange", "handoff_completed_add", "handoff_drain_gate",
            }
            with step("command", f"run-stackless-handoff-{'optimized' if optimize else 'debug'}"):
                subprocess.run([output["artifact"]], check=True, timeout=12)

    from keyed_fls_target import check_keyed_fls

    check_keyed_fls(executable, root)

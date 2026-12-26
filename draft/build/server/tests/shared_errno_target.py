"""Check the runtime errno selector across independently linked ELF artifacts."""

import os
from pathlib import Path
import subprocess

from c_import_target import binding, declaration, make_archive
from libc_fixtures import export, load_libc, publish_package
from mcp_e2e import apply_request, scope, server
from run_timing import step


def check_shared_errno(executable, root):
    fixtures = Path(__file__).with_name("fixtures")
    with step("command", "compile-shared-errno-c"):
        archive = make_archive(root, "shared_errno_callback",
                               (fixtures / "shared_errno_callback.c").read_text(), "-O2")
        workers = make_archive(root, "shared_errno_worker",
                               (fixtures / "stackless_handoff.c").read_text(), "-O2")
    probe = declaration("probe", "probe_shared_errno", archive)
    probe["signature"] = "(expected: I32, expected_error: I32) -> U64"
    probe["c_import"].pop("signature")
    migrated = declaration("migrated_probe", "probe_migrated_io", archive)
    migrated["signature"] = "(expected: I32, worker_errno: I32) -> U64"
    migrated["c_import"].pop("signature")

    # This profile includes the libc slot wrappers in the shared suite catalog.
    with server(executable, root) as client:
        packages = load_libc(client.call, key="shared-errno",
                             pinned_fiber=True, stackless_handoff=True, blocking_offload=True)
        checked_fiber = author_checked_movable_errno(client, packages["builtin"], packages["libc"], workers)
        checked_offload = author_checked_movable_offload(client, packages, archive)
        observer = publish_package(client.call, "errno_observer", {"libc": packages["libc"]}, [
            *export("observe", "(slot: CMutPtr<I32>, expected: I32) -> Bool", """{
                unsafe {
                    let actual = libc::errno_location();
                    actual == slot && *actual == expected && libc::errno_get() == expected
                }
            }""", c_symbol="llmlang_c_observe_errno"),
            *export("invoke_errno", "(callback: CFunction<CMutPtr<I32>,I32>, expected_after: I32) -> I32",
                    """{
                unsafe {
                    let slot = libc::errno_location();
                    let result = match c_invoke(callback, slot) {
                        Some(value) => value,
                        None => return -1i32,
                    };
                    if libc::errno_location() != slot || libc::errno_get() != expected_after {
                        return -2i32;
                    }
                    result
                }
            }""", c_symbol="llmlang_c_invoke_errno"),
        ])
        consumer = publish_package(client.call, "shared_errno", {
            "builtin": packages["builtin"], "libc": packages["libc"],
        }, [
            probe, *binding("probe", target=True),
            migrated, *binding("migrated_probe", target=True),
            declaration("delegate_c", "probe_delegated_errno", archive), *binding("delegate_c", target=True),
            declaration("worker_id_c", "handoff_worker_id", workers), *binding("worker_id_c", target=True),
            declaration("tls_exchange_c", "handoff_tls_exchange", workers), *binding("tls_exchange_c", target=True),
            *export("observe", "(expected: I32, expected_error: I32) -> U64",
                    "{ shared_errno::probe(expected, expected_error) }"),
            *export("observe_migrated_io", "(expected: I32, worker_errno: I32) -> U64",
                    "{ shared_errno::migrated_probe(expected, worker_errno) }"),
            *export("delegate", "(destination: I32) -> I64",
                    "{ shared_errno::delegate_c(destination) as I64 }"),
            *export("worker_id", "() -> I32", "{ shared_errno::worker_id_c(0i32) }"),
            *export("tls_exchange", "(value: I32) -> I32", "{ shared_errno::tls_exchange_c(value) }"),
            *export("slot_address", "safe () -> U64", "{ unsafe { libc::errno_location() as U64 } }"),
            *export("child", "async (expected: I32) -> I64", """{
                let address = shared_errno::observe(0i32, 0i32);
                if address == 0u64 { return -1i64; }
                libc::errno_set(expected + 24i32);
                builtin::task_yield().await;
                if libc::errno_get() != expected + 24i32 { return -2i64; }
                if shared_errno::observe(expected + 24i32, expected) != address { return -3i64; }
                if libc::errno_get() != expected { return -4i64; }
                address as I64
            }"""),
            *export("move_once", "async (source: I32) -> I64", """{
                if shared_errno::worker_id() != source || libc::errno_get() != 0i32 {
                    return -1i64;
                }
                if shared_errno::tls_exchange(17i32) != 17i32 { return -2i64; }
                libc::errno_set(61i32);
                let address = shared_errno::slot_address();
                if address == 0u64 || shared_errno::observe(61i32, 0i32) != address { return -3i64; }
                match builtin::task_offload_libc_i64(move || shared_errno::delegate(source)).await {
                    None => {},
                    Some(_) => return -10i64,
                }
                if !builtin::task_switch_worker().await { return -4i64; }
                let destination = shared_errno::worker_id();
                if destination <= 0i32 || destination == source { return -5i64; }
                if shared_errno::tls_exchange(44i32) != 0i32 { return -6i64; }
                builtin::task_yield().await;
                if shared_errno::worker_id() != destination || shared_errno::tls_exchange(44i32) != 44i32 {
                    return -7i64;
                }
                if libc::errno_get() != 61i32 || shared_errno::slot_address() != address { return -8i64; }
                if shared_errno::observe_migrated_io(61i32, 93i32) != address
                    || libc::errno_get() != 9i32 { return -9i64; }
                libc::errno_set(61i32);
                match builtin::task_offload_libc_i64(move || shared_errno::delegate(destination)).await {
                    Some(receipt) if receipt.value == -1i64 && receipt.errno == 9i32 => {
                        if shared_errno::worker_id() != destination
                            || shared_errno::tls_exchange(44i32) != 44i32
                            || shared_errno::observe(61i32, 0i32) != address {
                            return -11i64;
                        }
                        libc::errno_set(receipt.errno);
                    }
                    _ => return -12i64,
                }
                if shared_errno::observe(9i32, 0i32) != address { return -13i64; }
                libc::errno_get() as I64
            }"""),
            *export("fiber", "() -> I64 effects(suspends)", """{
                let address = shared_errno::observe(0i32, 0i32);
                if address == 0u64 { return -1i64; }
                libc::errno_set(33i32);
                if !builtin::task_fiber_yield() { return -2i64; }
                if libc::errno_get() != 33i32 { return -3i64; }
                if shared_errno::observe(33i32, 9i32) != address { return -4i64; }
                if libc::errno_get() != 9i32 { return -5i64; }
                address as I64
            }"""),
            *export("separate", "(first: I64, second: I64, worker: I64) -> Bool", """{
                first > 0i64 && second > 0i64 && first != second && first != worker && second != worker
            }"""),
            *export("main", "() -> ExitStatus", """{
                let slot = unsafe { libc::errno_location() };
                libc::errno_set(87i32);
                if shared_errno::observe(87i32, 0i32) != slot as U64 { return 1; }
                let results = builtin::task_run_pair_i64(shared_errno::child(9i32), shared_errno::child(11i32));
                match results {
                    Some(pair) if shared_errno::separate(pair.first, pair.second, slot as I64) => {},
                    _ => return 2,
                }
                if shared_errno::observe(87i32, 0i32) != slot as U64 { return 3; }
                let mixed = builtin::task_run_fiber_pair_i64(|| shared_errno::fiber(), shared_errno::child(11i32));
                match mixed {
                    Some(pair) if shared_errno::separate(pair.first, pair.second, slot as I64) => {},
                    _ => return 4,
                }
                if unsafe { libc::errno_location() } != slot { return 5; }
                if shared_errno::observe(87i32, 0i32) != slot as U64 { return 6; }
                let source = shared_errno::worker_id();
                if source <= 0i32 || shared_errno::tls_exchange(17i32) != 0i32 { return 7; }
                match builtin::task_run_movable_pair_i64(shared_errno::move_once(source), shared_errno::child(11i32)) {
                    Some(pair) if pair.first == 9i64 && pair.second > 0i64 && pair.second != slot as I64 => {},
                    _ => return 8,
                }
                if shared_errno::worker_id() != source || shared_errno::tls_exchange(17i32) != 17i32 {
                    return 9;
                }
                if shared_errno::observe(87i32, 0i32) != slot as U64 { return 10; }
                0
            }"""),
        ])

    with server(executable, root / "shared-errno-fresh") as client:
        for package in (*packages.values(), observer, consumer, checked_fiber, checked_offload):
            restored = client.call("import_package", {"path": package["package_path"]})
            assert restored["snapshot_id"] == package["snapshot_id"], restored
        for optimize in (False, True):
            target = {"target": "linux-x86_64", "optimize": optimize}
            library = client.call("build_package", {
                **target, "snapshot_id": packages["libc"]["snapshot_id"], "artifact_kind": "c_shared",
            })
            callback = client.call("build_package", {
                **target, "snapshot_id": observer["snapshot_id"], "artifact_kind": "c_shared",
            })
            client.install_archives(archive, workers)
            program = client.call("build_package", {
                **target, "snapshot_id": consumer["snapshot_id"],
            })
            assert {row["symbol"] for row in program["native_imports"].values()} == {
                "probe_shared_errno", "probe_delegated_errno", "handoff_worker_id", "handoff_tls_exchange",
                "probe_migrated_io",
            }
            provider = program["runtime_provider"]
            assert provider == library["runtime_provider"] == callback["runtime_provider"], (
                program, library, callback,
            )
            assert Path(provider["artifact"]).is_file(), provider
            label = "optimized" if optimize else "debug"
            with step("command", f"inspect-shared-errno-{label}"):
                for output in (library, callback, program):
                    dynamic = subprocess.check_output(["readelf", "-d", output["artifact"]], text=True, timeout=5)
                    assert f"Shared library: [{provider['soname']}]" in dynamic, dynamic
            environment = {
                **os.environ,
                "LLMLANG_TEST_LIBC_PATH": library["artifact"],
                "LLMLANG_TEST_ERRNO_OBSERVER_PATH": callback["artifact"],
            }
            with step("command", f"run-shared-errno-{label}"):
                subprocess.run([program["artifact"]], check=True, timeout=10, env=environment)
            check_header_errno_context(root, library, callback, provider, optimize)
            check_movable_fiber_errno(root, provider, workers, optimize, environment)
            check_checked_movable_errno(root, client, checked_fiber, library, provider, target)
            client.install_archives(archive)
            program = client.call("build_package", {
                **target, "snapshot_id": checked_offload["snapshot_id"],
            })
            assert {row["symbol"] for row in program["native_imports"].values()} == {
                "probe_checked_movable_receipt", "prepare_fiber_cancel_read", "run_fiber_cancel_read",
                "wait_fiber_cancel_read", "release_fiber_cancel_read", "verify_fiber_cancel_read_closed",
            }
            assert program["runtime_provider"] == provider, program
            check_movable_offload_receipt(root, library, program, optimize, environment)

            check_task_errno_callback(root, client, packages, library, target, environment)


def check_task_errno_callback(root, client, packages, library, target, environment):
    level = "O3" if target["optimize"] else "O0"
    name = f"task_errno_callback_{level.lower()}"
    source = Path(__file__).with_name("fixtures") / "fls_errno_function_pointer.c"
    with step("compiler", f"cc-fls-errno-function-pointer-{level}"):
        archive = make_archive(root, name, source.read_text(), f"-{level}")
    imports = []
    for interface, symbol in (
        ("find_callback", "find_task_errno_callback"),
        ("find_worker_callback", "find_worker_errno_callback"),
    ):
        chooser = declaration(interface, symbol, archive)
        chooser["signature"] = "(unused: I32) -> CFunction<CMutPtr<I32>,I32,I32,I32>"
        chooser["c_import"].pop("signature")
        imports.extend([chooser, *binding(interface, target=True)])
    for interface, symbol in (
        ("worker_id", "task_errno_worker_id"),
        ("host_errno_exchange", "exchange_task_host_errno"),
        ("worker_errno_exchange", "exchange_task_worker_errno"),
    ):
        native = f"{interface}_c"
        imports.extend([
            declaration(native, symbol, archive), *binding(native, target=True),
            *export(interface, "safe (value: I32) -> I32", f"{{ {name}::{native}(value) }}"),
        ])

    # The task-side test has one fixed synchronous C target. An arbitrary
    # CFunction has no inline effect bound. Exercise that refusal separately
    # and keep actual indirect invocation on the delegated worker below.
    direct = declaration("update_task", "update_task_errno", archive)
    direct["signature"] = "(slot: CMutPtr<I32>, expected: I32, replacement: I32) -> I32"
    direct["c_import"].pop("signature")
    imports.extend([direct, *binding("update_task", target=True)])

    program = publish_package(client.call, name, {
        "builtin": packages["builtin"], "libc": packages["libc"],
    }, [
        *imports,
        *export("slot_address", "safe () -> U64", "{ unsafe { libc::errno_location() as U64 } }"),
        *export("invoke", "safe (seed: I32, replacement: I32) -> Bool", """{
            unsafe {
                let slot = libc::errno_location();
                let worker = task_errno_callback::worker_id(0i32);
                let observed = task_errno_callback::update_task(slot, seed, replacement);
                observed == worker && task_errno_callback::worker_id(0i32) == worker
                    && libc::errno_location() == slot && libc::errno_get() == replacement
            }
        }""".replace("task_errno_callback::", f"{name}::")),
        *export("invoke_unclassified", "safe (seed: I32, replacement: I32) -> Bool", """{
            unsafe {
                let slot = libc::errno_location();
                let worker = task_errno_callback::worker_id(0i32);
                let callback = task_errno_callback::find_callback(0i32);
                match c_invoke(callback, slot, seed, replacement) {
                    Some(observed) => observed == worker && task_errno_callback::worker_id(0i32) == worker
                        && libc::errno_location() == slot && libc::errno_get() == replacement,
                    None => false,
                }
            }
        }""".replace("task_errno_callback::", f"{name}::")),
        *export("child", "async (seed: I32, replacement: I32) -> I64", """{
            let address = task_errno_callback::slot_address();
            if address == 0u64 || libc::errno_get() != 0i32 { return -1i64; }
            libc::errno_set(seed);
            builtin::task_yield().await;
            if !task_errno_callback::invoke(seed, replacement) { return -2i64; }
            builtin::task_yield().await;
            if libc::errno_get() != replacement || task_errno_callback::slot_address() != address {
                return -3i64;
            }
            address as I64
        }""".replace("task_errno_callback::", f"{name}::")),
        *export("fiber", "() -> I64 effects(suspends)", """{
            let address = task_errno_callback::slot_address();
            if address == 0u64 || libc::errno_get() != 0i32 { return -1i64; }
            libc::errno_set(37i32);
            if !task_errno_callback::invoke(37i32, 137i32) { return -2i64; }
            if !builtin::task_fiber_yield() { return -3i64; }
            if task_errno_callback::slot_address() != address
                || !task_errno_callback::invoke(137i32, 237i32) {
                return -4i64;
            }
            address as I64
        }""".replace("task_errno_callback::", f"{name}::")),
        *export("move_once", "async (source: I32) -> I64", """{
            let address = task_errno_callback::slot_address();
            if address == 0u64 || task_errno_callback::worker_id(0i32) != source
                || libc::errno_get() != 0i32 || task_errno_callback::worker_errno_exchange(99i32) != 99i32 {
                return -1i64;
            }
            libc::errno_set(61i32);
            let source_host_before = task_errno_callback::host_errno_exchange(91i32);
            let source_called = task_errno_callback::invoke(61i32, 161i32);
            let source_host_after = task_errno_callback::host_errno_exchange(source_host_before);
            if !source_called || source_host_after != 91i32 { return -2i64; }
            if !builtin::task_switch_worker().await { return -3i64; }
            let destination = task_errno_callback::worker_id(0i32);
            if destination == source || task_errno_callback::slot_address() != address
                || libc::errno_get() != 161i32 { return -4i64; }

            let host_before = task_errno_callback::host_errno_exchange(92i32);
            let worker_before = task_errno_callback::worker_errno_exchange(199i32);
            let called = task_errno_callback::invoke(161i32, 261i32);
            let applied = if called && task_errno_callback::host_errno_exchange(92i32) == 92i32 {
                let captured = 107i32;
                match builtin::task_offload_libc_i64(move || task_errno_callback::invoke_offloaded(captured)).await {
                    Some(receipt) if receipt.value > 0i64 && receipt.value != source as I64
                        && receipt.value != destination as I64 && receipt.errno == captured => {
                        if task_errno_callback::slot_address() != address || libc::errno_get() != 261i32
                            || task_errno_callback::worker_errno_exchange(199i32) != 199i32 {
                            false
                        } else {
                            let host_at_receipt = task_errno_callback::host_errno_exchange(92i32);
                            libc::errno_set(receipt.errno);
                            let host_after_apply = task_errno_callback::host_errno_exchange(host_at_receipt);
                            host_after_apply == 92i32 && task_errno_callback::slot_address() == address
                                && libc::errno_get() == captured
                        }
                    }
                    _ => false,
                }
            } else { false };
            let worker_after = task_errno_callback::worker_errno_exchange(worker_before);
            task_errno_callback::host_errno_exchange(host_before);
            if !applied || task_errno_callback::worker_id(0i32) != destination
                || worker_before != 0i32 || worker_after != 199i32 {
                return -5i64;
            }
            address as I64
        }""".replace("task_errno_callback::", f"{name}::")),
        *export("invoke_offloaded", "safe (replacement: I32) -> I64", """{
            unsafe {
                let slot = libc::errno_location();
                let callback = task_errno_callback::find_worker_callback(0i32);
                match c_invoke(callback, slot, 0i32, replacement) {
                    Some(worker) if worker > 0i32 && libc::errno_location() == slot
                        && libc::errno_get() == replacement => worker as I64,
                    _ => -1i64,
                }
            }
        }""".replace("task_errno_callback::", f"{name}::")),
        *export("delegate_callback", "() -> I64 effects(suspends, movable)", """{
            libc::errno_set(61i32);
            if !builtin::task_fiber_switch_worker() { return -1i64; }
            let marker = 137i32;
            match builtin::task_fiber_offload_libc_i64(move || task_errno_callback::invoke_offloaded(marker)) {
                Some(receipt) if receipt.value > 0i64 && receipt.errno == 137i32 => {
                    if libc::errno_get() != 61i32 { return -2i64; }
                    libc::errno_set(receipt.errno);
                }
                _ => return -3i64,
            }
            if libc::errno_get() == 137i32 { 1i64 } else { -4i64 }
        }""".replace("task_errno_callback::", f"{name}::")),
        *export("main", "() -> ExitStatus", """{
            let caller = task_errno_callback::slot_address();
            libc::errno_set(87i32);
            match builtin::task_run_pair_i64(task_errno_callback::child(61i32, 161i32),
                                           task_errno_callback::child(73i32, 173i32)) {
                Some(pair) if pair.first > 0i64 && pair.second > 0i64 && pair.first != pair.second
                    && pair.first as U64 != caller && pair.second as U64 != caller => {},
                _ => return 1,
            }
            if task_errno_callback::slot_address() != caller || libc::errno_get() != 87i32 { return 2; }

            libc::errno_set(93i32);
            match builtin::task_run_fiber_pair_i64(|| task_errno_callback::fiber(),
                                                 task_errno_callback::child(41i32, 141i32)) {
                Some(pair) if pair.first > 0i64 && pair.second > 0i64 && pair.first != pair.second
                    && pair.first as U64 != caller && pair.second as U64 != caller => {},
                _ => return 3,
            }
            if task_errno_callback::slot_address() != caller || libc::errno_get() != 93i32 { return 4; }

            libc::errno_set(99i32);
            let source = task_errno_callback::worker_id(0i32);
            let moved = builtin::task_run_movable_pair_i64(task_errno_callback::move_once(source),
                                                         task_errno_callback::child(51i32, 151i32));
            match moved {
                Some(pair) if pair.first > 0i64 && pair.second > 0i64 && pair.first != pair.second
                    && pair.first as U64 != caller && pair.second as U64 != caller => {},
                _ => return 5,
            }
            if task_errno_callback::worker_id(0i32) != source || task_errno_callback::slot_address() != caller
                || libc::errno_get() != 99i32 { return 6; }

            libc::errno_set(103i32);
            if builtin::task_run_movable_fiber_i64(|| task_errno_callback::delegate_callback()) != Some(1i64) {
                return 7;
            }
            if task_errno_callback::slot_address() != caller || libc::errno_get() != 103i32 { return 8; }
            0
        }""".replace("task_errno_callback::", f"{name}::")),
    ])
    restored = client.call("import_package", {"path": program["package_path"]})
    assert restored["snapshot_id"] == program["snapshot_id"], restored
    workspace = client.call("open_workspace", {"snapshot_id": program["snapshot_id"]})
    for label, signature in (("async", "async () -> Bool"), ("fiber", "() -> Bool effects(suspends)")):
        rejected = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], f"opaque-callback-{label}", [
                {"op": "put_contract", "id": "plain", "rules": []},
                *export("opaque_callback", signature, f"{{ {name}::invoke_unclassified(61i32, 137i32) }}"),
            ],
        ), succeeds=False)
        assert rejected["code"] == "ValidationFailed", rejected
        assert "inline coroutine invocation requires a no-thread-block guarantee" in rejected["message"], rejected
        assert f"{name}::invoke_unclassified -> c_invoke" in rejected["message"], rejected
    invoke = f"if !{name}::invoke(61i32, 137i32) {{ return -1i64; }}"
    switch = "if !builtin::task_fiber_switch_worker() { return -2i64; }"
    for label, first, second in (("before", invoke, switch), ("after", switch, invoke)):
        with step("scenario", f"reject-inline-movable-fiber-callback-{label}-{level}"):
            rejected = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], workspace["revision"], f"inline-callback-{label}", [
                    {"op": "put_contract", "id": "plain", "rules": []},
                    *export("inline_callback", "() -> I64 effects(suspends, movable)",
                            f"{{ libc::errno_set(61i32); {first} {second} 1i64 }}"),
                ],
            ), succeeds=False)
            assert rejected["code"] == "ValidationFailed", rejected
            assert "movable fiber requires an explicitly movable direct provider" in rejected["message"], rejected

    client.install_archives(archive)
    output = client.call("build_package", {
        **target, "snapshot_id": program["snapshot_id"],
    })
    assert output["runtime_provider"] == library["runtime_provider"], output
    with step("command", f"run-fls-errno-function-pointer-{level}"):
        subprocess.run([output["artifact"]], check=True, timeout=10, env=environment)


def author_checked_movable_errno(client, builtin, libc, workers):
    workspace = client.call("create_package", {"name": "checked_movable_errno", "language_version": "2.5.8.1.1"})
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "movable-errno", [
        {"op": "set_version", "version": "1", "expected_version": None},
        plain,
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "pin_dependency", "name": "libc", "version": libc["version"], "expected_version": None},
        *export("entry", "() -> I64 effects(suspends, movable)", """{
            if libc::errno_get() != 0i32 { return -1i64; }
            libc::errno_set(61i32);
            if !builtin::task_fiber_switch_worker() { return -2i64; }
            if libc::errno_get() != 61i32 { return -3i64; }
            libc::errno_set(93i32);
            if !builtin::task_fiber_yield() { return -4i64; }
            if libc::errno_get() == 93i32 { 19i64 } else { -5i64 }
        }"""),
        *export("main", "() -> ExitStatus", """{
            libc::errno_set(87i32);
            if builtin::task_run_movable_fiber_i64(|| checked_movable_errno::entry()) != Some(19i64) {
                return 1;
            }
            if libc::errno_get() == 87i32 { 0 } else { 2 }
        }"""),
    ]))
    for label, extra, source in (
        ("errno-pointer", [], "{ libc::errno_location(); 0i64 }"),
        ("ordinary-c", [declaration("worker_c", "handoff_worker_id", workers), *binding("worker_c", target=True)],
         "{ checked_movable_errno::worker_c(0i32); 0i64 }"),
    ):
        rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], edited["revision"], label, [
            plain, *extra, *export("invalid", "() -> I64 effects(suspends, movable)", source),
        ]), succeeds=False)
        assert "movable fiber requires an explicitly movable direct provider" in rejected["message"], rejected
    return client.call("commit_workspace", scope(edited))


def author_checked_movable_offload(client, packages, archive):
    name = "checked_movable_offload"
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    signature = "() -> I64 effects(suspends, movable)"
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    cancellation_imports = [
        operation
        for name, symbol in (
            ("prepare_read", "prepare_fiber_cancel_read"),
            ("read_c", "run_fiber_cancel_read"),
            ("wait_read", "wait_fiber_cancel_read"),
            ("release_read", "release_fiber_cancel_read"),
            ("verify_closed", "verify_fiber_cancel_read_closed"),
        )
        for operation in (declaration(name, symbol, archive), *binding(name, target=True))
    ]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "valid-offload", [
        {"op": "set_version", "version": "1", "expected_version": None},
        plain,
        *({"op": "pin_dependency", "name": dep, "version": packages[dep]["version"], "expected_version": None}
          for dep in ("builtin", "libc", "stdlib")),
        declaration("delegate_c", "probe_checked_movable_receipt", archive), *binding("delegate_c", target=True),
        *cancellation_imports,
        *export("delegate", "(destination: I32) -> I64", "{ checked_movable_offload::delegate_c(destination) as I64 }"),
        *export("blocking_read", "(descriptor: I32) -> I64",
                "{ checked_movable_offload::read_c(descriptor) as I64 }"),
        *export("entry", signature, """{
            let marker = 0i32;
            match builtin::task_fiber_offload_libc_i64(move || checked_movable_offload::delegate(marker)) {
                None => {},
                _ => return -1i64,
            }
            libc::errno_set(61i32);
            if libc::errno_get() != 61i32 { return -6i64; }
            if !builtin::task_fiber_switch_worker() { return -2i64; }
            if libc::errno_get() != 61i32 { return -7i64; }
            match builtin::task_fiber_offload_libc_i64(move || checked_movable_offload::delegate(marker)) {
                Some(receipt) if receipt.value == -1i64 && receipt.errno == 9i32 => {
                    if libc::errno_get() != 61i32 { return -3i64; }
                    libc::errno_set(receipt.errno);
                }
                _ => return -4i64,
            }
            let expected = 9i32;
            let expected = { let borrowed = &expected; *borrowed };
            if libc::errno_get() == expected { 19i64 } else { -5i64 }
        }"""),
        *export("cancelled_entry", signature, """{
            match stdlib::io::stdin() {
                Ok(owner) => {
                    let descriptor = resource::get(&owner);
                    libc::errno_set(73i32);
                    if !builtin::task_fiber_switch_worker() { return -1i64; }
                    match builtin::task_fiber_offload_libc_i64(move || checked_movable_offload::blocking_read(descriptor)) {
                        None => {
                            if libc::errno_get() != 73i32 { return -2i64; }
                            builtin::task_fiber_cancel_current();
                            -3i64
                        }
                        _ => -4i64,
                    }
                }
                Err(_) => -5i64,
            }
        }"""),
        *export("request_cancel", "(request: MovableFiberCancelRequestRef) -> I64", """{
            if checked_movable_offload::wait_read(0i32) != 1i32 { return -1i64; }
            let requested = builtin::task_request_movable_fiber_cancel(request);
            let released = checked_movable_offload::release_read(0i32);
            if !requested || released != 1i32 { return -2i64; }
            19i64
        }"""),
        *export("main", "() -> ExitStatus", """{
            let caller = unsafe { libc::errno_location() };
            libc::errno_set(87i32);
            if builtin::task_run_movable_fiber_i64(|| checked_movable_offload::entry()) != Some(19i64) {
                return 1;
            }
            if libc::errno_get() != 87i32 || unsafe { libc::errno_location() } != caller { return 2; }
            if checked_movable_offload::prepare_read(0i32) != 1i32 { return 3; }
            match builtin::task_run_cancellable_movable_fiber_pair_i64(
                || checked_movable_offload::cancelled_entry(),
                |request| checked_movable_offload::request_cancel(request)) {
                Some(pair) if pair.first == None && pair.second == Some(19i64) => {},
                _ => return 4,
            }
            if checked_movable_offload::verify_closed(0i32) != 1i32 { return 5; }
            if libc::errno_get() == 87i32 { 0 } else { 6 }
        }"""),
    ]))
    for label, source, diagnostic in (
        ("ordinary-also", """{
            builtin::task_fiber_offload_libc_i64(move || checked_movable_offload::delegate(0i32));
            checked_movable_offload::delegate(0i32)
        }""", "movable fiber requires an explicitly movable direct provider"),
        ("borrowed-closure", """{
            builtin::task_fiber_offload_libc_i64(|| checked_movable_offload::delegate(0i32));
            0i64
        }""", "task offload requires a zero-argument move closure making one direct call"),
        ("nested-call", """{
            builtin::task_fiber_offload_libc_i64(move || checked_movable_offload::delegate(libc::errno_get()));
            0i64
        }""", "task offload requires a zero-argument move closure making one direct call"),
        ("captured-scalar-borrow", """{
            let scalar = 0i32;
            let borrowed = &scalar;
            builtin::task_fiber_offload_libc_i64(move || checked_movable_offload::delegate(borrowed));
            0i64
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("returned-borrow", """{
            match stdlib::io::stdin() {
                Ok(owner) => {
                    let descriptor = resource::get(&owner);
                    if descriptor == 0i32 { 1i64 } else { 2i64 }
                }
                Err(_) => -1i64,
            }
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("copied-descriptor-through-shared-reference", """{
            match stdlib::io::stdin() {
                Ok(owner) => {
                    let descriptor = resource::get(&owner);
                    if !builtin::task_fiber_switch_worker() { return -1i64; }
                    let copied = { let borrowed = &descriptor; *borrowed };
                    if copied == 0i32 { 1i64 } else { 2i64 }
                }
                Err(_) => -1i64,
            }
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("copied-descriptor-through-exclusive-reference", """{
            match stdlib::io::stdin() {
                Ok(owner) => {
                    let descriptor = resource::get(&owner);
                    if !builtin::task_fiber_switch_worker() { return -1i64; }
                    let mut scalar = 0i32;
                    let copied = { let borrowed = &mut scalar; *borrowed = descriptor; *borrowed };
                    if copied == 0i32 { 1i64 } else { 2i64 }
                }
                Err(_) => -1i64,
            }
        }""", "movable fiber frames require scalar locals and direct calls"),
    ):
        rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], edited["revision"], label, [
            plain, *export("invalid", signature, source),
        ]), succeeds=False)
        assert diagnostic in rejected["message"], rejected
    return client.call("commit_workspace", scope(edited))


def check_movable_offload_receipt(root, library, program, optimize, environment):
    level = 3 if optimize else 0
    source = Path(__file__).with_name("fixtures") / "movable_offload_receipt.c"
    preload = root / f"libmovable-offload-receipt-O{level}.so"
    with step("compiler", f"cc-movable-offload-receipt-O{level}"):
        subprocess.run([
            "cc", "-std=c17", "-D_GNU_SOURCE", "-Wall", "-Wextra", "-Werror", f"-O{level}",
            "-shared", "-fPIC", source, library["runtime_provider"]["artifact"],
            "-pthread", "-ldl", "-o", preload,
        ], check=True, timeout=30)
    with step("command", f"run-checked-movable-offload-O{level}"):
        subprocess.run([program["artifact"]], check=True, timeout=10,
                       env={**environment, "LD_PRELOAD": str(preload)})


def check_checked_movable_errno(root, client, package, library, provider, target):
    artifact = client.call("build_package", {**target, "snapshot_id": package["snapshot_id"]})
    assert artifact["runtime_provider"] == provider, artifact
    level = 3 if target["optimize"] else 0
    source = Path(__file__).with_name("fixtures") / "movable_errno_destination.c"
    preload = root / f"libdestination-errno-O{level}.so"
    with step("compiler", f"cc-movable-errno-destination-O{level}"):
        subprocess.run([
            "cc", "-std=c17", "-D_GNU_SOURCE", "-Wall", "-Wextra", "-Werror", f"-O{level}",
            "-include", library["header"], "-shared", "-fPIC", source, library["artifact"],
            "-pthread", "-ldl", "-o", preload,
        ], check=True, timeout=30)
    with step("command", f"run-checked-movable-errno-O{level}"):
        subprocess.run([artifact["artifact"]], check=True, timeout=10,
                       env={**os.environ, "LD_PRELOAD": str(preload)})


def check_header_errno_context(root, library, callback, provider, optimize):
    source = Path(__file__).with_name("fixtures") / "shared_errno_header.c"
    level = 3 if optimize else 0
    binary = root / f"shared-errno-header-O{level}"
    provider_elf = Path(provider["artifact"])
    with step("compiler", f"cc-shared-errno-header-O{level}"):
        subprocess.run([
            "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
            "-DLLMLANG_USE_LIBC_ERRNO", "-include", "errno.h", "-include", library["header"],
            "-include", callback["header"],
            source, library["artifact"], callback["artifact"], provider_elf,
            f"-Wl,-rpath,{provider_elf.parent}",
            "-o", binary,
        ], check=True, timeout=30)
    with step("command", f"run-shared-errno-header-O{level}"):
        subprocess.run([binary], check=True, timeout=10)


def check_movable_fiber_errno(root, provider, workers, optimize, environment):
    runtime = Path(__file__).resolve().parents[3] / "src/server"
    fixture = Path(__file__).with_name("fixtures") / "movable_shared_errno.rs"
    harness = root / "movable-shared-errno.rs"
    harness.write_text(
        '#![allow(dead_code, unused_imports)]\n'
        f'#[path = "{runtime / "native_fiber_stack.rs"}"]\nmod native_fiber_stack;\n'
        f'include!("{runtime / "native_local_tasks.rs"}");\n'
        f'include!("{fixture}");\n',
        encoding="utf-8",
    )
    level = 3 if optimize else 0
    with step("compiler", f"cc-movable-fiber-errno-O{level}"):
        source = fixture.with_name("shared_errno_callback.c")
        archive = make_archive(root, f"movable_fiber_errno_O{level}", source.read_text(), f"-O{level}")
    binary = root / f"movable-shared-errno-O{level}"
    provider_elf = Path(provider["artifact"])
    compiler = os.environ.get("RUSTC", "rustc")
    with step("compiler", f"rustc-movable-fiber-errno-O{level}"):
        subprocess.run([
            compiler, "--edition=2021", "--cfg", "llmlang_stackful",
            "--cfg", "llmlang_shared_context", "-C", f"opt-level={level}",
            "-C", f"link-arg={archive}", "-C", f"link-arg={workers}",
            "-C", f"link-arg={provider_elf}", "-C", f"link-arg=-Wl,-rpath,{provider_elf.parent}",
            harness, "-o", binary,
        ], check=True, timeout=60)
    with step("command", f"run-movable-fiber-errno-O{level}"):
        dynamic = subprocess.check_output(["readelf", "-d", binary], text=True, timeout=5)
        assert f"Shared library: [{provider['soname']}]" in dynamic, dynamic
        subprocess.run([binary], check=True, timeout=10, env=environment)

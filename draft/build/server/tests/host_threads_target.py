"""Check Linux hosted thread operations through authored and imported LLMLang."""

import json
import os
from pathlib import Path
import subprocess

from atomic_builtins import EDITION, publish
from mcp_e2e import apply_request, local, published_verification_runs, scope, server
import run_timing


def check_selected_thread_effect(client, builtin):
    workspace = client.call("create_package", {"name": "thread_summary", "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    plain = local("plain")

    def function(name, signature, body):
        return {"op": "put_function", "id": name, "signature": signature,
                "canonical_body": body, "provided_contract": plain}

    def bind(name, provider):
        return [
            {"op": "put_interface", "id": f"{name}_api", "name": name, "public_contract": plain},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(provider),
             "expected_implementation": None},
        ]

    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "selected-thread-effect", [
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        function("nonblocking", "() -> I64", """{
            match builtin::thread_local_with_i64(|| 17i64, |value| *value) {
                Ok(value) => value,
                Err(_) => -1i64,
            }
        }"""),
        function("blocking", "() -> I64", """{
            match builtin::thread_spawn_i64(move || 23i64) {
                Ok(worker) => match builtin::thread_join_i64(worker) {
                    Ok(value) => value,
                    Err(_) => -1i64,
                },
                Err(_) => -2i64,
            }
        }"""), *bind("host", "blocking"),
        *bind("selected", "nonblocking"),
        function("forward", "() -> I64", "{ thread_summary::selected() }"), *bind("forward", "forward"),
        function("work", "async () -> I64", "{ thread_summary::forward() }"), *bind("work", "work"),
        function("main", "() -> ExitStatus", """{
            if thread_summary::host() != 23i64 { return 1; }
            match builtin::task_run_pair_i64(thread_summary::work(), thread_summary::work()) {
                Some(pair) if pair.first == 17i64 && pair.second == 17i64 => 0,
                _ => 2,
            }
        }"""), *bind("main", "main"),
    ]))
    ids = edited["identities"]
    rejected = client.call("apply_change_set", apply_request(workspace_id, edited["revision"], "blocking-rebind", [
        {"op": "bind", "interface": ids["selected_api"], "implementation": ids["blocking"],
         "expected_implementation": ids["nonblocking"]},
    ]), succeeds=False)
    assert "thread_block" in rejected["message"], rejected
    assert "thread_summary::forward -> thread_summary::selected -> builtin::thread_join_i64" in rejected["message"], rejected
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == edited["revision"]

    committed = client.call("commit_workspace", scope(edited))
    artifact = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    subprocess.run([artifact["artifact"]], check=True, timeout=10)


def check_host_threads(client, directory, executable):
    directory = Path(directory)
    primitives = publish(client.call, host_threads=True)
    check_selected_thread_effect(client, primitives)
    workspace = client.call("create_package", {"name": "thread_check", "language_version": EDITION})
    plain = local("plain")
    source = """{
        let parent = builtin::thread_local_with_i64(|| 41i64, |value| *value);
        let seed = 19i64;
        let worker: Result<Thread<I64>, ThreadSpawnError> = builtin::thread_spawn_i64(move || {
            let first = builtin::thread_local_with_i64(|| {
                match builtin::thread_local_with_i64(|| 99i64, |value| *value) {
                    Err(_) => seed,
                    Ok(_) => 0i64,
                }
            }, |value| *value);
            let second = builtin::thread_local_with_i64(|| 101i64, |value| *value);
            match (first, second) {
                (Ok(19), Ok(19)) => 19i64,
                _ => 0i64,
            }
        });
        let result = match worker {
            Ok(handle) => builtin::thread_join_i64(handle),
            Err(_) => return false,
        };
        let parent_again = builtin::thread_local_with_i64(|| 111i64, |value| *value);
        let input = 26i64;
        let increment = &input;
        let mut parent_ran = false;
        let scoped = builtin::thread_run_scoped_i64(|| *increment + 4i64, || { parent_ran = true; });
        let mut counters = (5i64, 7i64);
        let disjoint = builtin::thread_run_scoped_i64(|| {
            let first = &mut counters.0;
            *first = *first + 7i64;
            *first
        }, || {
            let second = &mut counters.1;
            *second = *second + 16i64;
        });
        match (parent, parent_again, result, scoped, disjoint) {
            (Ok(41), Ok(41), Ok(19), Ok(30), Ok(12)) => parent_ran && counters == (12i64, 23i64),
            _ => false,
        }
    }"""
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "threads", [
        {"op": "pin_dependency", "name": "builtin", "version": primitives["version"],
         "expected_version": None},
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "run", "signature": "() -> Bool",
         "canonical_body": source, "provided_contract": plain},
        {"op": "put_interface", "id": "run_api", "name": "run", "public_contract": plain},
        {"op": "bind", "interface": local("run_api"), "implementation": local("run"),
         "expected_implementation": None},
    ]))
    for label, body, expected in (
        ("entry", "{ let result = builtin::thread_spawn_i64(|| 2i64); true }",
         "thread spawn requires a zero-argument move closure"),
        ("callback", "{ let result = builtin::thread_local_with_i64(|| 2i64, || 3i64); true }",
         "thread-local access requires an initializer and a one-argument scoped callback"),
        ("scoped", "{ builtin::thread_run_scoped_i64(|value| value, || {}); true }",
         "scoped thread requires zero-argument entry and parent closures"),
        ("raw", "{ builtin__thread_spawn_i64(move || 2i64); true }",
         "may only be used in package builtin"),
    ):
        error = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], edited["revision"], label, [
                {"op": "put_function", "id": "invalid", "signature": "() -> Bool",
                 "canonical_body": body, "provided_contract": edited["identities"]["plain"]},
            ]), succeeds=False)
        assert expected in error["message"], error
    async_join = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "async-blocking", [
            {"op": "put_function", "id": "invalid", "signature": "async (worker: Thread<I64>) -> Bool",
             "canonical_body": "{ builtin::thread_join_i64(worker); true }",
             "provided_contract": edited["identities"]["plain"]},
        ]), succeeds=False)
    assert "can block the OS thread and requires a synchronous body" in async_join["message"], async_join
    evidence = client.call("verify_workspace", scope(edited))["report"]["report"]
    assumptions = [row for row in evidence["primitive_boundaries"] if row["primitive"].startswith("builtin__thread_")]
    assert {row["primitive"] for row in assumptions} == {
        "builtin__thread_spawn_i64", "builtin__thread_join_i64", "builtin__thread_local_with_i64",
        "builtin__thread_run_scoped_i64",
    }, assumptions
    assert all(row["status"] == "ASSUMED" and row["primitive_contract_hash"] for row in assumptions)
    builtin_workspace = client.call("open_workspace", {"snapshot_id": primitives["snapshot_id"]})
    spawn = next(row for row in assumptions if row["primitive"] == "builtin__thread_spawn_i64")
    forged = client.call("apply_change_set", apply_request(
        builtin_workspace["workspace_id"], builtin_workspace["revision"], "thread-wrapper-modified", [
            {"op": "put_function", "id": "forged",
             "signature": "(entry: ThreadEntryI64) -> Result<Thread<I64>,ThreadSpawnError>",
             "canonical_body": "{ (builtin__thread_spawn_i64(entry)) }",
             "provided_contract": spawn["contract_hash"], "arch": "x86_64", "os": "linux"},
        ]), succeeds=False)
    assert "requires its exact registered Linux x86-64 declaration" in forged["message"], forged
    committed = client.call("commit_workspace", scope(edited))
    compiler = os.environ.get("LLMLANG_REAL_RUSTC", "rustc")
    # The import blocks share the suite state directory; importing the
    # just-committed snapshots again is idempotent there.
    with server(executable, directory / "state") as fresh:
        for snapshot in (primitives, committed):
            loaded = fresh.call("import_package", {"path": snapshot["package_path"]})
            assert loaded["snapshot_id"] == snapshot["snapshot_id"]
        for optimized in (False, True):
            level = 3 if optimized else 0
            output = fresh.call("build_package", {
                "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": optimized,
            })
            run = output["exports"]["thread_check.run"]
            source = directory / "thread-driver.rs"
            source.write_text(f"""fn main() {{
    let expect_success = std::env::args_os().nth(1).is_none();
    assert_eq!(llmlang_native::{run}(), expect_success);
}}
""")
            binary = directory / "thread-driver"
            with run_timing.step("compiler", f"compile hosted thread driver for O{level}"):
                subprocess.run([compiler, "--edition=2021", "--extern", f"llmlang_native={output['artifact']}",
                                source, "-o", binary], check=True, timeout=30)
            with run_timing.step("process", f"run hosted thread driver for O{level}"):
                subprocess.run([binary], check=True, timeout=10)
        fault_library = build_start_fault(directory)
        subprocess.run([binary, "expect-failure"], check=True, timeout=10,
                       env={**os.environ, "LD_PRELOAD": str(fault_library)})
        check_runtime_lifecycle(compiler, directory, fault_library)
        check_borrow_rejections(fresh, primitives["version"])
    check_atomic_publication(client, directory, executable, primitives, compiler, fault_library)


PUBLICATION_NAME = "0011-atomic-publication"
PUBLICATION_PACKAGE = Path(__file__).resolve().parents[3] / "examples" / PUBLICATION_NAME
PUBLICATION_PREDICATE = "result == -1 or (result >= 0 and result != 2)"
PUBLICATION_BODY = """{
        let payload = builtin::atomic_new_i64(0i64);
        let flag = builtin::atomic_new_i64(0i64);
        match builtin::thread_run_scoped_i64(|| {
            let ready = builtin::atomic_load_i64(&flag, Acquire);
            let data = builtin::atomic_load_i64(&payload, Relaxed);
            2i64 * ready + data
        }, || {
            builtin::atomic_store_i64(&payload, 1i64, Relaxed);
            builtin::atomic_store_i64(&flag, 1i64, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""


def author_atomic_probe(client, primitives, label, body, predicate=PUBLICATION_PREDICATE, *, succeeds=True):
    workspace = client.call("create_package", {"name": label, "language_version": EDITION})
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, label, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": primitives["version"], "expected_version": None},
        {"op": "put_contract", "id": "guarantee", "rules": [{"kind": "ensures", "predicate": predicate}]},
        {"op": "put_function", "id": "probe", "signature": "() -> I64",
         "canonical_body": body, "provided_contract": local("guarantee")},
        {"op": "put_interface", "id": "probe_api", "name": "probe", "public_contract": local("guarantee")},
        {"op": "bind", "interface": local("probe_api"), "implementation": local("probe"),
         "expected_implementation": None},
    ]), succeeds=succeeds)


def publication_files(directory):
    return {path.name: path.read_bytes() for path in directory.iterdir()
            if path.suffix in {".dump", ".json"}}


def check_publication_roundtrip(committed):
    checked_in = publication_files(PUBLICATION_PACKAGE)
    regenerated = publication_files(Path(committed["package_path"]))
    assert checked_in.keys() == regenerated.keys(), (
        checked_in.keys() - regenerated.keys(), regenerated.keys() - checked_in.keys())
    # A fresh verification has its own evidence context and check time.
    # The authored tables and structural call obligations must still match.
    for name in sorted(checked_in.keys() - {"package.json"}):
        if name.startswith(("verification_runs.", "verification_obligations.")):
            continue
        assert checked_in[name] == regenerated[name], name
    calls = [
        [row for row in json.loads(files["verification_obligations.json"])
         if row["kind"] == "call_compatibility"]
        for files in (checked_in, regenerated)
    ]
    assert calls[0] and calls[0] == calls[1], calls
    metadata = json.loads(checked_in["package.json"])
    regenerated_metadata = json.loads(regenerated["package.json"])
    assert regenerated_metadata.pop("snapshot_id") == committed["snapshot_id"], regenerated_metadata
    assert regenerated_metadata == {key: value for key, value in metadata.items() if key != "snapshot_id"}, metadata
    return {"snapshot_id": metadata["snapshot_id"], "package_path": str(PUBLICATION_PACKAGE)}, checked_in


def check_atomic_publication(client, directory, executable, primitives, compiler, fault_library):
    source = PUBLICATION_BODY

    def author(label, body, predicate=PUBLICATION_PREDICATE, *, succeeds=True):
        return author_atomic_probe(client, primitives, label, body, predicate, succeeds=succeeds)

    positive = author(PUBLICATION_NAME, source)
    verified = client.call("verify_workspace", scope(positive))["report"]
    assert verified["ok"], verified
    checks = verified["report"]["concurrency_checks"]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    for row in checks:
        assert row["status"] == "VERIFIED" and row["possible_results"] == [-1, 0, 1, 3], row
        assert row["model"] == "llmlang.adr-052.bounded.v1", row
        assert row["target"] == {"arch": "x86_64", "os": "linux"}, row
        assert len(row["primitive_assumptions"]) == 4, row
        assert all(item["contract_hash"] and item["runtime_digest"] for item in row["primitive_assumptions"]), row
    repeated = client.call("verify_workspace", scope(positive))["report"]["report"]
    assert repeated["reused_concurrency_checks"] == len(checks), repeated
    assert repeated["concurrency_checks"] == checks, repeated
    committed = client.call("commit_workspace", scope(positive))
    published, published_files = check_publication_roundtrip(committed)
    for path in (Path(committed["package_path"]), PUBLICATION_PACKAGE):
        proof = [(run, obligation) for run, obligation in published_verification_runs(path)
                 if obligation["callerImplHash"] == positive["identities"]["probe"]
                 and obligation["kind"] in {"body_conformance", "public_refinement"}]
        assert {obligation["kind"] for _, obligation in proof} == {
            "body_conformance", "public_refinement"}, proof
        assert all(run["status"] == "PROVED_UNDER_ASSUMPTION" for run, _ in proof), proof

    relaxed = author("concurrent_relaxed", source.replace("Acquire", "Relaxed").replace("Release", "Relaxed"))
    rejected = client.call("commit_workspace", scope(relaxed), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = rejected["verification"]["failures"]
    assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), failures
    counterexample = failures[0]["evidence"]
    assert counterexample["result"] == 2 and counterexample["possible_results"] == [-1, 0, 1, 2, 3], counterexample
    assert dict(counterexample["witness"]["observations"]) == {"worker:ready": 1, "worker:data": 0}, counterexample
    assert dict(counterexample["witness"]["rf"]) == {"worker:ready": "parent:1", "worker:data": "init:payload"}, counterexample
    repeated = client.call("verify_workspace", scope(relaxed))["report"]
    assert not repeated["ok"] and repeated["report"]["status"] == "REJECTED", repeated
    assert repeated["report"]["reused_concurrency_checks"] == 0, repeated
    failing_start = author("concurrent_start_failure", source, "result >= 0")
    rejected = client.call("commit_workspace", scope(failing_start), succeeds=False)
    assert all(row["evidence"]["witness"] == {"kind": "thread_start_failure"}
               for row in rejected["verification"]["failures"]), rejected
    oversized = author("concurrent_limit", source.replace(
        "builtin::atomic_store_i64(&payload, 1i64, Relaxed);",
        "builtin::atomic_store_i64(&payload, 1i64, Relaxed);\n" * 4,
    ))
    rejected = client.call("commit_workspace", scope(oversized), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    assert {row["kind"] for row in rejected["verification"]["failures"]} == {"unsupported-concurrency-proof"}, rejected
    conditional = author("concurrent_conditional", source.replace(
        "builtin::atomic_store_i64(&payload, 1i64, Relaxed);",
        "if true { builtin::atomic_store_i64(&payload, 1i64, Relaxed); }",
    ))
    unsupported = client.call("verify_workspace", scope(conditional))["report"]
    assert not unsupported["ok"] and unsupported["report"]["unsupported"], unsupported
    assert not unsupported["report"].get("concurrency_checks"), unsupported

    relay_body = source.replace(
        "builtin::atomic_store_i64(&flag, 1i64, Release);",
        """builtin::atomic_store_i64(&flag, 1i64, Release);
            builtin::atomic_fetch_add_i64(&flag, 1i64, Relaxed);""",
    )
    relay_guarantee = "result == -1 or (result >= 0 and result != 2 and result != 4)"
    relay = author("concurrent_relay", relay_body, relay_guarantee)
    relay_report = client.call("verify_workspace", scope(relay))["report"]
    assert relay_report["ok"], relay_report
    relay_checks = relay_report["report"]["concurrency_checks"]
    assert {row["kind"] for row in relay_checks} == {"body_conformance", "public_refinement"}, relay_checks
    for row in relay_checks:
        assert row["status"] == "VERIFIED" and row["possible_results"] == [-1, 0, 1, 3, 5], row
        rmw, = [pin for pin in row["primitive_assumptions"]
                if pin["primitive"] == "builtin__atomic_fetch_add_i64"]
        assert rmw["contract_hash"] and rmw["runtime_digest"], rmw
    repeated = client.call("verify_workspace", scope(relay))["report"]["report"]
    assert repeated["reused_concurrency_checks"] == len(relay_checks), repeated
    assert repeated["concurrency_checks"] == relay_checks, repeated
    relay_committed = client.call("commit_workspace", scope(relay))

    interrupted = author("concurrent_relay_interrupted", relay_body.replace(
        "builtin::atomic_fetch_add_i64(&flag, 1i64, Relaxed);",
        """builtin::atomic_store_i64(&flag, 1i64, Relaxed);
            builtin::atomic_fetch_add_i64(&flag, 1i64, Relaxed);""",
    ), "result != 4")
    rejected = client.call("commit_workspace", scope(interrupted), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = rejected["verification"]["failures"]
    assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), failures
    counterexample = failures[0]["evidence"]
    assert counterexample["result"] == 4, counterexample
    witness = counterexample["witness"]
    assert dict(witness["observations"]) == {"worker:ready": 2, "worker:data": 0, "parent:3": 1}, witness
    assert dict(witness["rf"]) == {
        "parent:3": "parent:2", "worker:ready": "parent:3", "worker:data": "init:payload",
    }, witness
    assert ["parent:1", "worker:ready"] not in witness["sw"], witness

    wrapping_body = """{
        let value = builtin::atomic_new_i64(-9223372036854775808i64);
        match builtin::thread_run_scoped_i64(|| {
            let old = builtin::atomic_fetch_add_i64(&value, 1i64, Relaxed);
            old
        }, || {
            builtin::atomic_fetch_add_i64(&value, -1i64, Relaxed);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    wrapping_guarantee = "result == -1 or result == -9223372036854775808 or result == 9223372036854775807"
    wrapping = author("concurrent_wrapping_rmw", wrapping_body, wrapping_guarantee)
    wrapping_report = client.call("verify_workspace", scope(wrapping))["report"]
    assert wrapping_report["ok"], wrapping_report
    wrapping_checks = wrapping_report["report"]["concurrency_checks"]
    assert wrapping_checks and all(row["possible_results"] == [-(1 << 63), -1, (1 << 63) - 1]
                                   for row in wrapping_checks), wrapping_report
    wrapping_committed = client.call("commit_workspace", scope(wrapping))

    ordered_fetch_add_snapshots = check_ordered_fetch_add(client, author, source)
    sc_fetch_add_snapshots = check_seq_cst_fetch_add(client, author)
    fence_snapshots = check_atomic_fences(client, author, source)
    sc_fence_snapshots = check_sc_fence_correspondence(client, author)
    comparison_snapshots = [
        snapshot for lane in ("i64", "i32", "u32")
        for snapshot in check_atomic_comparisons(client, author, lane=lane)
    ]
    sc_comparison_snapshots = check_seq_cst_comparison_failures(client, author)
    projection_snapshots = check_atomic_compare_projections(client, author)
    narrow_projection_snapshots = check_narrow_compare_projections(client, author)
    pthread_claim_snapshots = check_pthread_claim_model(client, author)
    dependency_snapshots = check_atomic_compare_dependencies(client, author)
    copy_snapshots = check_atomic_copies(client, author)
    i32_snapshots = check_i32_load_store(client, author)
    i32_fetch_add_snapshots = check_i32_relaxed_fetch_add(client, author)
    i32_sum_snapshots = check_i32_widened_read_sum(client, author)
    i32_seq_cst_snapshots = check_i32_seq_cst_fetch_add(client, author)
    u32_snapshots = check_u32_load_store(client, author)
    u32_fetch_add_snapshots = check_u32_relaxed_fetch_add(client, author)
    u32_sum_snapshots = check_u32_widened_read_sum(client, author)
    u32_acquire_snapshots = check_u32_acquire_fetch_add(client, author)
    u32_release_snapshots = check_u32_release_fetch_add(client, author)
    u32_acqrel_snapshots = check_u32_acqrel_fetch_add(client, author)
    u32_seq_cst_snapshots = check_u32_seq_cst_fetch_add(client, author)
    narrow_fence_snapshots = [
        *check_narrow_fence_publication(client, author, unsigned=False),
        *check_narrow_fence_publication(client, author, unsigned=True),
    ]
    with server(executable, directory / "atomic-publication-import") as fresh:
        loaded = fresh.call("import_package", {"path": primitives["package_path"]})
        assert loaded["snapshot_id"] == primitives["snapshot_id"], loaded
        loaded = fresh.call("import_package", {"path": published["package_path"]})
        assert loaded["snapshot_id"] == published["snapshot_id"], loaded
        assert loaded["verification_status"] == "unchecked", loaded
        workspace = fresh.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
        rechecked = fresh.call("verify_workspace", scope(workspace))["report"]
        assert rechecked["ok"], rechecked
        fresh_checks = rechecked["report"]["concurrency_checks"]
        assert {row["kind"] for row in fresh_checks} == {"body_conformance", "public_refinement"}, fresh_checks
        assert all(row["status"] == "VERIFIED" and row["possible_results"] == [-1, 0, 1, 3]
                   for row in fresh_checks), fresh_checks
        check_native_atomic_outcomes(fresh, directory, compiler, fault_library, published,
                                     f"{PUBLICATION_NAME}.probe", [0, 1, 3])
        for snapshot, export, outcomes in (
            (relay_committed, "concurrent_relay.probe", [-1, 0, 1, 3, 5]),
            (wrapping_committed, "concurrent_wrapping_rmw.probe", [-(1 << 63), -1, (1 << 63) - 1]),
            *ordered_fetch_add_snapshots,
            *sc_fetch_add_snapshots,
            *fence_snapshots,
            *sc_fence_snapshots,
            *comparison_snapshots,
            *sc_comparison_snapshots,
            *projection_snapshots,
            *narrow_projection_snapshots,
            *pthread_claim_snapshots,
            *dependency_snapshots,
            *copy_snapshots,
            *i32_snapshots,
            *i32_fetch_add_snapshots,
            *i32_sum_snapshots,
            *i32_seq_cst_snapshots,
            *u32_snapshots,
            *u32_fetch_add_snapshots,
            *u32_sum_snapshots,
            *u32_acquire_snapshots,
            *u32_release_snapshots,
            *u32_acqrel_snapshots,
            *u32_seq_cst_snapshots,
            *narrow_fence_snapshots,
        ):
            loaded = fresh.call("import_package", {"path": snapshot["package_path"]})
            assert loaded["snapshot_id"] == snapshot["snapshot_id"], loaded
            check_native_atomic_outcomes(fresh, directory, compiler, fault_library, snapshot, export, outcomes)
    assert publication_files(PUBLICATION_PACKAGE) == published_files


def check_ordered_fetch_add(client, author, source):
    load_flag = "let ready = builtin::atomic_load_i64(&flag, Acquire);"
    store_flag = "builtin::atomic_store_i64(&flag, 1i64, Release);"
    reads_publication = source.replace(
        load_flag, "let ready = builtin::atomic_fetch_add_i64(&flag, 1i64, RMW_ORDER);")
    writes_publication = source.replace(
        store_flag, "builtin::atomic_fetch_add_i64(&flag, 1i64, RMW_ORDER);")
    snapshots = []
    for label, body, order, stale in (
        ("concurrent_fetch_add_acquires", reads_publication, "AcqRel", False),
        ("concurrent_fetch_add_release_only", reads_publication, "Release", True),
        ("concurrent_fetch_add_releases", writes_publication, "AcqRel", False),
        ("concurrent_fetch_add_acquire_only", writes_publication, "Acquire", True),
    ):
        body = body.replace("RMW_ORDER", order)
        results = [-1, 0, 1, 2, 3] if stale else [-1, 0, 1, 3]
        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["possible_results"] == results, row
            fetch, = [event for thread in row["execution"]["threads"] for event in thread
                      if event["kind"] == "fetch_add"]
            assert fetch["order"] == {"AcqRel": "acq_rel", "Acquire": "acquire", "Release": "release"}[order], fetch
        repeated = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeated["reused_concurrency_checks"] == len(checks), repeated
        assert repeated["concurrency_checks"] == checks, repeated
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
        if stale:
            rejected = client.call("commit_workspace", scope(author(f"{label}_witness", body, "result != 2")),
                                   succeeds=False)
            failures = rejected["verification"]["failures"]
            assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
            witness = failures[0]["evidence"]["witness"]
            assert dict(witness["rf"])["worker:ready"] == "parent:1", witness
            assert dict(witness["rf"])["worker:data"] == "init:payload" and not witness["sw"], witness

    nonliteral = source.replace(
        load_flag, load_flag + "\n            builtin::atomic_fetch_add_i64(&flag, ready, AcqRel);")
    refused = client.call("commit_workspace", scope(author("concurrent_ordered_fetch_add_nonliteral",
                                                          nonliteral, "result >= -1")), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    report = refused["verification"]["report"]["report"]
    assert report["unsupported"] and not report.get("concurrency_checks"), report
    return snapshots


def check_seq_cst_fetch_add(client, author):
    source = """{
        let x = builtin::atomic_new_i64(0i64);
        let y = builtin::atomic_new_i64(0i64);
        let z = builtin::atomic_new_i64(2i64);
        match builtin::thread_run_scoped_i64(|| {
            builtin::atomic_store_i64(&x, 1i64, SeqCst);
            let old = builtin::atomic_fetch_add_i64(&y, 1i64, RMW_ORDER);
            let echo = builtin::atomic_load_i64(&z, Acquire);
            3i64 * old + echo
        }, || {
            builtin::atomic_store_i64(&y, 1i64, SeqCst);
            let peer = builtin::atomic_load_i64(&x, SeqCst);
            builtin::atomic_store_i64(&z, peer, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    snapshots = []
    for order, label, results, excluded, peer_source, total_order in (
        ("SeqCst", "concurrent_seq_cst_fetch_add", [-1, 1, 2, 3, 4, 5], 1, "worker:0",
         ["worker:0", "worker:old", "parent:0", "parent:peer"]),
        ("AcqRel", "concurrent_acq_rel_fetch_add_control", [-1, 0, 1, 2, 3, 4, 5], 0, "init:x",
         ["parent:0", "parent:peer", "worker:0"]),
    ):
        body = source.replace("RMW_ORDER", order)
        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        assert all(row["possible_results"] == results for row in checks), checks
        for row in checks:
            fetch = row["execution"]["threads"][0][1]
            assert fetch == {"kind": "fetch_add", "name": "worker:old", "location": "y", "value": 1,
                             "order": "seq_cst" if order == "SeqCst" else "acq_rel"}, fetch
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
        rejected = client.call("commit_workspace", scope(author(f"{label}_witness", body, f"result != {excluded}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        assert dict(witness["rf"]) == {
            "worker:old": "init:y", "worker:echo": "parent:2", "parent:peer": peer_source,
        }, witness
        assert dict(witness["mo"])["y"] == ["init:y", "worker:old", "parent:0"], witness
        assert witness["sc"] == total_order, witness
        assert ["parent:2", "worker:echo"] in witness["sw"], witness

    nonliteral = source.replace("1i64, RMW_ORDER", "1i64 + 0i64, SeqCst")
    refused = client.call("commit_workspace", scope(author("concurrent_seq_cst_fetch_add_nonliteral",
                                                          nonliteral, "result >= -1")), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    report = refused["verification"]["report"]["report"]
    assert report["unsupported"] and not report.get("concurrency_checks"), report
    return snapshots


def check_atomic_fences(client, author, source):
    release_store = "builtin::atomic_store_i64(&flag, 1i64, Release);"
    relaxed_store = release_store.replace("Release", "Relaxed")
    acquire_load = "let ready = builtin::atomic_load_i64(&flag, Acquire);"
    relaxed_load = acquire_load.replace("Acquire", "Relaxed")
    release_fence = "builtin::atomic_fence(Release);"
    acquire_fence = "builtin::atomic_fence(Acquire);"
    outcomes = [-1, 0, 1, 3]
    snapshots = []
    for label, body, fence in (
        ("concurrent_release_fence", source.replace(
            release_store, f"{release_fence}\n{relaxed_store}", 1,
        ), {"kind": "fence", "name": "parent:1", "order": "release"}),
        ("concurrent_acquire_fence", source.replace(
            acquire_load, f"{relaxed_load}\n{acquire_fence}", 1,
        ), {"kind": "fence", "name": "worker:1", "order": "acquire"}),
    ):
        workspace = author(label, body)
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["status"] == "VERIFIED" and row["possible_results"] == outcomes, row
            actual, = [event for thread in row["execution"]["threads"]
                       for event in thread if event["kind"] == "fence"]
            assert actual == fence, row
            pin, = [item for item in row["primitive_assumptions"]
                    if item["primitive"] == "builtin__atomic_fence"]
            assert pin["implementation_hash"] and pin["contract_hash"] and pin["runtime_digest"], pin
        repeated = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeated["reused_concurrency_checks"] == len(checks), repeated
        assert repeated["concurrency_checks"] == checks, repeated
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", outcomes))

    for label, body, absent_edge in (
        ("concurrent_release_fence_late", source.replace(
            release_store, f"{relaxed_store}\n{release_fence}", 1,
        ), ["parent:2", "worker:ready"]),
        ("concurrent_acquire_fence_early", source.replace(
            acquire_load, f"{acquire_fence}\n{relaxed_load}", 1,
        ), ["parent:1", "worker:0"]),
    ):
        workspace = author(label, body)
        refused = client.call("commit_workspace", scope(workspace), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        failures = refused["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), failures
        counterexample = failures[0]["evidence"]
        assert counterexample["result"] == 2, counterexample
        witness = counterexample["witness"]
        assert dict(witness["rf"]) == {"worker:ready": "parent:1", "worker:data": "init:payload"}, witness
        assert absent_edge not in witness["sw"], witness

    return snapshots


def check_sc_fence_correspondence(client, author):
    from memory_model import Fence, Fixture, Load, Location, Order, Store, explore

    template = """{
        let x = builtin::atomic_new_i64(0i64);
        let y = builtin::atomic_new_i64(0i64);
        let mut saved = -2i64;
        match builtin::thread_run_scoped_i64(|| {
            builtin::atomic_store_i64(&x, 1i64, WORKER_MEMORY_ORDER);
            builtin::atomic_fence(WORKER_ORDER);
            let seen = builtin::atomic_load_i64(&y, WORKER_MEMORY_ORDER);
            seen
        }, || {
            builtin::atomic_store_i64(&y, 1i64, Relaxed);
            builtin::atomic_fence(PARENT_ORDER);
            let seen = builtin::atomic_load_i64(&x, Relaxed);
            saved = seen;
        }) {
            Ok(worker) => 2i64 * worker + saved,
            Err(_) => -1i64,
        }
    }"""
    snapshots = []
    for label, worker_order, parent_order, worker_memory, excluded in (
        ("both_sc", "SeqCst", "SeqCst", "Relaxed", 1),
        ("one_sc", "SeqCst", "AcqRel", "Relaxed", 0),
        ("mixed_sc", "AcqRel", "SeqCst", "SeqCst", 1),
        ("both_acqrel", "AcqRel", "AcqRel", "Relaxed", 0),
    ):
        name = f"concurrent_fence_correspondence_{label}"
        body = template.replace("WORKER_MEMORY_ORDER", worker_memory).replace("WORKER_ORDER", worker_order)
        body = body.replace("PARENT_ORDER", parent_order)
        orders = {"SeqCst": Order.SEQ_CST, "AcqRel": Order.ACQ_REL, "Relaxed": Order.RELAXED}
        reference = explore(Fixture(
            (Location("x", "x", 0, 8, 0), Location("y", "y", 0, 8, 0)),
            (
                (Store("worker:0", "x", 1, orders[worker_memory]), Fence("worker:1", orders[worker_order]),
                 Load("worker:seen", "y", orders[worker_memory])),
                (Store("parent:0", "y", 1, Order.RELAXED), Fence("parent:1", orders[parent_order]),
                 Load("parent:seen", "x", Order.RELAXED)),
            ),
        ))

        def result(witness):
            observed = dict(witness.observations)
            return 2 * observed["worker:seen"] + observed["parent:seen"]

        outcomes = sorted({-1, *(result(witness) for witness in reference)})
        expected = [-1, 1, 2, 3] if label in ("both_sc", "mixed_sc") else [-1, 0, 1, 2, 3]
        assert outcomes == expected, (label, outcomes)
        guarantee = " or ".join(f"result == {value}" for value in outcomes)
        workspace = author(name, body, guarantee)
        verified = client.call("verify_workspace", scope(workspace))["report"]
        assert verified["ok"], verified
        checks = verified["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        assert all(row["possible_results"] == outcomes for row in checks), checks
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{name}.probe", outcomes))

        mutant = author(f"{name}_reject", body, f"result != {excluded}")
        refused = client.call("commit_workspace", scope(mutant), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        failures = refused["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), failures
        evidence = failures[0]["evidence"]
        assert evidence["result"] == excluded and evidence["possible_results"] == outcomes, evidence
        actual = evidence["witness"]
        assert any(
            result(witness) == excluded
            and dict(witness.rf) == dict(actual["rf"])
            and list(witness.sc) == actual["sc"]
            for witness in reference
        ), actual
        if excluded == 0:
            assert dict(actual["rf"]) == {"worker:seen": "init:y", "parent:seen": "init:x"}, actual

    pair = template.replace("WORKER_MEMORY_ORDER", "Relaxed")
    pair = pair.replace("WORKER_ORDER", "SeqCst").replace("PARENT_ORDER", "SeqCst")
    computed = pair.replace("saved = seen;", "saved = seen + 1i64;")
    workspace = author("concurrent_fence_computed_parent_copy", computed, "result >= -1")
    refused = client.call("commit_workspace", scope(workspace), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    report = refused["verification"]["report"]["report"]
    assert report["unsupported"] and not report.get("concurrency_checks"), report

    overflow = pair.replace("2i64 * worker + saved", "9223372036854775807i64 + saved")
    workspace = author("concurrent_fence_parent_result_overflow", overflow, "result >= -1")
    refused = client.call("commit_workspace", scope(workspace), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    failures = refused["verification"]["failures"]
    assert failures and all(row["kind"] == "unsupported-concurrency-proof" for row in failures), failures
    assert all(row["evidence"]["reason"] == "the result arithmetic can overflow I64" for row in failures), failures
    return snapshots


def check_atomic_comparisons(client, author, *, lane="i64"):
    initial, desired = {
        "i64": (-2, -3), "i32": (-(1 << 31), (1 << 31) - 1), "u32": ((1 << 32) - 1, 0),
    }[lane]
    operation = f"atomic_compare_exchange_{lane}"
    result = "changed" if lane == "i64" else "changed as I64"
    source = f"""{{
        let value = builtin::atomic_new_{lane}({initial}{lane});
        let unrelated = builtin::atomic_new_{lane}(0{lane});
        match builtin::thread_run_scoped_i64(|| {{
            builtin::{operation}(&value, {initial}{lane}, {desired}{lane}, AcqRel, Acquire);
            let changed = builtin::atomic_load_{lane}(&value, Relaxed);
            {result}
        }}, || {{
            builtin::atomic_store_{lane}(&unrelated, 1{lane}, Relaxed);
        }}) {{
            Ok(value) => value,
            Err(_) => -1i64,
        }}
    }}"""
    strong_guarantee = f"result == {desired} or result == -1"
    prefix = "concurrent_compare" if lane == "i64" else f"concurrent_compare_{lane}"
    weak_operation = f"atomic_compare_exchange_weak_{lane}"
    snapshots = []
    for label, body, primitive, expected, results in (
        (f"{prefix}_strong", source, operation, initial, sorted([desired, -1])),
        (f"{prefix}_mismatch", source.replace(f"&value, {initial}{lane}", f"&value, 7{lane}"),
         operation, 7, sorted([initial, -1])),
        (f"{prefix}_weak", source.replace(operation, weak_operation),
         weak_operation, initial, sorted([desired, initial, -1])),
    ):
        if initial in results:
            rejected_case = author(f"{label}_reject", body, strong_guarantee)
            rejected = client.call("commit_workspace", scope(rejected_case), succeeds=False)
            assert rejected["code"] == "VerificationFailed", rejected
            failures = rejected["verification"]["failures"]
            assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), failures
            evidence = failures[0]["evidence"]
            assert evidence["result"] == initial and evidence["possible_results"] == results, evidence
            witness = evidence["witness"]
            assert dict(witness["comparisons"]) == {"worker:0": False}, witness
            assert dict(witness["mo"])["value"] == ["init:value"], witness
            assert dict(witness["rf"]) == {"worker:0": "init:value", "worker:changed": "init:value"}, witness
            bits = initial & ((1 << int(lane[1:])) - 1)
            assert dict(witness["observations"]) == {"worker:0": bits, "worker:changed": bits}, witness
            repeated = client.call("verify_workspace", scope(rejected_case))["report"]
            assert not repeated["ok"] and repeated["report"]["status"] == "REJECTED", repeated
            assert repeated["report"]["reused_concurrency_checks"] == 0, repeated

        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["status"] == "VERIFIED" and row["possible_results"] == results, row
            comparison, = [event for thread in row["execution"]["threads"]
                           for event in thread if event["kind"] == "compare_exchange"]
            assert comparison == {
                "kind": "compare_exchange", "name": "worker:0", "location": "value",
                "expected": expected, "desired": desired, "success": "acq_rel", "failure": "acquire",
                "weak": primitive == weak_operation,
            }, row
            pin, = [item for item in row["primitive_assumptions"] if item["primitive"] == f"builtin__{primitive}"]
            assert pin["implementation_hash"] and pin["contract_hash"] and pin["runtime_digest"], pin
        repeated = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeated["reused_concurrency_checks"] == len(checks), repeated
        assert repeated["concurrency_checks"] == checks, repeated
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
    if lane != "i64":
        call = f"builtin::{operation}(&value, {initial}{lane}"
        dynamic = source.replace(call, (
            f"let expected = builtin::atomic_load_{lane}(&value, Relaxed); "
            f"builtin::{operation}(&value, expected"
        ))
        workspace = author(f"{prefix}_dynamic", dynamic, strong_guarantee)
        refused = client.call("commit_workspace", scope(workspace), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report
    return snapshots


def check_seq_cst_comparison_failures(client, author):
    source = """{
        let x = builtin::atomic_new_i64(0i64);
        let y = builtin::atomic_new_i64(0i64);
        match builtin::thread_run_scoped_i64(|| {
            builtin::atomic_store_i64(&x, 1i64, SeqCst);
            let attempt = builtin::CAS(&y, EXPECTEDi64, 2i64, SUCCESS, FAILURE);
            if attempt.success { 2i64 } else { attempt.observed }
        }, || {
            builtin::atomic_store_i64(&y, 1i64, SeqCst);
            builtin::atomic_compare_exchange_i64(&x, 7i64, 2i64, SeqCst, FAILURE);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""

    def body(weak, expected, failure="SeqCst", success="SeqCst"):
        primitive = "atomic_compare_exchange_weak_i64" if weak else "atomic_compare_exchange_i64"
        return (source.replace("CAS", primitive).replace("EXPECTED", str(expected))
                .replace("SUCCESS", success).replace("FAILURE", failure))

    snapshots = []
    for label, weak, expected, order, results in (
        ("concurrent_seq_cst_cas_mismatch", False, 7, "SeqCst", [-1, 0, 1]),
        ("concurrent_acquire_cas_mismatch", False, 7, "Acquire", [-1, 0, 1]),
        ("concurrent_seq_cst_cas_matching_strong", False, 0, "SeqCst", [-1, 1, 2]),
        ("concurrent_seq_cst_cas_spurious", True, 0, "SeqCst", [-1, 0, 1, 2]),
    ):
        candidate = body(weak, expected, order)
        workspace = author(label, candidate, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["possible_results"] == results, row
            attempts = [thread[1] for thread in row["execution"]["threads"]]
            assert all(event["success"] == "seq_cst" and
                       event["failure"] == ("seq_cst" if order == "SeqCst" else "acquire")
                       for event in attempts), attempts
            assert attempts[0]["weak"] == weak and attempts[0]["expected"] == expected, attempts
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
        if 0 in results:
            rejection = client.call("commit_workspace", scope(author(f"{label}_witness", candidate, "result != 0")),
                                    succeeds=False)
            failures = rejection["verification"]["failures"]
            assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejection
            witness = failures[0]["evidence"]["witness"]
            assert dict(witness["comparisons"]) == {"worker:attempt": False, "parent:1": False}, witness
            assert dict(witness["mo"]) == {"x": ["init:x", "worker:0"], "y": ["init:y", "parent:0"]}, witness
            if order == "SeqCst":
                expected_source = "worker:0"
                expected_sc = ["worker:0", "worker:attempt", "parent:0", "parent:1"]
            else:
                expected_source = "init:x"
                expected_sc = ["parent:0", "worker:0"]
            assert dict(witness["rf"]) == {"worker:attempt": "init:y", "parent:1": expected_source}, witness
            assert witness["sc"] == expected_sc, witness

    for label, primitive, weak in (
        ("concurrent_invalid_strong_cas", "atomic_compare_exchange_i64", False),
        ("concurrent_invalid_weak_cas", "atomic_compare_exchange_weak_i64", True),
    ):
        invalid = body(weak, 7, success="AcqRel")
        rejection = author(label, invalid, "result >= -1", succeeds=False)
        assert rejection["code"] == "ValidationFailed", rejection
        assert rejection["message"] == f"{primitive}: invalid atomic memory order or comparison order pair", rejection
    return snapshots


def check_atomic_compare_dependencies(client, author):
    source = """{{
        let x = builtin::atomic_new_i64({seed}i64);
        let y = builtin::atomic_new_i64(0i64);
        match builtin::thread_run_scoped_i64(|| {{
            let seen = builtin::atomic_load_i64(&y, Relaxed);
            builtin::atomic_store_i64(&x, {operand}, Relaxed);
            seen
        }}, || {{
            builtin::atomic_compare_exchange_i64(&x, {expected}i64, 1i64, Relaxed, Relaxed);
            let changed = builtin::atomic_load_i64(&x, Relaxed);
            builtin::atomic_store_i64(&y, changed, Relaxed);
        }}) {{
            Ok(value) => value,
            Err(_) => -1i64,
        }}
    }}"""
    snapshots = []
    for offset, operand in ((0, "seen"), (1, "seen + 1i64")):
        expected = 1 + offset
        for seed, results in ((0, [-1, 0]), (expected, [-1, 0, 1])):
            body = source.format(seed=seed, operand=operand, expected=expected)
            label = f"concurrent_compare_dependency_{offset}_{seed}"
            predicate = " or ".join(f"result == {value}" for value in results)
            workspace = author(label, body, predicate)
            verification = client.call("verify_workspace", scope(workspace))["report"]
            assert verification["ok"], verification
            checks = verification["report"]["concurrency_checks"]
            assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
            assert all(row["possible_results"] == results for row in checks), checks
            snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
            if seed:
                rejected = client.call("commit_workspace",
                                       scope(author(f"{label}_witness", body, "result != 1")), succeeds=False)
                failures = rejected["verification"]["failures"]
                assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
                witness = failures[0]["evidence"]["witness"]
                assert dict(witness["comparisons"]) == {"parent:0": True}, witness
                assert dict(witness["rf"])["parent:0"] == "init:x", witness
    return snapshots


def check_pthread_claim_model(client, author):
    # Available is 1. The contenders use distinct post-claim markers so the
    # worker can detect a second claim after it has already won.
    exclusive = """{
        let slot = builtin::atomic_new_i64(1i64);
        match builtin::thread_run_scoped_i64(|| {
            let claim = builtin::atomic_compare_exchange_i64(&slot, 1i64, 2i64, AcqRel, Acquire);
            let owner = builtin::atomic_load_i64(&slot, Relaxed);
            if claim.success { owner } else { 0i64 }
        }, || {
            builtin::atomic_compare_exchange_i64(&slot, 1i64, 3i64, AcqRel, Acquire);
        }) {
            Ok(owner) => owner,
            Err(_) => -1i64,
        }
    }"""
    # The publisher represents completion after native cleanup. The probe
    # checks visibility of its result when a claimant observes that phase.
    publication = """{
        let slot = builtin::atomic_new_i64(0i64);
        let result = builtin::atomic_new_i64(0i64);
        match builtin::thread_run_scoped_i64(|| {
            let claim = builtin::atomic_compare_exchange_i64(&slot, 1i64, 2i64, Acquire, Relaxed);
            let published = builtin::atomic_load_i64(&result, Relaxed);
            if claim.success { published } else { -2i64 }
        }, || {
            builtin::atomic_store_i64(&result, 42i64, Relaxed);
            builtin::atomic_store_i64(&slot, 1i64, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    cases = (
        ("pthread_claim_exclusive", exclusive, [-1, 0, 2],
         exclusive.replace("&slot, 1i64, 3i64", "&slot, 2i64, 3i64"), 3),
        ("pthread_claim_publication", publication, [-2, -1, 42],
         publication.replace("2i64, Acquire, Relaxed", "2i64, Relaxed, Relaxed"), 0),
    )
    snapshots = []
    for name, body, outcomes, mutation, rejected_result in cases:
        guarantee = " or ".join(f"result == {value}" for value in outcomes)
        checked = author(name, body, guarantee)
        verification = client.call("verify_workspace", scope(checked))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert checks and all(row["status"] == "VERIFIED" and row["possible_results"] == outcomes
                              for row in checks), checks
        bad = author(f"{name}_fault", mutation, guarantee)
        failure = client.call("commit_workspace", scope(bad), succeeds=False)
        evidence = failure["verification"]["failures"][0]["evidence"]
        assert evidence["result"] == rejected_result, evidence
        witness = evidence["witness"]
        if name == "pthread_claim_exclusive":
            assert dict(witness["comparisons"]) == {"parent:0": True, "worker:claim": True}, witness
        else:
            assert dict(witness["comparisons"]) == {"worker:claim": True}, witness
            assert dict(witness["rf"])["worker:published"] == "init:result", witness
        snapshots.append((client.call("commit_workspace", scope(checked)), f"{name}.probe", outcomes))
    return snapshots


def check_atomic_compare_projections(client, author):
    source = """{
        let value = builtin::atomic_new_i64(-7i64);
        match builtin::thread_run_scoped_i64(|| {
            let attempt = builtin::atomic_compare_exchange_i64(&value, -7i64, 11i64, AcqRel, Acquire);
            let old = attempt.observed;
            let changed = attempt.success;
            if !changed { 100i64 + old } else { attempt.observed }
        }, || {
            builtin::atomic_store_i64(&value, -2i64, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    weak = source.replace("atomic_compare_exchange_i64", "atomic_compare_exchange_weak_i64").replace(
        "let changed = attempt.success;\n            if !changed", "if !attempt.success",
    )
    snapshots = []
    for label, body, results, excluded, source_write, observed in (
        ("concurrent_compare_projection", source, [-7, -1, 98], 98, "parent:0", -2),
        ("concurrent_weak_projection", weak, [-7, -1, 93, 98], 93, "init:value", -7),
    ):
        excludes = " or ".join(f"result == {value}" for value in results if value != excluded)
        rejected_case = author(f"{label}_reject", body, excludes)
        refused = client.call(
            "commit_workspace", scope(rejected_case), succeeds=False,
        )
        assert refused["code"] == "VerificationFailed", refused
        failures = refused["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), failures
        evidence = failures[0]["evidence"]
        assert evidence["possible_results"] == results and evidence["result"] == excluded, evidence
        witness = evidence["witness"]
        assert dict(witness["comparisons"]) == {"worker:attempt": False}, witness
        assert dict(witness["rf"]) == {"worker:attempt": source_write}, witness
        assert dict(witness["observations"]) == {"worker:attempt": (1 << 64) + observed}, witness
        assert dict(witness["mo"])["value"] == ["init:value", "parent:0"], witness
        repeated = client.call("verify_workspace", scope(rejected_case))["report"]
        assert not repeated["ok"] and repeated["report"]["status"] == "REJECTED", repeated
        assert repeated["report"]["reused_concurrency_checks"] == 0, repeated

        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["status"] == "VERIFIED" and row["possible_results"] == results, row
            comparison, = row["execution"]["threads"][0]
            assert comparison["name"] == "worker:attempt" and comparison["kind"] == "compare_exchange", row
            result = row["execution"]["result"]
            assert result["condition"] == {"not": {"comparison": "worker:attempt"}}, row
            assert result["then"]["right"] == result["else"] == {"read": "worker:attempt"}, row
        repeated = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeated["reused_concurrency_checks"] == len(checks), repeated
        assert repeated["concurrency_checks"] == checks, repeated
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))

    effectful = source.replace("else { attempt.observed }", "else { builtin::atomic_load_i64(&value, Relaxed) }")
    workspace = author("concurrent_compare_effectful_result", effectful, "result >= -7")
    refused = client.call("commit_workspace", scope(workspace), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    report = refused["verification"]["report"]["report"]
    assert report["unsupported"] and not report.get("concurrency_checks"), report
    return snapshots


def check_narrow_compare_projections(client, author):
    snapshots = []
    for lane, initial, competing in (
        ("i32", -(1 << 31), -2),
        ("u32", (1 << 32) - 1, (1 << 32) - 202),
    ):
        store = f"builtin::atomic_store_{lane}(&value, {competing}{lane}, Release);"
        operation = f"atomic_compare_exchange_{lane}"
        source = f"""{{
            let value = builtin::atomic_new_{lane}({initial}{lane});
            let bias = builtin::atomic_new_{lane}(100{lane});
            match builtin::thread_run_scoped_i64(|| {{
                let attempt = builtin::{operation}(&value, {initial}{lane}, 11{lane}, AcqRel, Acquire);
                let old = attempt.observed;
                let changed = attempt.success;
                let extra = builtin::atomic_load_{lane}(&bias, Relaxed);
                if !changed {{ (old as I64) + (extra as I64) }} else {{ attempt.observed as I64 }}
            }}, || {{
                {store}
            }}) {{
                Ok(value) => value,
                Err(_) => -1i64,
            }}
        }}"""
        weak = source.replace(operation, f"atomic_compare_exchange_weak_{lane}")
        weak = weak.replace("let changed = attempt.success;", "").replace("if !changed", "if !attempt.success")
        for strength, body, observed, source_write in (
            ("strong", source, competing, "parent:0"),
            ("weak", weak, initial, "init:value"),
        ):
            label = f"concurrent_compare_projection_{lane}_{strength}"
            outcomes = [-1, initial, competing + 100]
            if strength == "weak":
                outcomes.append(initial + 100)
            outcomes.sort()
            guarantee = " or ".join(f"result == {value}" for value in outcomes)
            workspace = author(label, body, guarantee)
            verification = client.call("verify_workspace", scope(workspace))["report"]
            assert verification["ok"], verification
            checks = verification["report"]["concurrency_checks"]
            assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
            for row in checks:
                execution = row["execution"]
                assert row["status"] == "VERIFIED" and row["possible_results"] == outcomes, row
                assert execution["cell_bits"] == 32, row
                assert execution.get("cell_unsigned", False) == (lane == "u32"), row
                assert execution["result"] == {
                    "condition": {"not": {"comparison": "worker:attempt"}},
                    "then": {"op": "add", "left": {"read": "worker:attempt"}, "right": {"read": "worker:extra"}},
                    "else": {"read": "worker:attempt"},
                }, row
            repeated = client.call("verify_workspace", scope(workspace))["report"]["report"]
            assert repeated["reused_concurrency_checks"] == len(checks), repeated
            assert repeated["concurrency_checks"] == checks, repeated
            snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", outcomes))

            rejected_case = author(f"{label}_reject", body, f"result != {observed + 100}")
            rejected = client.call("commit_workspace", scope(rejected_case), succeeds=False)
            assert rejected["code"] == "VerificationFailed", rejected
            failures = rejected["verification"]["failures"]
            assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), failures
            evidence = failures[0]["evidence"]
            assert evidence["result"] == observed + 100 and evidence["possible_results"] == outcomes, evidence
            witness = evidence["witness"]
            assert dict(witness["comparisons"]) == {"worker:attempt": False}, witness
            assert dict(witness["mo"])["value"] == ["init:value", "parent:0"], witness
            assert dict(witness["rf"]) == {"worker:attempt": source_write, "worker:extra": "init:bias"}, witness
            assert dict(witness["observations"]) == {
                "worker:attempt": observed & 0xFFFF_FFFF, "worker:extra": 100,
            }, witness
            assert witness["sw"] == ([["parent:0", "worker:attempt"]] if strength == "strong" else []), witness

        late_cast = source.replace("(old as I64) + (extra as I64)", "(old + extra) as I64")
        workspace = author(f"concurrent_compare_projection_{lane}_late_cast", late_cast, "result >= -2147483648")
        refused = client.call("commit_workspace", scope(workspace), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report

        if lane == "i32":
            oversized = source.replace(store, store * 5)
            workspace = author("concurrent_compare_projection_event_bound", oversized, "result >= -2147483648")
            refused = client.call("commit_workspace", scope(workspace), succeeds=False)
            assert refused["code"] == "VerificationFailed", refused
            failures = refused["verification"]["failures"]
            assert failures and all(row["kind"] == "unsupported-concurrency-proof" for row in failures), failures
            assert all("at most six atomic events" in row["evidence"]["reason"] for row in failures), failures
    return snapshots


def check_atomic_copies(client, author):
    source = """{
        let x = builtin::atomic_new_i64(7i64);
        let y = builtin::atomic_new_i64(4i64);
        match builtin::thread_run_scoped_i64(|| {
            let old = builtin::atomic_load_i64(&x, Relaxed);
            builtin::atomic_store_i64(&y, old, Relaxed);
            let copied = builtin::atomic_load_i64(&y, Relaxed);
            copied
        }, || {
            let seen = builtin::atomic_load_i64(&y, Relaxed);
            builtin::atomic_store_i64(&x, 9i64, Relaxed);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    cycle = source.replace("atomic_store_i64(&x, 9i64", "atomic_store_i64(&x, seen")
    with_offset = source.replace("atomic_store_i64(&y, old, ", "atomic_store_i64(&y, old + 1i64, ")
    commuted_offset = with_offset.replace("old + 1i64", "1i64 + old")
    with_subtract = source.replace("atomic_store_i64(&y, old, ", "atomic_store_i64(&y, old - 1i64, ")
    minimum = (
        with_subtract.replace("old - 1i64", "old - (-9223372036854775808i64)")
        .replace("atomic_new_i64(7i64)", "atomic_new_i64(-9223372036854775808i64)")
        .replace("atomic_store_i64(&x, 9i64", "atomic_store_i64(&x, -9223372036854775807i64")
    )
    snapshots = []
    executions = {}
    for label, body, results, operation in (
        ("concurrent_copy_store", source, [-1, 7, 9], {"add": 0}),
        ("concurrent_copy_cycle", cycle, [-1, 4, 7], {"add": 0}),
        ("concurrent_copy_offset", with_offset, [-1, 8, 10], {"add": 1}),
        ("concurrent_copy_commuted_offset", commuted_offset, [-1, 8, 10], {"add": 1}),
        ("concurrent_copy_subtract", with_subtract, [-1, 6, 8], {"subtract": 1}),
        ("concurrent_copy_subtract_min", minimum, [-1, 0, 1], {"subtract": -(1 << 63)}),
    ):
        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["possible_results"] == results, row
            assert row["execution"]["threads"][0][1]["value"] == {"read": "worker:old", **operation}, row
        executions[label] = [row["execution"] for row in checks]
        repeated = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeated["reused_concurrency_checks"] == len(checks), repeated
        assert repeated["concurrency_checks"] == checks, repeated
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))

    assert executions["concurrent_copy_offset"] == executions["concurrent_copy_commuted_offset"], executions

    witnesses = {}
    for label, body, excluded in (
        ("concurrent_copy_witness", with_offset, 10),
        ("concurrent_copy_commuted_witness", commuted_offset, 10),
        ("concurrent_copy_subtract_witness", minimum, 1),
    ):
        rejected = client.call("commit_workspace", scope(author(label, body, f"result != {excluded}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), failures
        witness = failures[0]["evidence"]["witness"]
        witnesses[label] = witness
        sources = dict(witness["rf"])
        assert sources["worker:old"] == "parent:1" and sources["worker:copied"] == "worker:1", witness

    assert witnesses["concurrent_copy_witness"] == witnesses["concurrent_copy_commuted_witness"], witnesses

    for label, body in (
        ("concurrent_copy_overflow", with_offset.replace("9i64", "9223372036854775807i64")),
        ("concurrent_copy_commuted_overflow", commuted_offset.replace("9i64", "9223372036854775807i64")),
        ("concurrent_copy_subtract_overflow", minimum.replace("-9223372036854775807i64", "0i64")),
    ):
        rejected = client.call("commit_workspace", scope(author(label, body, "result >= -1")), succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "unsupported-concurrency-proof" for row in failures), rejected
        assert all(row["evidence"]["reason"] == "the computed store operand can overflow I64"
                   for row in failures), rejected

    for label, body in (
        ("concurrent_copy_multiply", with_offset.replace("old + 1i64", "old * 1i64")),
        ("concurrent_copy_subtract_read", with_subtract.replace("old - 1i64", "old - old")),
        ("concurrent_copy_reverse_subtract", with_subtract.replace("old - 1i64", "1i64 - old")),
    ):
        rejected = client.call("commit_workspace", scope(author(label, body, "result >= -1")), succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        report = rejected["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report
    return snapshots


def check_i32_load_store(client, author):
    source = """{
        let value = builtin::atomic_new_i32(-2147483648i32);
        match builtin::thread_run_scoped_i64(|| {
            let old = builtin::atomic_load_i32(&value, Acquire);
            old as I64
        }, || {
            builtin::atomic_store_i32(&value, 2147483647i32, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    minimum, maximum = -(1 << 31), (1 << 31) - 1
    results = [minimum, -1, maximum]
    label = "concurrent_i32_signed_bounds"
    workspace = author(label, source, " or ".join(f"result == {value}" for value in results))
    verification = client.call("verify_workspace", scope(workspace))["report"]
    assert verification["ok"], verification
    checks = verification["report"]["concurrency_checks"]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    for row in checks:
        assert row["possible_results"] == results, row
        assert row["execution"]["cell_bits"] == 32, row
        assert row["execution"]["locations"] == {"value": minimum}, row
    repeat = client.call("verify_workspace", scope(workspace))["report"]["report"]
    assert repeat["reused_concurrency_checks"] == len(checks) and repeat["concurrency_checks"] == checks, repeat
    snapshot = client.call("commit_workspace", scope(workspace))

    rejected = client.call("commit_workspace",
                           scope(author("concurrent_i32_sign_witness", source, f"result != {minimum}")),
                           succeeds=False)
    failures = rejected["verification"]["failures"]
    assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
    witness = failures[0]["evidence"]["witness"]
    assert witness["observations"] == [["worker:old", 1 << 31]], witness
    assert witness["rf"] == [["worker:old", "init:value"]], witness

    mixed = source.replace("match builtin::thread_run_scoped_i64", (
        "let other = builtin::atomic_new_i64(0i64); match builtin::thread_run_scoped_i64"))
    mixed = mixed.replace("2147483647i32, Release);", "2147483647i32, Release);"
                          "builtin::atomic_store_i64(&other, 2i64, Release);")
    computed = source.replace("builtin::atomic_store_i32(&value, 2147483647i32, Release);",
                              "let read = builtin::atomic_load_i32(&value, Relaxed);"
                              "builtin::atomic_store_i32(&value, read, Release);")
    for label, body in (("concurrent_mixed_atomic_widths", mixed), ("concurrent_i32_computed_store", computed)):
        refused = client.call("commit_workspace", scope(author(label, body, "result >= -2147483648")),
                              succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report

    return [(snapshot, "concurrent_i32_signed_bounds.probe", results)]


def check_u32_load_store(client, author):
    source = """{
        let value = builtin::atomic_new_u32(2147483648u32);
        match builtin::thread_run_scoped_i64(|| {
            let old = builtin::atomic_load_u32(&value, Acquire);
            old as I64
        }, || {
            builtin::atomic_store_u32(&value, 4294967295u32, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    high_bit, maximum = 1 << 31, (1 << 32) - 1
    results = [-1, high_bit, maximum]
    label = "concurrent_u32_unsigned_bounds"
    workspace = author(label, source, " or ".join(f"result == {value}" for value in results))
    verification = client.call("verify_workspace", scope(workspace))["report"]
    assert verification["ok"], verification
    checks = verification["report"]["concurrency_checks"]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    for row in checks:
        assert row["possible_results"] == results, row
        assert row["execution"]["cell_bits"] == 32 and row["execution"]["cell_unsigned"] is True, row
        assert row["execution"]["locations"] == {"value": high_bit}, row
    repeat = client.call("verify_workspace", scope(workspace))["report"]["report"]
    assert repeat["reused_concurrency_checks"] == len(checks) and repeat["concurrency_checks"] == checks, repeat
    snapshot = client.call("commit_workspace", scope(workspace))

    for excluded, producer in ((high_bit, "init:value"), (maximum, "parent:0")):
        rejected = client.call("commit_workspace", scope(author(f"{label}_{excluded}", source, f"result != {excluded}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        assert witness["observations"] == [["worker:old", excluded]], witness
        assert witness["rf"] == [["worker:old", producer]], witness
        assert witness["sw"] == ([[producer, "worker:old"]] if excluded == maximum else []), witness

    initializer = "match builtin::thread_run_scoped_i64"
    for other in ("i32", "i64"):
        mixed = source.replace(initializer, f"let other = builtin::atomic_new_{other}(0{other}); " + initializer)
        mixed = mixed.replace("4294967295u32, Release);",
                              f"4294967295u32, Release); builtin::atomic_store_{other}(&other, 2{other}, Release);")
        refused = client.call("commit_workspace", scope(author(f"{label}_mix_{other}", mixed, "result >= -1")),
                              succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report

    computed = source.replace("builtin::atomic_store_u32(&value, 4294967295u32, Release);",
                              "let read = builtin::atomic_load_u32(&value, Relaxed);"
                              "builtin::atomic_store_u32(&value, read, Release);")
    refused = client.call("commit_workspace", scope(author(f"{label}_computed", computed, "result >= -1")),
                          succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    report = refused["verification"]["report"]["report"]
    assert report["unsupported"] and not report.get("concurrency_checks"), report
    return [(snapshot, f"{label}.probe", results)]


def check_u32_relaxed_fetch_add(client, author):
    source = """{
        let value = builtin::atomic_new_u32(4294967295u32);
        let other = builtin::atomic_new_u32(0u32);
        match builtin::thread_run_scoped_i64(|| {
            let old = builtin::atomic_fetch_add_u32(&value, 1u32, Relaxed);
            let wrapped = builtin::atomic_load_u32(&value, Relaxed);
            RETURN as I64
        }, || {
            builtin::atomic_store_u32(&other, 2u32, Relaxed);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    label = "concurrent_u32_relaxed_fetch_add"
    maximum = (1 << 32) - 1
    snapshots = []
    for result, expected in (("old", maximum), ("wrapped", 0)):
        body = source.replace("RETURN", result)
        package = f"{label}_{result}"
        results = [-1, expected]
        workspace = author(package, body, f"result == -1 or result == {expected}")
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            execution = row["execution"]
            assert execution["cell_bits"] == 32 and execution["cell_unsigned"] is True, row
            assert row["possible_results"] == results, row
            assert execution["threads"][0][0] == {
                "kind": "fetch_add", "name": "worker:old", "location": "value", "value": 1, "order": "relaxed",
            }, row
        repeat = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeat["reused_concurrency_checks"] == len(checks) and repeat["concurrency_checks"] == checks, repeat
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{package}.probe", results))
        rejected = client.call("commit_workspace", scope(author(f"{package}_witness", body, f"result != {expected}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        assert witness["observations"] == [["worker:old", maximum], ["worker:wrapped", 0]], witness
        assert witness["rf"] == [["worker:old", "init:value"], ["worker:wrapped", "worker:old"]], witness
        assert dict(witness["mo"])["value"] == ["init:value", "worker:old"] and not witness["sw"], witness

    source = source.replace("RETURN", "wrapped")
    operation = "atomic_fetch_add_u32(&value, 1u32, Relaxed)"
    dynamic = source.replace("let old = builtin::" + operation, (
        "let delta = builtin::atomic_load_u32(&other, Relaxed); "
        "let old = builtin::atomic_fetch_add_u32(&value, delta, Relaxed)"
    ))
    mixed = source.replace("other = builtin::atomic_new_u32(0u32)", "other = builtin::atomic_new_i32(0i32)")
    mixed = mixed.replace("atomic_store_u32(&other, 2u32", "atomic_store_i32(&other, 2i32")
    outside = [("dynamic", dynamic), ("mixed", mixed)]
    for suffix, body in outside:
        refused = client.call("commit_workspace", scope(author(f"{label}_{suffix}", body, "result >= -1")),
                              succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report

    return snapshots


def check_narrow_fence_publication(client, author, *, unsigned):
    lane = "u32" if unsigned else "i32"
    published = (1 << 32) - 1 if unsigned else -(1 << 31)
    source = """{
        let payload = builtin::atomic_new_u32(0u32);
        let flag = builtin::atomic_new_u32(0u32);
        match builtin::thread_run_scoped_i64(|| {
            WORKER_OBSERVE
            let data = builtin::atomic_load_u32(&payload, Relaxed);
            (ready as I64) + (data as I64)
        }, || {
            builtin::atomic_store_u32(&payload, 1u32, Relaxed);
            PARENT_PUBLISH
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }""".replace("u32", lane)
    ready = f"let ready = builtin::atomic_load_{lane}(&flag, Relaxed);"
    acquire = "builtin::atomic_fence(Acquire);"
    publish = f"builtin::atomic_store_{lane}(&flag, {published}{lane}, Relaxed);"
    release = "builtin::atomic_fence(Release);"
    linked = source.replace("WORKER_OBSERVE", f"{ready} {acquire}").replace("PARENT_PUBLISH", f"{release} {publish}")
    late_release = linked.replace(f"{release} {publish}", f"{publish} {release}")
    early_acquire = linked.replace(f"{ready} {acquire}", f"{acquire} {ready}")
    snapshots = []
    for case, body, publisher, release_name, acquire_name, synchronized in (
        ("linked", linked, "parent:2", "parent:1", "worker:1", True),
        ("release_late", late_release, "parent:1", "parent:2", "worker:1", False),
        ("acquire_early", early_acquire, "parent:2", "parent:1", "worker:0", False),
    ):
        label = f"concurrent_{lane}_fences_{case}"
        outcomes = [-1, 0, 1, published + 1]
        if not synchronized:
            outcomes.append(published)
        outcomes.sort()
        workspace = author(label, body, " or ".join(f"result == {value}" for value in outcomes))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            execution = row["execution"]
            assert execution["cell_bits"] == 32 and execution.get("cell_unsigned", False) is unsigned, row
            assert row["possible_results"] == outcomes, row
            fences = [event for thread in execution["threads"] for event in thread if event["kind"] == "fence"]
            assert fences == [
                {"kind": "fence", "name": acquire_name, "order": "acquire"},
                {"kind": "fence", "name": release_name, "order": "release"},
            ], fences
            pin, = [item for item in row["primitive_assumptions"] if item["primitive"] == "builtin__atomic_fence"]
            assert pin["implementation_hash"] and pin["contract_hash"] and pin["runtime_digest"], pin
        repeat = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeat["reused_concurrency_checks"] == len(checks) and repeat["concurrency_checks"] == checks, repeat
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", outcomes))

        excluded = published + 1 if synchronized else published
        refused = client.call("commit_workspace", scope(author(f"{label}_witness", body, f"result != {excluded}")),
                              succeeds=False)
        failures = refused["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), refused
        evidence = failures[0]["evidence"]
        assert evidence["result"] == excluded, evidence
        witness = evidence["witness"]
        payload_source = "parent:0" if synchronized else "init:payload"
        assert witness["rf"] == [["worker:ready", publisher], ["worker:data", payload_source]], witness
        bits = published & 0xFFFF_FFFF
        assert witness["observations"] == [["worker:ready", bits], ["worker:data", int(synchronized)]], witness
        assert witness["sw"] == ([[release_name, acquire_name]] if synchronized else []), witness
        assert (["parent:0", "worker:data"] in witness["hb"]) == synchronized, witness

    return snapshots


def check_i32_relaxed_fetch_add(client, author):
    source = """{
        let value = builtin::atomic_new_i32(2147483647i32);
        let other = builtin::atomic_new_i32(0i32);
        match builtin::thread_run_scoped_i64(|| {
            let old = builtin::atomic_fetch_add_i32(&value, 1i32, Relaxed);
            let wrapped = builtin::atomic_load_i32(&value, Relaxed);
            RETURN as I64
        }, || {
            builtin::atomic_store_i32(&other, -42i32, Relaxed);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    minimum, maximum = -(1 << 31), (1 << 31) - 1
    underflow = source.replace("2147483647i32", "-2147483648i32").replace("&value, 1i32,", "&value, -1i32,")
    snapshots = []
    for label, body, result_name, expected, before, after, delta in (
        ("concurrent_i32_fetch_add_old", source, "old", maximum, maximum, 1 << 31, 1),
        ("concurrent_i32_fetch_add_wrap", source, "wrapped", minimum, maximum, 1 << 31, 1),
        ("concurrent_i32_fetch_add_negative", underflow, "wrapped", maximum, 1 << 31, maximum, -1),
    ):
        body = body.replace("RETURN", result_name)
        results = sorted((-1, expected))
        workspace = author(label, body, f"result == -1 or result == {expected}")
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["execution"]["cell_bits"] == 32 and row["possible_results"] == results, row
            fetch = row["execution"]["threads"][0][0]
            assert fetch == {"kind": "fetch_add", "name": "worker:old", "location": "value",
                             "value": delta, "order": "relaxed"}, fetch
        repeat = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeat["reused_concurrency_checks"] == len(checks) and repeat["concurrency_checks"] == checks, repeat
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
        rejected = client.call("commit_workspace", scope(author(f"{label}_witness", body, f"result != {expected}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        assert witness["observations"] == [["worker:old", before], ["worker:wrapped", after]], witness
        assert witness["rf"] == [["worker:old", "init:value"], ["worker:wrapped", "worker:old"]], witness

    source = source.replace("RETURN", "wrapped")
    mixed = source.replace("other = builtin::atomic_new_i32(0i32)", "other = builtin::atomic_new_i64(0i64)")
    mixed = mixed.replace("atomic_store_i32(&other, -42i32", "atomic_store_i64(&other, -42i64")
    dynamic = source.replace("let old = builtin::atomic_fetch_add_i32(&value, 1i32",
                             "let delta = builtin::atomic_load_i32(&other, Relaxed); "
                             "let old = builtin::atomic_fetch_add_i32(&value, delta")
    for label, body in (("concurrent_i32_fetch_add_mixed", mixed),
                        ("concurrent_i32_fetch_add_dynamic", dynamic)):
        refused = client.call("commit_workspace", scope(author(label, body, "result >= -2147483648")),
                              succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report

    return snapshots


def check_u32_widened_read_sum(client, author):
    source = """{
        let payload = builtin::atomic_new_u32(0u32);
        let flag = builtin::atomic_new_u32(0u32);
        match builtin::thread_run_scoped_i64(|| {
            let ready = builtin::atomic_load_u32(&flag, Acquire);
            let data = builtin::atomic_load_u32(&payload, Relaxed);
            (ready as I64) + (data as I64)
        }, || {
            builtin::atomic_store_u32(&payload, 1u32, Relaxed);
            builtin::atomic_store_u32(&flag, 4294967295u32, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    maximum = (1 << 32) - 1
    relaxed = source.replace("atomic_load_u32(&flag, Acquire)", "atomic_load_u32(&flag, Relaxed)")
    initialized_max = source.replace("atomic_new_u32(0u32)", f"atomic_new_u32({maximum}u32)")
    initialized_max = initialized_max.replace("match builtin::thread_run_scoped_i64",
                                              "let other = builtin::atomic_new_u32(0u32);\n"
                                              "        match builtin::thread_run_scoped_i64")
    initialized_max = initialized_max.replace("&payload, 1u32, Relaxed", "&other, 1u32, Relaxed")
    initialized_max = initialized_max.replace("            builtin::atomic_store_u32(&flag, 4294967295u32, Release);\n", "")

    snapshots = []
    for case, body, results, excluded, observed, read_from, sync in (
        ("acquire", source, [-1, 0, 1, maximum + 1], maximum + 1, [maximum, 1],
         ["parent:1", "parent:0"], [["parent:1", "worker:ready"]]),
        ("relaxed", relaxed, [-1, 0, 1, maximum, maximum + 1], maximum, [maximum, 0],
         ["parent:1", "init:payload"], []),
        ("maximum", initialized_max, [-1, 2 * maximum], 2 * maximum, [maximum, maximum],
         ["init:flag", "init:payload"], []),
    ):
        label = f"concurrent_u32_sum_{case}"
        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            execution = row["execution"]
            assert execution["cell_bits"] == 32 and execution["cell_unsigned"] is True, row
            assert row["possible_results"] == results, row
            assert execution["result"] == {
                "op": "add", "left": {"read": "worker:ready"}, "right": {"read": "worker:data"},
            }, row
        repeat = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeat["reused_concurrency_checks"] == len(checks) and repeat["concurrency_checks"] == checks, repeat
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
        rejected = client.call("commit_workspace", scope(author(f"{label}_witness", body, f"result != {excluded}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        reads = ["worker:ready", "worker:data"]
        assert witness["observations"] == [list(pair) for pair in zip(reads, observed, strict=True)], witness
        assert witness["rf"] == [list(pair) for pair in zip(reads, read_from, strict=True)], witness
        assert witness["sw"] == sync, witness
        assert (["parent:0", "worker:data"] in witness["hb"]) == (case == "acquire"), witness

    late_cast = initialized_max.replace("(ready as I64) + (data as I64)", "(ready + data) as I64")
    mixed = initialized_max.replace("other = builtin::atomic_new_u32(0u32)", "other = builtin::atomic_new_i64(0i64)")
    mixed = mixed.replace("atomic_store_u32(&other, 1u32", "atomic_store_i64(&other, 1i64")
    for label, body in (("concurrent_u32_sum_late_cast", late_cast), ("concurrent_u32_sum_mixed", mixed)):
        refused = client.call("commit_workspace", scope(author(label, body, "result >= -1")), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report

    return snapshots


def check_u32_acquire_fetch_add(client, author):
    return check_u32_ordered_fetch_add(client, author, "Acquire")


def check_u32_release_fetch_add(client, author):
    return check_u32_ordered_fetch_add(client, author, "Release")


def check_u32_acqrel_fetch_add(client, author):
    return check_u32_ordered_fetch_add(client, author, "AcqRel")


def check_u32_ordered_fetch_add(client, author, ordering):
    source = """{
        let payload = builtin::atomic_new_u32(0u32);
        let flag = builtin::atomic_new_u32(0u32);
        match builtin::thread_run_scoped_i64(|| {
            let ready = builtin::atomic_load_u32(&flag, Acquire);
            let data = builtin::atomic_load_u32(&payload, Relaxed);
            (ready as I64) + (data as I64)
        }, || {
            builtin::atomic_store_u32(&payload, 1u32, Relaxed);
            builtin::atomic_store_u32(&flag, 4294967295u32, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    operation = f"atomic_fetch_add_u32(&flag, 1u32, {ordering})"
    reader = source.replace("atomic_load_u32(&flag, Acquire)", operation)
    publisher = source.replace("builtin::atomic_store_u32(&flag, 4294967295u32, Release);",
                               f"let published = builtin::atomic_fetch_add_u32(&flag, 4294967295u32, {ordering});")
    cases = [
        ("reader", reader, ordering, ordering in ("Acquire", "AcqRel")),
        ("publisher", publisher, ordering, ordering in ("Release", "AcqRel")),
    ]
    if ordering == "Acquire":
        relaxed_reader = reader.replace(operation, operation.replace(ordering, "Relaxed"))
        cases.insert(1, ("relaxed_reader", relaxed_reader, "Relaxed", False))
    maximum = (1 << 32) - 1
    prefix = f"concurrent_u32_{ordering.lower()}_fetch_add"
    snapshots = []
    for case, body, fetch_order, synchronized in cases:
        outcomes = [-1, 0, 1, maximum + 1] if synchronized else [-1, 0, 1, maximum, maximum + 1]
        rejected_result = maximum + 1 if synchronized else maximum
        label = f"{prefix}_{case}"
        workspace = author(label, body, " or ".join(f"result == {value}" for value in outcomes))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        publishing = case == "publisher"
        fetch = {
            "kind": "fetch_add", "name": "parent:published" if publishing else "worker:ready", "location": "flag",
            "value": maximum if publishing else 1, "order": "acq_rel" if fetch_order == "AcqRel" else fetch_order.lower(),
        }
        thread, event = (1, 1) if publishing else (0, 0)
        for row in checks:
            execution = row["execution"]
            assert execution["cell_bits"] == 32 and execution["cell_unsigned"] is True, row
            assert row["possible_results"] == outcomes, row
            assert execution["threads"][thread][event] == fetch, row
        repeat = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeat["reused_concurrency_checks"] == len(checks) and repeat["concurrency_checks"] == checks, repeat
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", outcomes))
        rejected = client.call("commit_workspace", scope(author(f"{label}_witness", body,
                                                                f"result != {rejected_result}")), succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        producer = "parent:published" if publishing else "parent:1"
        payload_source = "parent:0" if synchronized else "init:payload"
        rf = [["worker:ready", producer], ["worker:data", payload_source]]
        observed = [["worker:ready", maximum], ["worker:data", int(synchronized)]]
        order = ["init:flag", producer]
        if publishing:
            rf.append(["parent:published", "init:flag"])
            observed.append(["parent:published", 0])
        else:
            order.append("worker:ready")
        assert witness["rf"] == rf and witness["observations"] == observed, witness
        assert dict(witness["mo"])["flag"] == order, witness
        assert witness["sw"] == ([[producer, "worker:ready"]] if synchronized else []), witness
        assert (["parent:0", "worker:data"] in witness["hb"]) == synchronized, witness

    wrap = """{
        let value = builtin::atomic_new_u32(4294967295u32);
        let other = builtin::atomic_new_u32(0u32);
        match builtin::thread_run_scoped_i64(|| {
            let old = builtin::atomic_fetch_add_u32(&value, 1u32, ORDER);
            let wrapped = builtin::atomic_load_u32(&value, Relaxed);
            wrapped as I64
        }, || {
            builtin::atomic_store_u32(&other, 2u32, Relaxed);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }""".replace("ORDER", ordering)
    label = f"{prefix}_wrap"
    snapshot = client.call("commit_workspace", scope(author(label, wrap, "result == -1 or result == 0")))
    snapshots.append((snapshot, f"{label}.probe", [-1, 0]))
    rejected = client.call("commit_workspace", scope(author(f"{label}_witness", wrap, "result != 0")), succeeds=False)
    failures = rejected["verification"]["failures"]
    assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
    witness = failures[0]["evidence"]["witness"]
    assert witness["observations"] == [["worker:old", maximum], ["worker:wrapped", 0]], witness
    assert witness["rf"] == [["worker:old", "init:value"], ["worker:wrapped", "worker:old"]], witness
    assert not witness["sw"], witness

    dynamic = reader.replace("let ready = builtin::" + operation, (
        "let delta = builtin::atomic_load_u32(&payload, Relaxed); "
        f"let ready = builtin::atomic_fetch_add_u32(&flag, delta, {ordering})"
    ))
    mixed = wrap.replace("other = builtin::atomic_new_u32(0u32)", "other = builtin::atomic_new_i64(0i64)")
    mixed = mixed.replace("atomic_store_u32(&other, 2u32", "atomic_store_i64(&other, 2i64")
    for suffix, body in (("dynamic", dynamic), ("mixed", mixed)):
        refused = client.call("commit_workspace", scope(author(f"{prefix}_{suffix}",
                                                                body, "result >= -1")), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report

    return snapshots


def check_i32_widened_read_sum(client, author):
    source = """{
        let payload = builtin::atomic_new_i32(0i32);
        let flag = builtin::atomic_new_i32(0i32);
        match builtin::thread_run_scoped_i64(|| {
            let ready = builtin::atomic_load_i32(&flag, Acquire);
            let data = builtin::atomic_load_i32(&payload, Relaxed);
            (ready as I64) + (data as I64)
        }, || {
            builtin::atomic_store_i32(&payload, 1i32, Relaxed);
            builtin::atomic_store_i32(&flag, 2i32, Release);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }"""
    minimum = -(1 << 31)
    bounds = source.replace("atomic_new_i32(0i32)", f"atomic_new_i32({minimum}i32)")
    bounds = bounds.replace(", 1i32, Relaxed);", f", {minimum}i32, Relaxed);")
    bounds = bounds.replace(", 2i32, Release);", f", {minimum}i32, Release);")
    load = "atomic_load_i32(&flag, Acquire)"
    relaxed = source.replace(load, "atomic_load_i32(&flag, Relaxed)")
    snapshots = []
    for label, body, results, excluded in (
        ("concurrent_i32_sum_acquire", source, [-1, 0, 1, 3], None),
        ("concurrent_i32_sum_relaxed", relaxed, [-1, 0, 1, 2, 3], 2),
        ("concurrent_i32_sum_minimum", bounds, [2 * minimum, -1], 2 * minimum),
    ):
        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["execution"]["cell_bits"] == 32 and row["possible_results"] == results, row
            assert row["execution"]["result"] == {
                "op": "add", "left": {"read": "worker:ready"}, "right": {"read": "worker:data"},
            }, row
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
        if excluded is None:
            continue
        rejected = client.call("commit_workspace", scope(author(f"{label}_witness", body, f"result != {excluded}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        if excluded == 2:
            assert witness["rf"] == [["worker:ready", "parent:1"], ["worker:data", "init:payload"]], witness
            assert witness["observations"] == [["worker:ready", 2], ["worker:data", 0]], witness
            assert not witness["sw"], witness
        else:
            assert witness["observations"] == [["worker:ready", 1 << 31], ["worker:data", 1 << 31]], witness

    late_cast = source.replace("(ready as I64) + (data as I64)", "(ready + data) as I64")
    refused = client.call("commit_workspace", scope(author("concurrent_i32_sum_late_cast",
                                                          late_cast, "result >= -1")), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    report = refused["verification"]["report"]["report"]
    assert report["unsupported"] and not report.get("concurrency_checks"), report

    snapshots.extend(check_i32_ordered_fetch_add(client, author, source))
    return snapshots


def check_i32_ordered_fetch_add(client, author, source):
    load_flag = "atomic_load_i32(&flag, Acquire)"
    store_flag = "builtin::atomic_store_i32(&flag, 2i32, Release);"
    reader = source.replace(load_flag, "atomic_fetch_add_i32(&flag, 1i32, Acquire)")
    relaxed = reader.replace("atomic_fetch_add_i32(&flag, 1i32, Acquire)",
                             "atomic_fetch_add_i32(&flag, 1i32, Relaxed)")
    publisher = source.replace(store_flag, "let published = builtin::atomic_fetch_add_i32(&flag, 2i32, Acquire);")
    release_reader = reader.replace("&flag, 1i32, Acquire)", "&flag, 1i32, Release)")
    release_publisher = publisher.replace("&flag, 2i32, Acquire)", "&flag, 2i32, Release)")
    relaxed_publisher = publisher.replace("&flag, 2i32, Acquire)", "&flag, 2i32, Relaxed)")
    acq_rel_reader = reader.replace("&flag, 1i32, Acquire)", "&flag, 1i32, AcqRel)")
    acq_rel_publisher = publisher.replace("&flag, 2i32, Acquire)", "&flag, 2i32, AcqRel)")
    snapshots = []
    for label, body, results, excluded, row_event, order in (
        ("concurrent_i32_fetch_add_acquires", reader, [-1, 0, 1, 3], 3, "worker:ready", "acquire"),
        ("concurrent_i32_sum_fetch_add", relaxed, [-1, 0, 1, 2, 3], 2, "worker:ready", "relaxed"),
        ("concurrent_i32_fetch_add_acquire_writer", publisher, [-1, 0, 1, 2, 3], 2, "parent:published", "acquire"),
        ("concurrent_i32_fetch_add_release_reader", release_reader, [-1, 0, 1, 2, 3], 2, "worker:ready", "release"),
        ("concurrent_i32_fetch_add_release_writer", release_publisher, [-1, 0, 1, 3], 3, "parent:published", "release"),
        ("concurrent_i32_fetch_add_relaxed_writer", relaxed_publisher, [-1, 0, 1, 2, 3], 2, "parent:published", "relaxed"),
        ("concurrent_i32_fetch_add_acq_rel_reader", acq_rel_reader, [-1, 0, 1, 3], 3, "worker:ready", "acq_rel"),
        ("concurrent_i32_fetch_add_acq_rel_writer", acq_rel_publisher, [-1, 0, 1, 3], 3, "parent:published", "acq_rel"),
    ):
        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            assert row["execution"]["cell_bits"] == 32 and row["possible_results"] == results, row
            fetch, = [event for thread in row["execution"]["threads"] for event in thread
                      if event["kind"] == "fetch_add"]
            assert fetch["name"] == row_event and fetch["order"] == order, fetch
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
        rejected = client.call("commit_workspace", scope(author(f"{label}_witness", body, f"result != {excluded}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        flag_source = "parent:published" if row_event == "parent:published" else "parent:1"
        data_source = "parent:0" if excluded == 3 else "init:payload"
        rf = [["worker:ready", flag_source], ["worker:data", data_source]]
        flag_order = ["init:flag", flag_source]
        if row_event == "parent:published":
            rf.append(["parent:published", "init:flag"])
        else:
            flag_order.append("worker:ready")
        assert dict(witness["mo"])["flag"] == flag_order, witness
        assert witness["rf"] == rf, witness
        assert witness["sw"] == ([[flag_source, "worker:ready"]] if excluded == 3 else []), witness

    operation = "atomic_fetch_add_i32(&flag, 1i32, Acquire)"
    dynamic = reader.replace("let ready = builtin::" + operation, (
        "let delta = builtin::atomic_load_i32(&payload, Relaxed); "
        "let ready = builtin::atomic_fetch_add_i32(&flag, delta, AcqRel)"
    ))
    refused = client.call("commit_workspace", scope(author("concurrent_i32_fetch_add_unsupported_nonliteral",
                                                          dynamic, "result >= -1")), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    report = refused["verification"]["report"]["report"]
    assert report["unsupported"] and not report.get("concurrency_checks"), report
    return snapshots


def check_i32_seq_cst_fetch_add(client, author):
    return check_narrow_seq_cst_fetch_add(client, author, unsigned=False)


def check_u32_seq_cst_fetch_add(client, author):
    return check_narrow_seq_cst_fetch_add(client, author, unsigned=True)


def check_narrow_seq_cst_fetch_add(client, author, *, unsigned):
    word = "u32" if unsigned else "i32"
    sentinel = (1 << 32) - 1 if unsigned else 4
    prefix = f"concurrent_{word}_seq_cst_fetch_add"
    source = """{
        let x = builtin::atomic_new_WORD(0WORD);
        let y = builtin::atomic_new_WORD(0WORD);
        match builtin::thread_run_scoped_i64(|| {
            let marker = builtin::atomic_load_WORD(&x, SeqCst);
            let old = builtin::atomic_fetch_add_WORD(&y, 1WORD, RMW_ORDER);
            (marker as I64) + (old as I64)
        }, || {
            builtin::atomic_store_WORD(&y, 1WORD, SeqCst);
            builtin::atomic_store_WORD(&x, 2WORD, SeqCst);
            builtin::atomic_store_WORD(&x, SENTINELWORD, Relaxed);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }""".replace("SENTINEL", str(sentinel)).replace("WORD", word)
    snapshots = []
    for order, label, results, excluded in (
        ("SeqCst", prefix, [-1, 0, 1, 3, sentinel + 1], sentinel + 1),
        ("AcqRel", f"{prefix}_control", [-1, 0, 1, 3, sentinel, sentinel + 1], sentinel),
    ):
        body = source.replace("RMW_ORDER", order)
        workspace = author(label, body, " or ".join(f"result == {value}" for value in results))
        verification = client.call("verify_workspace", scope(workspace))["report"]
        assert verification["ok"], verification
        checks = verification["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        for row in checks:
            execution = row["execution"]
            assert execution["cell_bits"] == 32 and execution.get("cell_unsigned", False) is unsigned, row
            assert row["possible_results"] == results, row
        repeat = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert repeat["reused_concurrency_checks"] == len(checks) and repeat["concurrency_checks"] == checks, repeat
        snapshots.append((client.call("commit_workspace", scope(workspace)), f"{label}.probe", results))
        rejected = client.call("commit_workspace", scope(author(f"{label}_witness", body, f"result != {excluded}")),
                               succeeds=False)
        failures = rejected["verification"]["failures"]
        assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
        witness = failures[0]["evidence"]["witness"]
        sc = ["parent:0", "parent:1", "worker:marker"]
        assert dict(witness["mo"])["x"] == ["init:x", "parent:1", "parent:2"], witness
        assert witness["observations"] == [
            ["worker:marker", sentinel], ["worker:old", int(order == "SeqCst")],
        ], witness
        if order == "SeqCst":
            assert witness["rf"] == [["worker:marker", "parent:2"], ["worker:old", "parent:0"]], witness
            assert dict(witness["mo"])["y"] == ["init:y", "parent:0", "worker:old"], witness
            assert witness["sc"] == [*sc, "worker:old"], witness
            assert witness["sw"] == [["parent:0", "worker:old"]], witness
        else:
            assert witness["rf"] == [["worker:marker", "parent:2"], ["worker:old", "init:y"]], witness
            assert dict(witness["mo"])["y"] == ["init:y", "worker:old", "parent:0"], witness
            assert witness["sc"] == sc and not witness["sw"], witness

    initial = (1 << 32) - 1 if unsigned else (1 << 31) - 1
    wrapped = 0 if unsigned else -(1 << 31)
    wrap = """{
        let value = builtin::atomic_new_WORD(INITIALWORD);
        let other = builtin::atomic_new_WORD(0WORD);
        match builtin::thread_run_scoped_i64(|| {
            let old = builtin::atomic_fetch_add_WORD(&value, 1WORD, SeqCst);
            let wrapped = builtin::atomic_load_WORD(&value, Relaxed);
            wrapped as I64
        }, || {
            builtin::atomic_store_WORD(&other, 2WORD, Relaxed);
        }) {
            Ok(value) => value,
            Err(_) => -1i64,
        }
    }""".replace("INITIAL", str(initial)).replace("WORD", word)
    label = f"{prefix}_wrap"
    workspace = author(label, wrap, f"result == -1 or result == {wrapped}")
    snapshot = client.call("commit_workspace", scope(workspace))
    snapshots.append((snapshot, f"{label}.probe", sorted((-1, wrapped))))
    rejected = client.call("commit_workspace", scope(author(f"{label}_witness", wrap, f"result != {wrapped}")),
                           succeeds=False)
    failures = rejected["verification"]["failures"]
    assert failures and all(row["kind"] == "concurrent-result-domain" for row in failures), rejected
    witness = failures[0]["evidence"]["witness"]
    assert witness["observations"] == [["worker:old", initial], ["worker:wrapped", wrapped % (1 << 32)]], witness
    assert witness["rf"] == [["worker:old", "init:value"], ["worker:wrapped", "worker:old"]], witness
    assert witness["sc"] == ["worker:old"], witness

    seq_cst = source.replace("RMW_ORDER", "SeqCst")
    nonliteral = seq_cst.replace(f"atomic_fetch_add_{word}(&y, 1{word},", f"atomic_fetch_add_{word}(&y, marker,")
    mixed = seq_cst.replace("match builtin::thread_run_scoped_i64", (
        "let other = builtin::atomic_new_i64(0i64); match builtin::thread_run_scoped_i64"))
    marker_store = f"{sentinel}{word}, Relaxed);"
    mixed = mixed.replace(marker_store, marker_store + " builtin::atomic_store_i64(&other, 2i64, Relaxed);")
    for label, body in (("nonliteral", nonliteral), ("mixed", mixed)):
        refused = client.call("commit_workspace", scope(author(f"{prefix}_{label}",
                                                              body, "result >= -1")), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        report = refused["verification"]["report"]["report"]
        assert report["unsupported"] and not report.get("concurrency_checks"), report
    return snapshots


def check_native_atomic_outcomes(client, directory, compiler, fault_library, snapshot, export, outcomes):
    for optimized in (False, True):
        level = 3 if optimized else 0
        output = client.call("build_package", {
            "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "optimize": optimized,
        })
        probe = output["exports"][export]
        source = directory / "atomic-publication-driver.rs"
        source.write_text(f"""fn main() {{
    if std::env::args_os().nth(1).is_some() {{
        assert_eq!(llmlang_native::{probe}(), -1);
    }} else {{
        for _ in 0..64 {{
            assert!({outcomes}.contains(&llmlang_native::{probe}()));
        }}
    }}
}}
""")
        binary = directory / "atomic-publication-driver"
        with run_timing.step("compiler", f"compile atomic publication driver for O{level}"):
            subprocess.run([compiler, "--edition=2021", "--extern", f"llmlang_native={output['artifact']}",
                            source, "-o", binary], check=True, timeout=30)
        with run_timing.step("process", f"run atomic publication driver for O{level}"):
            subprocess.run([binary], check=True, timeout=10)
            subprocess.run([binary, "expect-failure"], check=True, timeout=10,
                           env={**os.environ, "LD_PRELOAD": str(fault_library)})


def build_start_fault(directory):
    injector = directory / "thread-start-fault.c"
    injector.write_text("""
#include <errno.h>
#include <pthread.h>

int pthread_create(pthread_t *thread, const pthread_attr_t *attr,
                   void *(*entry)(void *), void *argument) {
    return EAGAIN;
}
""")
    library = directory / "thread-start-fault.so"
    with run_timing.step("compiler", "hosted thread start fault injector"):
        subprocess.run(["cc", "-shared", "-fPIC", injector, "-o", library], check=True, timeout=30)
    return library


def check_runtime_lifecycle(compiler, directory, fault_library):
    """Observe resource ownership and TLS addresses at the trusted host boundary."""
    runtime = Path(__file__).resolve().parents[3] / "src/server/native_host_thread.rs"
    source = directory / "thread-runtime-probe.rs"
    source.write_text(f"include!({json.dumps(str(runtime))});\n" + """
use __llmlang_host_thread::*;
use std::cell::RefCell;
use std::sync::{mpsc, Arc, Barrier};
use std::sync::atomic::{AtomicUsize, Ordering};

struct DropCount(Arc<AtomicUsize>);
impl Drop for DropCount {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

struct DropOnCaller {
    count: Arc<AtomicUsize>,
    caller: std::thread::ThreadId,
}

impl Drop for DropOnCaller {
    fn drop(&mut self) {
        assert_eq!(std::thread::current().id(), self.caller);
        self.count.fetch_add(1, Ordering::Relaxed);
    }
}

struct ObserveExit(mpsc::Sender<Result<i64, ThreadLocalError>>);
impl Drop for ObserveExit {
    fn drop(&mut self) {
        self.0.send(thread_local_with_i64(|| 99, |value| *value)).unwrap();
    }
}

thread_local! {
    static CLEANUP: RefCell<Option<DropCount>> = const { RefCell::new(None) };
    static EXIT_OBSERVER: RefCell<Option<ObserveExit>> = const { RefCell::new(None) };
}

fn main() {
    let count = Arc::new(AtomicUsize::new(0));
    if std::env::args_os().nth(1).is_some() {
        let caller = std::thread::current().id();
        let owned = DropOnCaller { count: count.clone(), caller };
        let start = thread_spawn_i64(move || {
            drop(owned);
            panic!("owned worker entered after a failed start");
        });
        assert!(matches!(start, Err(ThreadSpawnError { os_code: Some(11) })));
        assert_eq!(count.load(Ordering::Relaxed), 1);

        let scoped = DropOnCaller { count: count.clone(), caller };
        let parent_count = Arc::new(AtomicUsize::new(0));
        let parent = DropOnCaller { count: parent_count.clone(), caller };
        let start = thread_run_scoped_i64(
            move || {
                drop(scoped);
                panic!("scoped worker entered after a failed start");
            },
            move || {
                drop(parent);
                panic!("parent ran after a failed start");
            },
        );
        assert!(matches!(start, Err(ScopedThreadError::Start(ThreadSpawnError { os_code: Some(11) }))));
        assert_eq!(count.load(Ordering::Relaxed), 2);
        assert_eq!(parent_count.load(Ordering::Relaxed), 1);
        return;
    }

    let owned = DropCount(count.clone());
    let main_thread = std::thread::current().id();
    let main_address = thread_local_with_i64(|| 1, |value| value as *const i64 as i64).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let worker_barrier = barrier.clone();
    let (publish_address, observe_address) = mpsc::channel();
    let (exit_observer, completed_exit) = mpsc::channel();
    let worker = thread_spawn_i64(move || {
        assert_ne!(std::thread::current().id(), main_thread);
        CLEANUP.with(|cleanup| *cleanup.borrow_mut() = Some(owned));
        EXIT_OBSERVER.with(|watch| *watch.borrow_mut() = Some(ObserveExit(exit_observer)));
        let address = thread_local_with_i64(|| 5, |value| value as *const i64 as i64).unwrap();
        publish_address.send(address).unwrap();
        worker_barrier.wait();
        9
    }).ok().unwrap();
    assert_ne!(observe_address.recv().unwrap(), main_address);
    assert_eq!(count.load(Ordering::Relaxed), 0);
    barrier.wait();
    assert_eq!(thread_join_i64(worker), Ok(9));
    assert_eq!(completed_exit.try_recv().unwrap(), Err(ThreadLocalError::Unavailable));
    assert_eq!(count.load(Ordering::Relaxed), 1);

    let (put_handle, take_handle) = mpsc::sync_channel(0);
    let (report, outcome) = mpsc::sync_channel(0);
    let worker = thread_spawn_i64(move || {
        report.send(thread_join_i64(take_handle.recv().unwrap())).unwrap();
        0
    }).ok().unwrap();
    assert!(put_handle.send(worker).is_ok());
    assert_eq!(outcome.recv().unwrap(), Err(ThreadJoinError::SelfJoin));

    let detached = DropCount(count.clone());
    let (release, start) = mpsc::sync_channel(0);
    let (finish, complete) = mpsc::sync_channel(0);
    let worker = thread_spawn_i64(move || {
        start.recv().unwrap();
        drop(detached);
        finish.send(()).unwrap();
        0
    }).ok().unwrap();
    drop(worker);
    assert_eq!(count.load(Ordering::Relaxed), 1);
    release.send(()).unwrap();
    complete.recv().unwrap();
    assert_eq!(count.load(Ordering::Relaxed), 2);

    std::panic::set_hook(Box::new(|_| {}));
    let panic = thread_spawn_i64(|| panic!("thread failure")).ok().unwrap();
    assert_eq!(thread_join_i64(panic), Err(ThreadJoinError::Panicked));
    let after_unwind = std::thread::spawn(|| {
        let failure = std::panic::catch_unwind(|| thread_local_with_i64(|| panic!("init"), |_| 0));
        assert!(failure.is_err());
        thread_local_with_i64(|| 24, |value| *value)
    }).join().unwrap();
    assert_eq!(after_unwind, Ok(24));
}
""")
    for level in (0, 3):
        binary = directory / f"thread-runtime-probe-O{level}"
        with run_timing.step("compiler", f"hosted thread lifecycle rustc O{level}"):
            subprocess.run([compiler, "--edition=2021", "-C", f"opt-level={level}",
                            source, "-o", binary], check=True, timeout=30)
        with run_timing.step("scenario", f"hosted thread lifecycle O{level}"):
            subprocess.run([binary], check=True, timeout=10)
        with run_timing.step("scenario", f"hosted thread failed start O{level}"):
            subprocess.run([binary, "expect-failure"], check=True, timeout=10,
                           env={**os.environ, "LD_PRELOAD": str(fault_library)})


def check_borrow_rejections(client, builtin_version):
    for name, body, expected in (
        ("thread_entry_borrow", """{
            let value = 18i64;
            let shared = &value;
            builtin::thread_spawn_i64(move || *shared);
            true
        }""", "does not live long enough"),
        ("thread_raw_pointer_transfer", """{
            let pointer: CMutPtr<Void> = c_null_mut();
            builtin::thread_spawn_i64(move || if c_is_null(pointer) { 0i64 } else { 1i64 });
            true
        }""", "cannot be sent between threads safely"),
        ("thread_local_cancel_control", """{
            let control = builtin::task_cancel_new();
            let borrowed = &control;
            builtin::thread_run_scoped_i64(|| {
                if builtin::task_cancel(borrowed) { 1i64 } else { 0i64 }
            }, || {});
            true
        }""", "cannot be shared between threads safely"),
        ("thread_overlapping_exclusive_places", """{
            let mut counters = (5i64, 7i64);
            builtin::thread_run_scoped_i64(|| {
                let first = &mut counters.0;
                *first = 12i64;
                *first
            }, || {
                let first = &mut counters.0;
                *first = 23i64;
            });
            true
        }""", "cannot borrow `counters.0` as mutable more than once at a time"),
        ("thread_overlapping_exclusive_and_shared_places", """{
            let mut counters = (5i64, 7i64);
            let mut observed = 0i64;
            builtin::thread_run_scoped_i64(|| {
                let first = &mut counters.0;
                *first = 12i64;
                *first
            }, || {
                observed = counters.0;
            });
            observed >= 0i64
        }""", "cannot borrow `counters.0` as immutable because it is also borrowed as mutable"),
        ("thread_callback_escape", """{
            builtin::thread_local_with_i64(|| 1i64, |shared| shared);
            true
        }""", "expected `i64`, found `&i64`"),
        ("thread_handle_reuse", """{
            let worker = match builtin::thread_spawn_i64(move || 12i64) {
                Ok(handle) => handle,
                Err(_) => return false,
            };
            builtin::thread_join_i64(worker);
            builtin::thread_join_i64(worker);
            true
        }""", "use of moved value"),
    ):
        workspace = client.call("create_package", {"name": name, "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
            {"op": "pin_dependency", "name": "builtin", "version": builtin_version,
             "expected_version": None},
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "run", "signature": "() -> Bool",
             "canonical_body": body, "provided_contract": local("plain")},
            {"op": "put_interface", "id": "api", "name": "run", "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("run"),
             "expected_implementation": None},
        ]))
        snapshot = client.call("commit_workspace", scope(edited))
        rejected = client.call("build_package", {
            "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed" and expected in rejected["message"], rejected

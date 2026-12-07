"""Verify the ordinary libc selector against the real hosted and FS slot providers."""

import os
import subprocess
from pathlib import Path

from atomic_builtins import publish as publish_builtins
from libc_errno_location import (
    CONTRACT, GET_SIGNATURE, LOCATION, SIGNATURE,
    access_declarations, location_declarations, slot_declarations,
)
from libc_fixtures import export, publish_package
from mcp_e2e import apply_request, local, scope
from run_timing import step


def author_location(client, builtin, version, source, **access):
    workspace = client.call("create_package", {"name": "libc", "language_version": "2.5.8.1.1"})
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": None},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
             "expected_version": None},
            *location_declarations(source),
            *access_declarations(**access),
        ],
    ))


def check_libc_errno_origins(client, root):
    runtime = publish_builtins(
        client.call, host_threads=True, pinned_fiber=True, stackless_handoff=True,
        blocking_offload=True,
    )
    workspace = client.call("open_workspace", {"snapshot_id": runtime["snapshot_id"]})
    runtime_with_slots = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "scoped-errno-runtime", [
            {"op": "set_version", "version": "scoped-errno-runtime", "expected_version": runtime["version"]},
            {"op": "put_contract", "id": "plain", "rules": []},
            *slot_declarations(local("plain")),
        ],
    ))
    builtin = client.call("commit_workspace", scope(runtime_with_slots))
    reject_retired_errno_wrappers(client, builtin)
    edited = author_location(client, builtin, "errno-origins", LOCATION)
    verification = client.call("verify_workspace", scope(edited))
    report = verification["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED", verification
    checks = report["pointer_origin_checks"]
    assert {row["kind"] for row in checks} == {
        "body_conformance", "call_refinement", "public_refinement",
    }, checks
    assert {row["predicate"] for row in checks} == {
        CONTRACT, "reads_current_errno()", "writes_current_errno(value)",
    }, checks
    assert all(row["status"] == "VERIFIED" and len(row["primitive_assumptions"]) == 2
               for row in checks), checks
    for row in checks:
        if row["predicate"] != CONTRACT:
            assert row["location_implementation_hash"] == edited["identities"]["errno_location"], row
    libc = client.call("commit_workspace", scope(edited))

    swapped = author_location(
        client, builtin, "errno-origins-swapped",
        LOCATION.replace("{ thread_slot } else { task }", "{ task } else { thread_slot }"),
    )
    failure = client.call("commit_workspace", scope(swapped), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    assert any(row["kind"] == "pointer-origin" for row in failure["verification"]["failures"]), failure

    constant = author_location(client, builtin, "errno-constant-store", LOCATION,
                               write="{ unsafe { *libc::errno_location() = 0i32; } }")
    failure = client.call("commit_workspace", scope(constant), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    witnesses = [row["evidence"]["counterexample"] for row in failure["verification"]["failures"]
                 if row["kind"] == "pointer-origin"]
    assert {"value": 1, "actual_stored_value": 0} in witnesses, failure

    hosted = publish_package(client.call, "libc_errno_access_probe", {"libc": libc}, [
        *export("location", SIGNATURE, "{ unsafe { libc::errno_location() } }",
                c_symbol="llmlang_c_errno_location",
                c_signature={"parameters": [], "result": "int_ptr"}),
        *export("get", GET_SIGNATURE, "{ libc::errno_get() }", c_symbol="llmlang_c_errno_get"),
        *export("set", "safe (value: I32) -> I32", "{ libc::errno_set(value); 0i32 }",
                c_symbol="llmlang_c_errno_set"),
    ])
    source = Path(__file__).with_name("fixtures") / "libc_errno_origins.c"
    for optimize in (False, True):
        level = "-O2" if optimize else "-O0"
        built = client.call("build_package", {
            "snapshot_id": hosted["snapshot_id"], "target": "linux-x86_64",
            "artifact_kind": "c_shared", "optimize": optimize,
        })
        binary = root / f"libc-errno-origins{level}"
        with step("compiler", f"cc libc errno origins {level}"):
            subprocess.run([
                "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-pthread", level,
                "-include", built["header"], source, built["artifact"],
                built["runtime_provider"]["artifact"], f"-Wl,-rpath,{Path(built['artifact']).parent}",
                "-o", binary,
            ], check=True, timeout=30)
        with step("process", f"run libc errno origins {level}"):
            subprocess.run([binary], check=True, timeout=10)

    independent = publish_package(client.call, "independent_errno_origins", {"libc": libc}, export(
        "main", "() -> ExitStatus", """{
            let slot = unsafe { libc::errno_location() };
            if c_is_null(slot) || libc::errno_get() != 0i32 { return 1; }
            libc::errno_set(43i32);
            if unsafe { libc::errno_location() == slot && *slot == 43i32 }
                && libc::errno_get() == 43i32 { 0 } else { 2 }
        }""",
    ))
    built = client.call("build_package", {
        "snapshot_id": independent["snapshot_id"], "target": "linux-x86_64",
    })
    program_headers = subprocess.check_output(["readelf", "--program-headers", built["artifact"]], text=True)
    assert "INTERP" not in program_headers, program_headers
    with step("process", "run independent errno origins"):
        subprocess.run([built["artifact"]], check=True, timeout=10)

    check_movable_errno_access(client, builtin, libc)
    check_blocking_errno_access(client, root, builtin, libc)


def reject_retired_errno_wrappers(client, builtin):
    workspace = client.call("open_workspace", {"snapshot_id": builtin["snapshot_id"]})
    for suffix, signature, args in (
        ("location", SIGNATURE, ""),
        ("get", "() -> I32", ""),
        ("set", "(value: I32) -> Unit", "value"),
    ):
        symbol = f"builtin__libc_errno_{suffix}"
        failure = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], f"retired-{suffix}", [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "retired", "signature": signature,
                 "canonical_body": f"{{ {symbol}({args}) }}", "provided_contract": local("plain"),
                 "arch": "x86_64", "os": "linux"},
            ],
        ), succeeds=False)
        assert failure["code"] == "ValidationFailed" and symbol in failure["message"], failure


def check_movable_errno_access(client, builtin, libc):
    program = publish_package(client.call, "scoped_movable_errno", {"builtin": builtin, "libc": libc}, [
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
            if builtin::task_run_movable_fiber_i64(|| scoped_movable_errno::entry()) != Some(19i64) {
                return 1;
            }
            if libc::errno_get() == 87i32 { 0 } else { 2 }
        }"""),
    ])
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        with step("process", "run movable errno access"):
            subprocess.run([built["artifact"]], check=True, timeout=10)
    workspace = client.call("open_workspace", {"snapshot_id": program["snapshot_id"]})
    failure = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "movable-errno-pointer", [
            {"op": "put_contract", "id": "plain", "rules": []},
            *export("invalid", "() -> I64 effects(suspends, movable)", """{
                unsafe { libc::errno_location(); }
                0i64
            }"""),
        ],
    ), succeeds=False)
    assert failure["code"] == "ValidationFailed" and "movable" in failure["message"], failure


def check_blocking_errno_access(client, root, builtin, libc):
    program = publish_package(client.call, "scoped_blocking_errno", {"builtin": builtin, "libc": libc}, [
        *export("worker", "(error: I32) -> I64", """{
            if libc::errno_get() != 0i32 { return -1i64; }
            libc::errno_set(error);
            if libc::errno_get() == error { 19i64 } else { -2i64 }
        }"""),
        *export("offload", "async () -> I64", """{
            libc::errno_set(87i32);
            let mut error = 91i32;
            while error < 100i32 {
                match builtin::task_offload_libc_i64(move || scoped_blocking_errno::worker(error)).await {
                    Some(receipt) if receipt.value == 19i64 && receipt.errno == error
                        && libc::errno_get() == 87i32 => {},
                    _ => return -3i64,
                }
                error = error + 1i32;
            }
            9i64
        }"""),
        *export("peer", "async () -> I64", "{ 17i64 }"),
        *export("main", "() -> ExitStatus", """{
            libc::errno_set(73i32);
            match builtin::task_run_pair_i64(scoped_blocking_errno::offload(), scoped_blocking_errno::peer()) {
                Some(pair) if pair.first == 9i64 && pair.second == 17i64
                    && libc::errno_get() == 73i32 => 0,
                _ => 1,
            }
        }"""),
    ])
    shim = root / "liberrno_legacy_trap.so"
    source = Path(__file__).with_name("fixtures") / "libc_errno_legacy_trap.c"
    with step("compiler", "cc legacy errno ABI trap"):
        subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-fPIC",
                        "-shared", source, "-o", shim], check=True, timeout=30)
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        with step("process", "run blocking errno receipt"):
            subprocess.run([built["artifact"]], check=True, timeout=10,
                           env={**os.environ, "LD_PRELOAD": str(shim)})

"""Prove the source selector and exercise its C ABI with live errno slots."""

import subprocess
from pathlib import Path

from libc_fixtures import export, publish_package
from mcp_e2e import apply_request, local, scope
from run_timing import step


POLICY = "errno_provenance"
SIGNATURE = "(task: CMutPtr<I32>, thread_slot: CMutPtr<I32>) -> CMutPtr<I32>"
PREDICATE = "first_pointer_origin(task, thread_slot)"
SELECT = "{ if !c_is_null(task) { task } else { thread_slot } }"


def publish_candidate(client, version, source):
    workspace = client.call("create_package", {"name": POLICY, "language_version": "2.5.8.1.1"})
    operations = [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "origin", "rules": [{"kind": "ensures", "predicate": PREDICATE}]},
        {"op": "put_function", "id": "slot", "signature": SIGNATURE, "canonical_body": source,
         "provided_contract": local("origin")},
        {"op": "put_interface", "id": "slot_interface", "name": "slot",
         "public_contract": local("origin")},
        {"op": "bind", "interface": local("slot_interface"), "implementation": local("slot"),
         "expected_implementation": None},
    ]
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, version, operations,
    ))
    return edited


def check_errno_provenance(client, root):
    edited = publish_candidate(client, "origin-proved", SELECT)
    verification = client.call("verify_workspace", scope(edited))
    report = verification["report"]["report"]
    assert report["status"] == "VERIFIED", verification
    checks = report["pointer_origin_checks"]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" for row in checks), checks
    snapshot = client.call("commit_workspace", scope(edited))
    consumer = publish_package(client.call, "errno_provenance_consumer", {POLICY: snapshot}, export(
        "select", SIGNATURE, "{ unsafe { errno_provenance::slot(task, thread_slot) } }",
        c_symbol="llmlang_c_select_errno",
    ))

    for optimize in (False, True):
        level = "-O2" if optimize else "-O0"
        built = client.call("build_package", {
            "snapshot_id": consumer["snapshot_id"], "target": "linux-x86_64",
            "artifact_kind": "c_shared", "optimize": optimize,
        })
        binary = root / f"errno-provenance{level}"
        source = Path(__file__).with_name("fixtures") / "errno_provenance.c"
        with step("compiler", f"cc errno provenance {level}"):
            subprocess.run([
                "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-pthread", level,
                "-include", built["header"], source, built["artifact"], "-o", binary,
            ], check=True, timeout=30)
        with step("process", f"run errno provenance {level}"):
            subprocess.run([binary], check=True, timeout=10)

    swapped = publish_candidate(
        client, "swapped-origins", "{ if c_is_null(task) { task } else { thread_slot } }",
    )
    rejected = client.call("commit_workspace", scope(swapped), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = rejected["verification"]["failures"]
    assert any(row["kind"] == "pointer-origin" and row["evidence"]["counterexample"] == {
        "null_parameters": [], "expected_origin": "task", "actual_origin": "thread_slot",
    } for row in failures), failures

    substituted = publish_candidate(
        client, "offset-origin", "{ unsafe { c_offset(task, 1) } }",
    )
    unsupported = client.call("verify_workspace", scope(substituted))["report"]
    assert not unsupported["ok"] and unsupported["report"]["status"] == "UNSUPPORTED", unsupported

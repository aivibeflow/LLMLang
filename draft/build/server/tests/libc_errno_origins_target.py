"""Verify the ordinary libc selector against the real hosted and FS slot providers."""

import subprocess
from pathlib import Path

from libc_errno_location import CONTRACT, LOCATION, slot_declarations, location_declarations
from libc_fixtures import export, publish_package
from mcp_e2e import apply_request, local, scope
from run_timing import step


def author_location(client, builtin, version, source):
    workspace = client.call("create_package", {"name": "libc", "language_version": "2.5.8.1.1"})
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": None},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
             "expected_version": None},
            *location_declarations(source),
        ],
    ))


def check_libc_errno_origins(client, root):
    builtin = publish_package(client.call, "builtin", {}, slot_declarations(local("plain")))
    edited = author_location(client, builtin, "errno-origins", LOCATION)
    verification = client.call("verify_workspace", scope(edited))
    report = verification["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED", verification
    checks = report["pointer_origin_checks"]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" and row["predicate"] == CONTRACT
               and len(row["primitive_assumptions"]) == 2 for row in checks), checks
    libc = client.call("commit_workspace", scope(edited))

    swapped = author_location(
        client, builtin, "errno-origins-swapped",
        LOCATION.replace("{ thread_slot } else { task }", "{ task } else { thread_slot }"),
    )
    failure = client.call("commit_workspace", scope(swapped), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    assert any(row["kind"] == "pointer-origin" for row in failure["verification"]["failures"]), failure

    source = Path(__file__).with_name("fixtures") / "libc_errno_origins.c"
    for optimize in (False, True):
        level = "-O2" if optimize else "-O0"
        built = client.call("build_package", {
            "snapshot_id": libc["snapshot_id"], "target": "linux-x86_64",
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
            unsafe {
                let slot = libc::errno_location();
                if c_is_null(slot) || *slot != 0i32 { return 1; }
                *slot = 43i32;
                if libc::errno_location() == slot && *slot == 43i32 { 0 } else { 2 }
            }
        }""",
    ))
    built = client.call("build_package", {
        "snapshot_id": independent["snapshot_id"], "target": "linux-x86_64",
    })
    program_headers = subprocess.check_output(["readelf", "--program-headers", built["artifact"]], text=True)
    assert "INTERP" not in program_headers, program_headers
    with step("process", "run independent errno origins"):
        subprocess.run([built["artifact"]], check=True, timeout=10)

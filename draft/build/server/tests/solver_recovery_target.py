"""Exercise floating-point deadlines, solver identity, and local receipts."""

import os
from pathlib import Path
import shlex
import shutil
import subprocess
from unittest.mock import patch

from mcp_e2e import apply_request, local, scope, server
import run_timing


def author(client):
    workspace = client.call("create_package", {"name": "timeout_resume", "language_version": "1.5.7.0.0"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "exact", "rules": [
            {"kind": "ensures", "predicate": "bits(result) == bits(value)"},
        ]},
        {"op": "put_function", "id": "identity", "signature": "(value: F32) -> F32",
         "canonical_body": "{ value }", "provided_contract": local("exact")},
        {"op": "put_interface", "id": "api", "name": "identity", "public_contract": local("exact")},
        {"op": "bind", "interface": local("api"), "implementation": local("identity"),
         "expected_implementation": None},
    ]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "init", operations))
    return scope(workspace, edited["revision"])


def verify(client, request):
    verification = client.call("verify_workspace", request)["report"]
    report = verification["report"]
    assert verification["ok"] == (report["status"] == "VERIFIED"), verification
    checks = {row["kind"]: row for row in report["floating_checks"]}
    assert checks.keys() == {"body_conformance", "public_refinement"}, report
    return report["status"], checks["body_conformance"], checks["public_refinement"]


def check_recovery(executable, root, proxy, real_z3, scenario):
    root.mkdir()
    selected_z3 = root / "z3"
    shutil.copy2(proxy, selected_z3)
    replacement = root / "replacement"
    replace_solver = scenario == "changed-solver"
    unidentifiable = scenario == "unfingerprintable-solver"
    if replace_solver:
        # Keep the version response and change the executable fingerprint.
        replacement.write_text(f'#!/bin/sh\nexec {shlex.quote(str(real_z3))} "$@"\n', encoding="utf-8")
        replacement.chmod(0o700)
    state = root / "state"
    environment = {
        "Z3": str(selected_z3),
        "LLMLANG_TEST_REAL_Z3": str(real_z3),
        "LLMLANG_TEST_STALLED": str(root / "stalled"),
        "LLMLANG_TEST_Z3_REPLACEMENT": str(replacement) if replace_solver else "",
        "LLMLANG_TEST_UNFINGERPRINTABLE": str(root) if unidentifiable else "",
    }
    resume = scenario == "stable-solver"
    with patch.dict(os.environ, environment), server(executable, state, root / "unavailable-python") as client:
        request = author(client)
        status, body, refinement = verify(client, request)
        assert status == body["status"] == "UNKNOWN", (status, body)
        assert (root / "stalled").is_file(), root
        receipts = list((state / "proof-cache").glob("*"))
        assert len(receipts) == int(resume), receipts
        if resume:
            assert refinement["status"] == "VERIFIED", refinement
        else:
            assert refinement["status"] == "UNKNOWN", refinement
            diagnostic = ("Z3 toolchain changed during verification" if replace_solver else
                          "could not confirm Z3 toolchain identity after timeout")
            assert refinement["diagnostic"] == diagnostic, refinement
        if unidentifiable:
            maps = root / "unlinked-maps"
            assert len(maps.read_text().splitlines()) == 1, maps
        status, body, refinement = verify(client, request)
        assert status == body["status"] == refinement["status"] == "VERIFIED", (status, body, refinement)
        assert "reused" not in body, body
        assert refinement.get("reused", False) == resume, refinement
        if unidentifiable:
            assert len(maps.read_text().splitlines()) == 2, maps
            assert not list((state / "proof-cache").glob("*")), state


def check_floating_solver_recovery(executable, root):
    root = root / "floating-solver-recovery"
    root.mkdir()
    real_z3 = shutil.which(os.environ.get("Z3", "z3"))
    assert real_z3 is not None, "Z3 is required for floating verification"
    proxy = root / "stalled-z3"
    source = Path(__file__).parent / "fixtures" / "stalled_z3.rs"
    with run_timing.step("compiler", "build stalled Z3 proxy"):
        subprocess.run(["rustc", "--edition=2021", source, "-o", proxy], check=True, timeout=30)
    for name in ("stable-solver", "changed-solver", "unfingerprintable-solver"):
        with run_timing.step("scenario", name):
            check_recovery(executable, root / name, proxy, Path(real_z3).resolve(), name)

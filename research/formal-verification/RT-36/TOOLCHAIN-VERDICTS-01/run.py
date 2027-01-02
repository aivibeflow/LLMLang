"""Compare exact provider conformance, public refinement and distinct Toolchain failure states."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import shutil
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from mcp_e2e import DRAFT, apply_request, contract, constant, create, first_operations, implementation, local, scope, server, shutdown_suite_daemons
import solver_recovery_target as recovery

ONE = "bits(value) == 0x3ff0000000000000"
TWO = "bits(value) == 0x4000000000000000"
DOMAIN = f"({ONE}) or ({TWO})"
EXACT = "exact(result, value)"
FINITE = "is_finite(result)"


def identity(path):
    """Hash a pinned fixture or executable."""
    return sha256(path.read_bytes()).hexdigest()


def fixture(client, name, body, provider_domain, provider_guarantee, public_guarantee):
    """Bind one F64 provider under separate provided and public contracts."""
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})

    def rules(domain, guarantee):
        return [{"kind": "requires", "predicate": domain}, {"kind": "ensures", "predicate": guarantee}]

    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"], "bind", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "provided", "rules": rules(provider_domain, provider_guarantee)},
        {"op": "put_contract", "id": "public", "rules": rules(DOMAIN, public_guarantee)},
        {"op": "put_function", "id": "provider", "signature": "(value: F64) -> F64", "canonical_body": body,
         "provided_contract": local("provided"), "arch": "x86_64"},
        {"op": "put_interface", "id": "api", "name": f"{name}.api", "public_contract": local("public")},
        {"op": "bind", "interface": local("api"), "implementation": local("provider"), "arch": "x86_64",
         "expected_implementation": None},
    ]))
    return applied


def matrix(client):
    """Use a two-value public domain to isolate conformance and both refinement directions."""
    cases = (
        ("identical", "{ value }", DOMAIN, EXACT, EXACT, ("VERIFIED", "VERIFIED")),
        ("stronger_guarantee", "{ value }", DOMAIN, EXACT, FINITE, ("VERIFIED", "VERIFIED")),
        ("stronger_precondition", "{ value }", ONE, EXACT, EXACT, ("VERIFIED", "REJECTED")),
        ("weaker_guarantee", "{ value }", DOMAIN, FINITE, EXACT, ("VERIFIED", "REJECTED")),
        ("wrong_body", "{ 1.0f64 }", DOMAIN, EXACT, EXACT, ("REJECTED", "VERIFIED")),
    )
    records = {}
    for name, body, pre, post, public, oracle in cases:
        edit = fixture(client, name, body, pre, post, public)
        result = client.call("verify_workspace", scope(edit))
        report = result["report"]
        checks = {row["kind"]: row for row in report["report"]["floating_checks"]}
        statuses = tuple(checks[kind]["status"] for kind in ("body_conformance", "public_refinement"))
        assert statuses == oracle, (name, checks)
        assert report["ok"] == all(status == "VERIFIED" for status in oracle), report
        for kind in ("body_conformance", "public_refinement"):
            assert checks[kind]["implementation_hash"] == edit["identities"]["provider"], checks
        keys = edit["identities"]
        assert checks["body_conformance"]["contract_hash"] == keys["provided"], checks
        assert checks["public_refinement"]["contract_hash"] == keys["public"], checks
        assert checks["public_refinement"]["interface_hash"] == keys["api"], checks
        assert checks["public_refinement"]["provided_contract_hash"] == keys["provided"], checks
        change = client.call("commit_workspace", scope(edit), succeeds=report["ok"])
        record = {"identities": edit["identities"], "verify_status": report["report"]["status"], "checks": checks}
        if report["ok"]:
            path = Path(change["package_path"])
            attempts = json.loads((path / "verification_runs.json").read_text())
            obligations = json.loads((path / "verification_obligations.json").read_text())
            by_id = {row["obligationHash"]: row for row in obligations}
            selected = [row for row in attempts if row["status"] == "VERIFIED"]
            assert len(selected) == 4 and all(row["obligationHash"] in by_id for row in selected)
            bindings = json.loads((path / "bindings.json").read_text())
            binding, = (row for row in bindings if row["interfaceHash"] == keys["api"])
            assert binding["implHash"] == keys["provider"] and binding["arch"] == "x86_64", binding
            manifest = json.loads((path / "manifest.json").read_text())
            assert manifest["language_version"] == "2.5.8.1.1", manifest
            runs = [{"obligation": by_id[row["obligationHash"]], "toolchain_digest": row["toolchainDigest"]}
                    for row in selected]
            assert {row["obligation"]["kind"] for row in runs} == set(checks)
            assert all(row["obligation"]["callerImplHash"] == keys["provider"] for row in runs)
            record.update(commit="published", run_bindings=sorted(runs, key=lambda row: json.dumps(row, sort_keys=True)),
                          binding=binding, manifest=manifest)
        else:
            assert change["code"] == "VerificationFailed", change
            record["commit"] = change["code"]
        records[name] = record
    return records


def alternative_states(client):
    """Check source-confirmed refutation, unsupported proof and assumed native boundaries."""
    work = create(client, "scalar_counterexample")
    edit = client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "body",
                       first_operations(result=41, promised=42)))
    refused = client.call("commit_workspace", scope(edit), succeeds=False)
    report = refused["verification"]["report"]["report"]
    witnesses = [entry for row in report["checks"] for entry in row.get("body_counterexamples", [])
                 if entry["status"] == "confirmed-source"]
    assert refused["code"] == "VerificationFailed" and report["status"] == "REJECTED" and witnesses, refused
    assert any(entry["observed_outcome"]["value"] == 41 for entry in witnesses), witnesses

    imported = client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    report = client.call("verify_workspace", scope(workspace))["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED" and not report["checks"], report
    boundaries = report["primitive_boundaries"]
    assert boundaries and all(row["status"] == "ASSUMED" for row in boundaries)
    trap = next(row for row in boundaries if row["primitive"] == "builtin__trap")
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"], "unsupported", [
        {"op": "set_version", "version": "verdict-replay", "expected_version": workspace["version"]},
        contract("scalar_goal", 42),
        implementation("scalar", constant(42), local("scalar_goal")),
        {"op": "put_function", "id": "modified_trap", "signature": "() -> Never",
         "canonical_body": "{\n // Wrapper with no exact reviewed premise.\n builtin__trap()\n}",
         "provided_contract": trap["contract_hash"]},
    ]))
    refused = client.call("commit_workspace", scope(edited), succeeds=False)
    rejected = refused["verification"]["report"]["report"]
    assert refused["code"] == "VerificationFailed" and rejected["status"] == "UNSUPPORTED", rejected
    assert len(rejected["checks"]) == 1 and rejected["checks"][0]["body"] == "verified", rejected
    return {
        "source_confirmed": {"result": 41, "status": "REJECTED", "count": len(witnesses)},
        "native_assumptions": {"status": report["status"], "count": len(boundaries),
                               "scoped_subject": trap["implementation_hash"],
                               "assumption": trap["primitive_contract_hash"], "target": trap["target"]},
        "unsupported": {"status": rejected["status"], "checked_scalar_body": rejected["checks"][0]["body"],
                        "unsupported_subject": edited["identities"]["modified_trap"], "commit": refused["code"]},
    }


def solver_states(binary, scratch):
    """Capture actual synthetic deadline recovery and a separate tool launch error."""
    with patch.dict(os.environ, {"Z3": str(scratch / "missing-z3")}), server(binary, scratch / "missing") as client:
        request = recovery.author(client)
        outcome = client.call("verify_workspace", request, succeeds=False)
        assert outcome["code"] == "ToolError" and "Z3 is required" in outcome["message"], outcome
        tool_error = {"code": outcome["code"], "cause": "absent configured Z3 executable"}
    traces = {}
    verify = recovery.verify

    def observed(client, request):
        status, body, refinement = verify(client, request)
        name = Path(os.environ["LLMLANG_TEST_STALLED"]).parent.name
        traces.setdefault(name, []).append({
            "status": status, "body": {key: body[key] for key in ("status", "diagnostic", "reused") if key in body},
            "refinement": {key: refinement[key] for key in ("status", "diagnostic", "reused") if key in refinement},
        })
        return status, body, refinement

    with patch.object(recovery, "verify", observed):
        recovery.check_floating_solver_recovery(binary, scratch)
    return {"missing_executable": tool_error, "deadline_and_retry": traces}


def main():
    """Run the exact MCP probes and write categorical observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-verdict-boundary-") as temporary:
        scratch = Path(temporary)
        try:
            with server(args.server, scratch / "matrix") as client:
                refined = matrix(client)
                states = alternative_states(client)
            shutdown_suite_daemons()
            states.update(solver_states(args.server, scratch))
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "python": platform.python_version(),
        "binary_sha256": {name: identity(path) for name, path in (
            ("server", args.server), ("z3", Path(os.environ["Z3"])), ("boogie", Path(os.environ["BOOGIE"])),
            ("rustc", Path(shutil.which("rustc")).resolve()),
        )},
        "source_sha256": {str(path.relative_to(ROOT)): identity(path) for path in (
            Path(__file__), TESTS / "solver_recovery_target.py", TESTS / "fixtures/stalled_z3.rs",
            TESTS / "mcp_e2e.py", DRAFT / "src/server/primitive_contracts.json",
        )},
        "refinement": refined, "states": states,
    }, indent=2))


if __name__ == "__main__":
    main()

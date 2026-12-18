"""Exercise a clean checkout's real diagnostics and an isolated release rollback."""

import argparse
import ctypes
import hashlib
import json
from pathlib import Path
import platform
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASELINE = "fdf47ad8a698af20c11f6d75985d2b29e3d74c6a"
TARGET = "linux-x86_64"
EXPECTED = 42


def sha(path):
    """Return an exact local file digest."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def native(library):
    """Execute the selected artifact through its declared scalar C export."""
    loaded = ctypes.CDLL(str(library))
    entry = loaded.llmlang_c_fixture_answer
    entry.argtypes = ()
    entry.restype = ctypes.c_int64
    return entry()


def workflow(api, server_path, scratch):
    """Follow the documented scalar path with one seeded incorrect first edit."""
    steps = []
    with api.server(server_path, scratch / "author", state_store="sqlite") as client:
        def call(name, request, expected="ok"):
            result = client.call(name, request, succeeds=expected == "ok")
            if expected != "ok":
                assert result["code"] == expected, result
            steps.append({"operation": name, "status": expected})
            return result

        first_edit = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "goal", "rules": [{"kind": "ensures", "predicate": "result == 42"}]},
            {"op": "put_function", "id": "answer", "signature": "() -> I64",
             "canonical_body": "{ return 41; }", "provided_contract": api.local("goal")},
            {"op": "put_interface", "id": "public", "name": "answer.answer", "public_contract": api.local("goal")},
            {"op": "bind", "interface": api.local("public"), "implementation": api.local("answer"),
             "expected_implementation": None},
            {"op": "put_export", "interface": api.local("public"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_fixture_answer"}},
        ]
        legacy = call("create_package", {"name": "legacy_answer", "language_version": "0.1.0.0.0"})
        refused = call("apply_change_set", api.apply_request(
            legacy["workspace_id"], legacy["revision"], "check-native-edition", first_edit
        ), expected="ValidationFailed")
        assert "C exports require an edition with native C ABI declarations" in refused["message"]
        initial = call("create_package", {"name": "answer", "language_version": "2.5.8.1.1"})
        workspace = initial["workspace_id"]
        edited = call("apply_change_set", api.apply_request(workspace, initial["revision"], "first-edit", first_edit))
        rejected = call("verify_workspace", api.scope(edited))["report"]
        assert not rejected["ok"] and rejected["report"]["status"] == "REJECTED"
        steps[-1]["status"] = "REJECTED"
        witness, = [witness for row in rejected["report"]["checks"]
                    for witness in row.get("body_counterexamples", [])]
        assert witness["status"] == "confirmed-source" and witness["observed_outcome"]["value"] == 41
        call("commit_workspace", api.scope(edited), expected="VerificationFailed")
        identities = edited["identities"]
        old = identities["answer"]
        uri = f"llmlang://workspace/{workspace}/object/functions/{old}"
        object_before = api.read_object(client, uri)
        steps.append({"operation": "read_function_review_subject", "status": "ok"})
        repaired = call("apply_change_set", api.apply_request(workspace, edited["revision"], "repair", [
            {"op": "put_function", "id": "answer", "signature": "() -> I64", "canonical_body": "{ return 42; }",
             "provided_contract": identities["goal"], "previous": old, "expected_hash": object_before["content_hash"]},
            {"op": "bind", "interface": identities["public"], "implementation": api.local("answer"),
             "expected_implementation": old},
            {"op": "remove_object", "table": "functions", "identity": old,
             "expected_hash": object_before["content_hash"]},
        ]))
        verified = call("verify_workspace", api.scope(repaired))["report"]
        assert verified["ok"] and verified["report"]["status"] == "VERIFIED", verified
        steps[-1]["status"] = "VERIFIED"
        package = call("commit_workspace", api.scope(repaired))

    with api.server(server_path, scratch / "reviewer", state_store="sqlite") as client:
        imported = client.call("import_package", {"path": package["package_path"]})
        assert imported["snapshot_id"] == package["snapshot_id"]
        steps.append({"operation": "reviewer_import_package", "status": "ok"})
        built = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": TARGET,
                                             "artifact_kind": "c_shared", "optimize": False})
        steps.append({"operation": "reviewer_build_package", "status": "ok"})
        artifact = Path(built["artifact"])
        assert native(artifact) == EXPECTED
        steps.append({"operation": "independent_native_observation", "status": "equals-42"})
    return artifact, package["snapshot_id"], steps, {"status": witness["status"],
                                                    "observed": witness["observed_outcome"]["value"]}


def stage(database, record, expected, health):
    """Change one active test route only under independently checked evidence."""
    with sqlite3.connect(database, isolation_level=None) as db:
        db.execute("BEGIN IMMEDIATE")
        current = db.execute("SELECT route FROM active_route").fetchone()[0]
        if current != expected or record["subject"] != record["verified_subject"] or not health:
            db.execute("ROLLBACK")
            return "refused"
        db.execute("UPDATE active_route SET route=?", (record["route"],))
        db.execute("COMMIT")
        return "selected"


def rollout(scratch, artifact):
    """Switch one disposable route, observe it and roll back after a seeded failed health check."""
    database = scratch / "test-rollout.sqlite"
    with sqlite3.connect(database) as db:
        db.execute("CREATE TABLE active_route(route TEXT NOT NULL)")
        db.execute("INSERT INTO active_route VALUES ('baseline')")
    artifact_hash = sha(artifact)
    candidate = {"route": "canary", "subject": artifact_hash, "verified_subject": artifact_hash}
    mismatch = candidate | {"verified_subject": hashlib.sha256(b"different candidate").hexdigest()}
    assert stage(database, mismatch, "baseline", True) == "refused"
    assert stage(database, candidate, "baseline", False) == "refused"
    assert stage(database, candidate, "baseline", native(artifact) == EXPECTED) == "selected"
    assert stage(database, candidate, "baseline", True) == "refused"
    with sqlite3.connect(database) as db:
        assert db.execute("SELECT route FROM active_route").fetchone() == ("canary",)
    # The fixture injects a failed health reading after the initial positive probe.
    observed_health_result = 41
    baseline = {"route": "baseline", "subject": "local-reference", "verified_subject": "local-reference"}
    assert stage(database, baseline, "canary", observed_health_result != EXPECTED) == "selected"
    with sqlite3.connect(database) as db:
        assert db.execute("SELECT route FROM active_route").fetchone() == ("baseline",)
    return {"wrong_candidate_evidence": "refused", "failed_preflight": "refused",
            "matched_canary": "selected", "stale_activation": "refused",
            "seeded_unhealthy_value": observed_health_result, "reopened_route": "baseline"}


def main():
    """Verify the clean source revision and run the actual Toolchain setup path."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()

    def git(*git_args):
        return subprocess.check_output(["git", "-C", args.checkout, *git_args], text=True).strip()

    assert git("rev-parse", "HEAD") == BASELINE and not git("status", "--porcelain")
    sys.path.insert(0, str(args.checkout / "draft/build/server/tests"))
    import mcp_e2e as api
    with TemporaryDirectory(prefix="llmlang-clean-workflow-") as directory:
        scratch = Path(directory)
        try:
            library, snapshot, steps, witness = workflow(api, args.server, scratch)
            result = rollout(scratch, library)
        finally:
            api.shutdown_suite_daemons()
    print(json.dumps({
        "checkout": BASELINE, "checkout_clean": True, "python": platform.python_version(), "target": TARGET,
        "runner_sha256": sha(Path(__file__)), "server_sha256": sha(args.server),
        "snapshot": snapshot, "operations": steps, "verification_witness": witness,
        "rollout": result,
    }, indent=2))


if __name__ == "__main__":
    main()

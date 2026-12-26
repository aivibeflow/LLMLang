"""Compare cold scalar package journal replay with a bounded detached proof replay."""

import argparse
from collections import Counter
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "a2f2a6d567ba18ade2c03d9d549c0f711c1d04f9"
MATRIX = HERE.parent / "VCG-MANDATORY-SCALAR-CALL-01"
MANAGED = ("boogie", "dotnet", "java", "why3")
SCOPE = "closed-scalar-call/1; linux-x86_64; detached Lean replay"


def digest(data):
    """Record identity for source and evidence bytes."""
    return sha256(data).hexdigest()


def file_hash(path):
    """Hash one selected executable or captured artifact without copying it."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def canonical(item):
    """Serialize this experiment's exact case comparison projection."""
    return json.dumps(item, sort_keys=True, separators=(",", ":")).encode()


def exact(path):
    """Check a local public research or maintained source file against the fixed revision."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert path.read_bytes() == blob, path
    return digest(blob)


def persisted(state, workspace, snapshot=None):
    """Read draft state and the separately retained package snapshot."""
    saved = json.loads((state / "state.json").read_text())
    draft = saved["workspaces"][workspace["workspace_id"]]["program"]
    return draft, saved["snapshots"].get(snapshot)


def runs(program):
    """Read the exact history map outside the API result projection."""
    return program["tables"]["verification_runs"]


def event_counts(path):
    """Count legacy proof batches and generated function chunks without wall-clock data."""
    events = [json.loads(line) for line in path.read_text().splitlines()]
    return {
        "function_generation": sum(row["category"] == "generator" and row["step"] == "Boogie function obligations"
                                   for row in events),
        "proof_batches": sum(row["category"] == "solver" and row["step"] == "Boogie and Z3" for row in events),
    }


def disposition(api_reply):
    """Keep the report's original verdict and the distinct reuse counters."""
    report = api_reply["report"]["report"]
    cache = api_reply["cache_stats"]
    return {
        "status": report["status"], "boogie_source_sha256": report.get("boogie_source_sha256"),
        "reused_procedures": report.get("reused_obligations", 0),
        "verdict_cache": cache["verdicts"],
        "history_reuse": {name: cache["verification_runs"][name] for name in (
            "package_rows", "local_rows", "certificates_rechecked", "solver_checks_avoided",
        )},
    }


def origins(tools, scratch, api):
    """Publish the mandatory baseline with an ordinary preview and commit."""
    state, journal = scratch / "origin", scratch / "origin-timing.jsonl"
    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(journal)), api["server"](
        tools.server, state, state_store="json",
    ) as client:
        workspace = client.call("create_package", {"name": "baseline", "language_version": api["MAIN_EDITION"]})
        edited = client.call("apply_change_set", api["apply_request"](
            workspace["workspace_id"], 0, "origin", api["first_operations"](),
        ))
        request = api["scope"](edited)
        observed = disposition(client.call("verify_workspace", request))
        assert observed["status"] == "VERIFIED"
        committed = client.call("commit_workspace", request)
        package = Path(committed["package_path"])
        draft, snapshot = persisted(state, workspace, committed["snapshot_id"])
        assert runs(draft) == runs(snapshot)
        exported = json.loads((package / "verification_runs.json").read_text())
        assert {row["runId"] for row in exported} == runs(snapshot).keys()
        assert len(exported) == 8 and all(row["status"] == "VERIFIED" and "certificate" not in row for row in exported)
        values, _ = api["decode"](snapshot)
    api["shutdown_suite_daemons"]()
    events = event_counts(journal)
    assert events == {"function_generation": 2, "proof_batches": 1}
    obligations = snapshot["tables"]["verification_obligations"]
    kinds = Counter(obligations[row["obligation_hash"]]["kind"] for row in runs(snapshot).values())
    return package, committed["snapshot_id"], runs(snapshot), observed, kinds, values


def managed_import(tools, scratch, api, origin):
    """Observe cold regeneration, warm verification and distinct newly persisted attempts."""
    package, snapshot_id, archived_rows, observed, _, origin_values = origin
    state, journal = scratch / "managed", scratch / "managed-timing.jsonl"
    stages = {}
    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(journal)), api["server"](
        tools.server, state, state_store="json",
    ) as client:
        imported = client.call("import_package", {"path": str(package)})
        assert imported["snapshot_id"] == snapshot_id and imported["verification_status"] == "unchecked"
        workspace = client.call("open_workspace", {"snapshot_id": snapshot_id})
        virgin, snapshot = persisted(state, workspace, snapshot_id)
        assert runs(virgin) == runs(snapshot) == archived_rows
        assert not (state / "proof-cache").exists() and not (state / "run-provenance").exists()
        values, subject = api["decode"](virgin)
        assert values == origin_values
        before = archived_rows
        for name, hits, misses, reused in (("cold", 0, 2, 0), ("warm", 2, 0, 4)):
            reply = client.call("verify_workspace", api["scope"](workspace))
            status = disposition(reply)
            draft, snapshot = persisted(state, workspace, snapshot_id)
            current = runs(draft)
            added = current.keys() - before.keys()
            assert set(reply["run_ids"]) == added and len(added) == 4
            assert all(current[key]["status"] == "VERIFIED" and "certificate" not in current[key] for key in added)
            assert before.items() <= current.items() and runs(snapshot) == archived_rows
            assert status == {
                "status": "VERIFIED", "boogie_source_sha256": observed["boogie_source_sha256"],
                "reused_procedures": reused, "verdict_cache": {"hits": hits, "misses": misses},
                "history_reuse": dict.fromkeys(("package_rows", "local_rows", "certificates_rechecked",
                                               "solver_checks_avoided"), 0),
            }
            counts = event_counts(journal)
            assert counts == {"function_generation": 2, "proof_batches": 1}
            stages[name] = status | {"new_draft_runs": len(added), "total_draft_runs": len(current),
                                     "unchanged_imported_archive_runs": len(archived_rows), "cumulative_events": counts}
            before = current
        evidence = {"import_status": imported["verification_status"], "stages": stages}
    api["shutdown_suite_daemons"]()
    return evidence, values, subject


def no_managed_import(tools, scratch, api, origin):
    """Check that a positive imported journal cannot replace an unavailable legacy verifier."""
    package, snapshot_id, archived_rows, _, _, _ = origin
    discover = scratch / "native-path"
    discover.mkdir()
    discover.joinpath("git").symlink_to(shutil.which("git"))
    env = {"PATH": str(discover), "LC_ALL": "C", "Z3": str(tools.z3),
           "LD_LIBRARY_PATH": os.environ.get("LD_LIBRARY_PATH", "")}
    state = scratch / "native-discovery"
    with patch.dict(os.environ, env, clear=True), api["server"](tools.server, state, state_store="json") as client:
        assert all(shutil.which(tool) is None for tool in MANAGED)
        imported = client.call("import_package", {"path": str(package)})
        assert imported["snapshot_id"] == snapshot_id and imported["verification_status"] == "unchecked"
        workspace = client.call("open_workspace", {"snapshot_id": snapshot_id})
        assert not (state / "proof-cache").exists()
        reply = client.call("commit_workspace", api["scope"](workspace), succeeds=False)
        assert reply["code"] == "VerificationFailed" and "snapshot_id" not in reply
        assert not (state / "packages/baseline/1.0.0").exists()
        status = disposition(reply["verification"])
        report = reply["verification"]["report"]["report"]
        assert status["status"] == "ERROR" and "Boogie was not found" in report["diagnostic"]
        assert status["history_reuse"]["package_rows"] == 0
        _, snapshot = persisted(state, workspace, snapshot_id)
        assert runs(snapshot) == archived_rows
        result = {"error": reply["code"], "status": status, "package_written": False,
                  "diagnostic": report["diagnostic"], "discovery": ["git"]}
    api["shutdown_suite_daemons"]()
    return result


def bound_identity(subject):
    """Bind the archived comparison to exact source, edition, selected binding and role scopes."""
    return digest(canonical([SCOPE, subject]))


def proof_run(tools, root, name, source):
    """Check the artifact and its independently reconstructed goal with no host tools discovered."""
    file = root / f"{name}.lean"
    file.write_text(source)
    result = subprocess.run([tools.lean, file], cwd=root, env={"PATH": str(root / "empty"), "LC_ALL": "C"},
                            capture_output=True, text=True, timeout=30)
    assert not result.stderr
    return result.returncode, result.stdout


def detached(tools, scratch, api, prior, values, subject):
    """Reconstruct the import scope and distinguish absent, exact and stale detached proof artifacts."""
    root = scratch / "lean"
    root.mkdir()
    (root / "empty").mkdir()
    baseline = prior["cases"]["baseline"]
    assert subject == baseline["subject"] and list(values) == baseline["decoded_values"]
    exact_key = bound_identity(subject)
    fresh = api["checked_lean"](tools, root, {"baseline": {
        "decoded_values": list(values), "native_role_dispositions": api["judge"](values), "package_published": True,
    }})
    archive = prior["detached_lean"]["compiled_instance_source"]
    name = "MandatoryScalarCall.baseline_end_to_end"
    claim = f"MandatoryScalarCall.guarantee {values[-1]} (MandatoryScalarCall.forwardValue {values[0]} 0) 0"
    confirm = f"example : {claim} := {name}\n"
    code, output = proof_run(tools, root, "Exact", archive + confirm)
    assert code == 0 and "sorryAx" not in output and "error:" not in output
    foreign = prior["cases"]["public_guarantee"]
    assert foreign["subject"]["caller"] == subject["caller"] and foreign["subject"]["provider"] == subject["provider"]
    assert bound_identity(foreign["subject"]) != exact_key
    wrong = f"example : MandatoryScalarCall.guarantee {foreign['decoded_values'][-1]} (MandatoryScalarCall.forwardValue {values[0]} 0) 0 := {name}\n"
    code, output = proof_run(tools, root, "ChangedGuarantee", archive + wrong)
    assert code != 0 and "Type mismatch" in output and "guarantee 41" in output and "guarantee 42" in output, output
    other = prior["cases"]["other_edition"]
    assert other["decoded_values"] == list(values) and other["subject"]["manifest"]["language_version"] != subject["manifest"]["language_version"]
    assert bound_identity(other["subject"]) != exact_key
    return {
        "journal_only": {"reusable_certificate": False, "fresh_lean_instances": fresh["instance_count"],
                         "fresh_lean_instance_source_sha256": digest(fresh["compiled_instance_source"].encode()),
                         "fresh_axiom_reports": fresh["axiom_reports"]},
        "exact_artifact": {"scope_sha256": exact_key, "archived_proof_source_sha256": digest(archive.encode()),
                           "checked_goal": confirm, "kernel_exit": 0, "managed_discovery": "empty PATH"},
        "changed_public_guarantee": {"scope_sha256": bound_identity(foreign["subject"]),
                                     "consumer_goal": wrong, "scope_equal": False, "kernel_type_mismatch": True},
        "changed_edition": {"scope_sha256": bound_identity(other["subject"]), "scope_equal": False,
                            "mathematical_goal_equal": True, "kernel_check_under_changed_scope": "not invoked"},
    }


def main():
    """Verify the complete bounded cold-import and detached comparison."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3", "lean", "output"):
        parser.add_argument(f"--{name}", type=lambda path: Path(path).resolve(), required=True)
    tools = parser.parse_args()
    sources = {str(path.relative_to(ROOT)): exact(path) for path in (
        MATRIX / "check.py", MATRIX / "ClosedCall.lean", MATRIX / "evidence.json",
        ROOT / "draft/build/server/tests/verification_reuse_target.py", ROOT / "draft/build/server/tests/mcp_e2e.py",
    )}
    api = runpy.run_path(str(MATRIX / "check.py"))
    prior = json.loads((MATRIX / "evidence.json").read_text())
    hashes = {name: file_hash(getattr(tools, name)) for name in ("server", "boogie", "z3", "lean")}
    assert hashes == prior["tools_sha256"]
    with TemporaryDirectory(prefix="scalar-import-") as temporary:
        scratch = Path(temporary)
        try:
            with patch.dict(os.environ, BOOGIE=str(tools.boogie), Z3=str(tools.z3)):
                origin = origins(tools, scratch, api)
                legacy, values, subject = managed_import(tools, scratch, api, origin)
            assert origin[3]["boogie_source_sha256"] == prior["cases"]["baseline"]["boogie_sha256"]
            refused = no_managed_import(tools, scratch, api, origin)
            checked = detached(tools, scratch, api, prior, values, subject)
        finally:
            api["shutdown_suite_daemons"]()
    payload = {
        "source_revision": PIN, "source_sha256": sources, "tools_sha256": hashes,
        "exported_solver_only_rows": {"count": len(origin[2]), "obligation_kinds": origin[4]},
        "exact_subject": subject, "legacy_managed_replay": legacy, "legacy_unavailable_commit": refused,
        "detached_replay": checked,
    }
    tools.output.write_text(json.dumps(payload, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()

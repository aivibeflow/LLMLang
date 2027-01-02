"""Replay a checked state obligation and its solver-only fallback at publication."""

import argparse
from base64 import b64decode
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "f7848a551848d90c0a0545075fd34c8a88347fbc"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
TESTS = "draft/build/server/tests"
PROXY = f"{TESTS}/fixtures/stalled_z3.rs"
ARCHIVE = HERE.parent / "../RT-36/TOOLCHAIN-VERDICTS-01/evidence.json"
FORMAT = "alethe/carcara-qf-lia-v1"
NAME = "certificate_deadline"
MAXIMUM = 2**64 - 1
TARGET_ASSERTION = "(assert (not (>= arg_0 0)))"
MODES = {
    "checked_with_held_fallback": ("checked", "available", True, "1", "VERIFIED"),
    "checked_missing_checker": ("checked", "missing", True, "1", "UNKNOWN"),
    "checked_refusing_checker": ("checked", "refuse", True, "1", "UNKNOWN"),
    "checked_changed_binding_version": ("checked", "available", True, "2", "UNKNOWN"),
    "solver_only_with_held_fallback": ("solver_only", "available", True, "1", "UNKNOWN"),
    "solver_only_with_live_fallback": ("solver_only", "available", False, "2", "VERIFIED"),
    "solver_only_same_binding_version": ("solver_only", "available", False, "1", "CONFLICT"),
}

sys.path.insert(0, str(ROOT / TESTS))
from mcp_e2e import apply_request, published_verification_runs, scope, server, stop_suite_daemon
from verification_certificate_target import author, check


def digest(data):
    """Hash the exact recorded bytes."""
    return sha256(data).hexdigest()


def file_hash(path):
    """Hash the selected tool or fixture without loading a large binary."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def git(*arguments):
    """Read immutable source without checking out a second tree."""
    return subprocess.check_output(["git", *arguments], cwd=ROOT)


def pinned(name):
    """Bind one maintained test input to its actual Git blob."""
    path = ROOT / name
    assert path.read_bytes() == git("show", f"{PIN}:{name}"), name
    return file_hash(path)


def build_proxy(root):
    """Select only the known invariant query in the maintained deadline fixture."""
    source = (ROOT / PROXY).read_text()
    old = '    for line in io::stdin().lock().lines() {\n        let line = line?;\n        if line == "(check-sat)" {\n'
    new = (
        '    let mut trace = OpenOptions::new().create(true).append(true)\n'
        '        .open(env::var_os("LLMLANG_CERT_DEADLINE_TRACE").expect("trace path"))?;\n'
        '    let stall = env::var_os("LLMLANG_CERT_DEADLINE_STALL").is_some_and(|value| value == "1");\n'
        '    let mut candidate = false;\n'
        '    for line in io::stdin().lock().lines() {\n'
        '        let line = line?;\n'
        '        writeln!(trace, "{line}")?;\n'
        '        if line == "(reset)" { candidate = false; }\n'
        f'        if line == "{TARGET_ASSERTION}" {{ candidate = true; }}\n'
        '        if line == "(check-sat)" && stall && candidate {\n'
    )
    assert source.count(old) == 1
    instrumented = root / "stalled.rs"
    instrumented.write_text(source.replace(old, new))
    output = root / "stalled-z3"
    subprocess.run(["rustc", "--edition=2021", "-C", "strip=symbols", "--remap-path-prefix",
                    f"{root}=/state-certificate-deadline", instrumented, "-o", output], check=True, timeout=30)
    return output, file_hash(instrumented)


def solver_environment(root, proxy, z3, stall):
    """Hold the selected response or forward all traffic to the real Z3 process."""
    return {
        "Z3": str(proxy), "LLMLANG_TEST_REAL_Z3": str(z3),
        "LLMLANG_TEST_STALLED": str(root / "stalled"),
        "LLMLANG_TEST_Z3_REPLACEMENT": "", "LLMLANG_TEST_UNFINGERPRINTABLE": "",
        "LLMLANG_CERT_DEADLINE_TRACE": str(root / "trace"), "LLMLANG_CERT_DEADLINE_STALL": str(int(stall)),
    }


def queries(root):
    """Extract exact asserted bytes and check commands, omitting solver option lines."""
    wire = (root / "trace").read_bytes()
    return re.findall(rb"^\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)$",
                      wire, flags=re.MULTILINE | re.DOTALL)


def state_runs(package):
    """Read the exported state invariant and its typed verification journal row."""
    return [(run, obligation) for run, obligation in published_verification_runs(package)
            if obligation["kind"] == "structure_contract_check"]


def make_package(executable, root, env, checked):
    """Publish a legitimate package with checked proof or fresh trusted solver verdict."""
    root.mkdir()
    state = root / "state"
    try:
        with patch.dict(os.environ, env), server(executable, state, state_store="json") as client:
            authored = author(client, NAME, "U64")
            if checked:
                ok, generated = check(client, authored)
                assert ok and generated["solver_check"] and generated["certificate_evidence"]["source"] == "generated"
            published = client.call("commit_workspace", scope(authored))
            path = Path(published["package_path"])
            (run, obligation), = state_runs(path)
            assert run["status"] == "VERIFIED" and obligation["callerImplHash"] == authored["identities"]["make"]
            assert ("certificate" in run) is checked
            if checked:
                assert run["certificate"] == generated["checked_certificate"]
            manifest = json.loads((path / "manifest.json").read_text())
    finally:
        stop_suite_daemon(state)
    selected = {query for query in queries(root) if TARGET_ASSERTION.encode() in query}
    query, = selected
    return path, run, obligation, manifest, query, generated["certificate_query_digest"] if checked else None


def publication_stats(reply):
    """Retain only the evidence counters relevant to cold admission."""
    stats = reply["cache_stats"]["verification_runs"]
    return {key: stats[key] for key in ("package_rows", "local_rows", "certificates_rechecked",
                                      "solver_checks_avoided", "package_solver_checks_avoided")}


def read_runs(state, workspace):
    """Read draft and immutable imported-snapshot attempts directly from the JSON store."""
    stored = json.loads((state / "state.json").read_text())
    draft = stored["workspaces"][workspace["workspace_id"]]
    return (
        draft["program"]["tables"]["verification_runs"],
        stored["snapshots"][draft["base_snapshot"]]["tables"]["verification_runs"],
    )


def replay_case(executable, root, name, original, original_run, query, query_key, env):
    """Compare exact cold imported evidence with a healthy or withheld fallback response."""
    package_kind, checker_mode, held, binding_version, expected = MODES[name]
    publishes = expected == "VERIFIED"
    root.mkdir()
    state = root / "state"
    final = state / "packages" / NAME / binding_version
    try:
        with patch.dict(os.environ, env), server(executable, state, state_store="json") as client:
            imported = client.call("import_package", {"path": str(original)})
            assert imported["verification_status"] == "unchecked"
            workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
            before, archived = read_runs(state, workspace)
            checked_id = original_run["runId"]
            assert checked_id in before and before == archived
            if binding_version == "2":
                workspace = client.call("apply_change_set", apply_request(
                    workspace["workspace_id"], workspace["revision"], "advance-binding-version", [
                        {"op": "set_version", "version": binding_version, "expected_version": "1"},
                    ],
                ))
            edited, archived = read_runs(state, workspace)
            assert checked_id in archived and (checked_id in edited) == (binding_version == "1")
            assert not final.exists() and not (state / "proof-cache").exists()
            assert not (state / "run-provenance").exists()
            reply = client.call("commit_workspace", scope(workspace), succeeds=publishes)
            assert final.exists() is publishes
            published_attempts, new_obligation = None, None
            if publishes:
                assert Path(reply["package_path"]) == final
                runs = state_runs(final)
                (published_run, published_obligation), = runs
                assert published_run["status"] == "VERIFIED"
                if package_kind == "checked":
                    assert published_obligation["obligationHash"] == original_run["obligationHash"]
                    assert published_run["runId"] == checked_id
                    assert published_run["certificate"] == original_run["certificate"]
                else:
                    assert "certificate" not in published_run and published_run["runId"] != checked_id
                    assert published_obligation["obligationHash"] != original_run["obligationHash"]
                    new_obligation = published_obligation["obligationHash"]
                published_attempts = len(runs)
                evidence = reply
                status, diagnostic = "VERIFIED", None
            elif expected == "CONFLICT":
                assert reply["code"] == "Conflict" and "snapshot_id" not in reply
                assert reply["message"] == "binding version already identifies another snapshot for this package"
                evidence = None
                status, diagnostic = None, reply["message"]
            else:
                assert reply["code"] == "VerificationFailed" and "snapshot_id" not in reply
                evidence = reply["verification"]
                wrapper = evidence["report"]
                report = wrapper["report"]
                proof, = report["state_construction_checks"]
                assert wrapper["ok"] is False and report["status"] == "UNKNOWN"
                assert proof["status"] == "UNKNOWN" and proof["reason"] == "verification time limit"
                assert "verification_run_reuse" not in proof and "checked_certificate" not in proof
                if checker_mode != "missing":
                    assert proof["certificate_query_digest"] == query_key
                if binding_version == "2":
                    runs, archive_after_refusal = read_runs(state, workspace)
                    assert checked_id not in runs and archive_after_refusal == archived
                    assert archive_after_refusal[checked_id]["certificate"] == original_run["certificate"]
                    fresh, = [runs[key] for key in evidence["run_ids"]]
                    assert fresh["status"] == "UNKNOWN" and fresh["obligation_hash"] != original_run["obligationHash"]
                    new_obligation = fresh["obligation_hash"]
                status, diagnostic = proof["status"], proof["reason"]
    finally:
        stop_suite_daemon(state)
    expected_recheck = int(name == "checked_with_held_fallback")
    stats = publication_stats(evidence) if evidence else None
    if expected != "CONFLICT":
        assert stats == {
            "package_rows": expected_recheck, "local_rows": 0, "certificates_rechecked": expected_recheck,
            "solver_checks_avoided": expected_recheck, "package_solver_checks_avoided": expected_recheck,
        }, stats
    traced = queries(root)
    selected = [item for item in traced if TARGET_ASSERTION.encode() in item]
    assert selected == ([] if expected_recheck else [query])
    assert any(b":named rule_0" in item for item in traced), traced
    observed_stall = (root / "stalled").is_file()
    assert observed_stall is (held and not expected_recheck)
    return {
        "import_status": imported["verification_status"], "evidence_origin": package_kind,
        "checker": checker_mode, "producer": "absent", "hold_enabled": held,
        "binding_version": binding_version, "state_construction_outcome": status, "diagnostic": diagnostic,
        "original_run_in_draft_before_commit": checked_id in edited,
        "commit_error_code": reply.get("code"), "published_obligation_attempts": published_attempts,
        "new_obligation_after_binding_version_change": new_obligation,
        "package_published": publishes, "exact_fallback_query_observed": bool(selected),
        "compatibility_query_observed": True, "stall_observed": observed_stall, "evidence_counts": stats,
    }


def independent_controls(root, tools, manifest, query, certificate, reported_key):
    """Check the actual certificate and evaluate a genuine signed-range counterexample."""
    expected = (
        "(declare-const arg_0 Int)\n(assert (>= arg_0 0))\n"
        f"(assert (<= arg_0 {MAXIMUM}))\n{TARGET_ASSERTION}\n"
    ).encode()
    assert query == expected
    full = b"(set-logic QF_LIA)\n" + query + b"(check-sat)\n(exit)\n"
    metadata = [manifest["language_version"], manifest["language_component_registry_digest"]]
    key_data = ["llmlang-certificate-query/v1", FORMAT, metadata, full.decode()]
    key = digest(json.dumps(key_data, separators=(",", ":")).encode())
    assert key == reported_key
    assert certificate["format"] == FORMAT
    payload = b64decode(certificate["payload"], validate=True)
    (root / "query.smt2").write_bytes(full)
    (root / "proof.alethe").write_bytes(payload)
    result = subprocess.run([tools.carcara, "check", "proof.alethe", "query.smt2"], cwd=root,
                            capture_output=True, text=True, check=True, timeout=10)
    assert not result.stderr and result.stdout.strip() == "valid"
    signed = full.decode().replace("(assert (>= arg_0 0))", f"(assert (>= arg_0 {-2**63}))", 1)
    signed = signed.replace(str(MAXIMUM), str(2**63 - 1), 1)
    (root / "signed.smt2").write_text(signed)
    stale = subprocess.run([tools.carcara, "check", "proof.alethe", "signed.smt2"], cwd=root,
                           capture_output=True, text=True, timeout=10)
    assert stale.stdout.strip() == "invalid", stale
    signed = signed.replace("(check-sat)\n(exit)", "(assert (= arg_0 (- 1)))\n(check-sat)\n(get-value (arg_0))\n(exit)")
    counterexample = subprocess.run([tools.z3, "-in", "-smt2"], input=signed, text=True, capture_output=True,
                                    check=True, timeout=10)
    assert re.fullmatch(r"sat\s+\(\(arg_0 \(- 1\)\)\)\s*", counterexample.stdout)
    assert not counterexample.stderr and -2**63 <= -1 <= 2**63 - 1 and not -1 >= 0
    return {
        "language_version": metadata[0], "language_component_registry_digest": metadata[1],
        "unsigned_range": [0, MAXIMUM], "exact_current_proof_query_and_digest": [full.decode(), key],
        "certificate": certificate, "certificate_sha256": digest(payload), "direct_checker_output": "valid",
        "changed_range_checker_output": stale.stdout.strip(),
        "signed_counterexample_query": signed, "signed_counterexample": -1,
    }


def main():
    """Publish both source variants, execute cold imports, and record exact observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "z3", "carcara", "cvc5", "output"):
        parser.add_argument(f"--{name}", type=lambda value: Path(value).resolve(), required=True)
    tools = parser.parse_args()
    assert not git("diff", "--name-only", BUILD, PIN, "--", "draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    source_hashes = {name: pinned(name) for name in (PROXY, f"{TESTS}/verification_certificate_target.py",
                                                     f"{TESTS}/mcp_e2e.py", f"{TESTS}/state_mutation_target.py")}
    runtime = {name: file_hash(getattr(tools, name)) for name in ("server", "carcara", "cvc5", "z3")}
    runtime["rustc"] = file_hash(Path(shutil.which("rustc")).resolve())
    archived = json.loads(ARCHIVE.read_text())["binary_sha256"]
    assert all(runtime[name] == archived[name] for name in ("server", "z3", "rustc"))
    results = {}
    with TemporaryDirectory(prefix="state-certificate-") as directory:
        root = Path(directory)
        proxy, instrumented = build_proxy(root)
        missing = root / "absent"
        checked_dir, naked_dir = root / "checked", root / "solver-only"
        carcara_env = {"LLMLANG_CERTIFICATE_CARCARA": str(tools.carcara)}
        checked, checked_run, checked_obl, manifest, query, reported_key = make_package(tools.server, checked_dir,
            solver_environment(checked_dir, proxy, tools.z3, False) | carcara_env |
            {"LLMLANG_CERTIFICATE_CVC5": str(tools.cvc5)}, True)
        naked, naked_run, naked_obl, naked_manifest, naked_query, _ = make_package(tools.server, naked_dir,
            solver_environment(naked_dir, proxy, tools.z3, False) | carcara_env |
            {"LLMLANG_CERTIFICATE_CVC5": str(missing)}, False)
        assert checked_obl == naked_obl and query == naked_query and manifest == naked_manifest
        independent = independent_controls(root, tools, manifest, query, checked_run["certificate"], reported_key)
        for name, (package, checker, held, _, _) in MODES.items():
            target = root / name
            selected_checker = {"available": tools.carcara, "missing": missing, "refuse": shutil.which("false")}[checker]
            package, run = (checked, checked_run) if package == "checked" else (naked, naked_run)
            env = solver_environment(target, proxy, tools.z3, held) | {
                "LLMLANG_CERTIFICATE_CARCARA": str(selected_checker), "LLMLANG_CERTIFICATE_CVC5": str(missing),
            }
            results[name] = replay_case(tools.server, target, name, package, run, query, reported_key, env)
            print(name, "passed", flush=True)
    ledger = {
        "source_revision": PIN, "server_build_source_revision": BUILD, "platform": platform.machine(),
        "python": platform.python_version(), "binary_sha256": runtime, "maintained_source_sha256": source_hashes,
        "instrumented_proxy_source_sha256": instrumented, "shared_package_obligation": checked_obl,
        "independent_controls": independent, "cold_first_commit": results,
    }
    tools.output.write_text(json.dumps(ledger, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()

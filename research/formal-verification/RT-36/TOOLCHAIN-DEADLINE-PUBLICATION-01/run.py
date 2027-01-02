"""Observe first-commit deadline rejection and exact-revision publication on retry."""

import argparse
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
SOURCE = "9681fe4440fd0113485a8b3e98f682af66f91681"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
TESTS = "draft/build/server/tests"
PROXY = f"{TESTS}/fixtures/stalled_z3.rs"
PIN_RECORD = HERE.parent / "TOOLCHAIN-VERDICTS-01/evidence.json"
REPLACEMENT = '#!/bin/sh\nexec "$LLMLANG_TEST_REAL_Z3" "$@"\n'
CASES = {
    "stable": ("VERIFIED", None, True, 1, 2),
    "replaced": ("UNKNOWN", "Z3 toolchain changed during verification", False, 0, 2),
    "unconfirmable": ("UNKNOWN", "could not confirm Z3 toolchain identity after timeout", False, 0, 0),
}
WORDS = {
    "positive_zero": 0x00000000, "negative_zero": 0x80000000, "minimum_subnormal": 0x00000001,
    "maximum_subnormal": 0x007FFFFF, "positive_one": 0x3F800000, "maximum_finite": 0x7F7FFFFF,
    "positive_infinity": 0x7F800000, "negative_infinity": 0xFF800000,
    "positive_nan_payload": 0x7FC00001, "negative_nan_payload": 0xFFC00001,
}

sys.path.insert(0, str(ROOT / TESTS))
from mcp_e2e import published_verification_runs, server, shutdown_suite_daemons
from solver_recovery_target import author, verify


def digest(path):
    """Hash an executable or source without retaining it in memory."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def git(*arguments):
    """Read pinned source and compare the executing build's input trees."""
    return subprocess.check_output(["git", *arguments], cwd=ROOT)


def source(name):
    """Check a maintained input against its immutable Git blob."""
    path = ROOT / name
    assert path.read_bytes() == git("show", f"{SOURCE}:{name}"), name
    return digest(path)


def instrument_proxy(root):
    """Add an append-only protocol trace before the existing first-query stall."""
    original = (ROOT / PROXY).read_text()
    insertion = '    for line in io::stdin().lock().lines() {\n        let line = line?;\n'
    assert original.count(insertion) == 1
    logger = (
        '    let mut trace = OpenOptions::new().create(true).append(true)\n'
        '        .open(env::var_os("LLMLANG_TEST_Z3_TRACE").expect("trace path"))?;\n'
    )
    instrumented = original.replace(insertion, logger + insertion + '        writeln!(trace, "{line}")?;\n')
    location = root / "stalled.rs"
    location.write_text(instrumented)
    proxy = root / "stalled-z3"
    subprocess.run(["rustc", "--edition=2021", "-C", "strip=symbols", "--remap-path-prefix", f"{root}=/deadline-study",
                    location, "-o", proxy], check=True, timeout=30)
    return proxy, digest(location)


def workspace_history(state, request):
    """Read persisted draft status and attempt identities outside the verification API."""
    stored = json.loads((state / "state.json").read_text())
    workspace = stored["workspaces"][request["workspace_id"]]
    assert workspace["revision"] == request["expected_revision"]
    tables = workspace["program"]["tables"]
    obligations = tables["verification_obligations"]
    attempts = {
        key: (row["status"], obligations[row["obligation_hash"]]["kind"])
        for key, row in tables["verification_runs"].items()
    }
    return set(stored["snapshots"]), workspace["committed"], attempts


def query_blocks(trace):
    """Extract solver checks from reset to check-sat and normalize only deadline options."""
    blocks = re.findall(r"^\(reset\)\n.*?^\(check-sat\)\n", trace, re.MULTILINE | re.DOTALL)
    return [re.sub(r"^\(set-option :timeout \d+\)$", "(set-option :timeout 10000)",
                   block, flags=re.MULTILINE) for block in blocks]


def replay(z3, query, assertion, expected):
    """Probe one captured query with an independent constraint on raw words."""
    assert query.endswith("(check-sat)\n")
    script = query.removesuffix("(check-sat)\n") + "(assert " + assertion + ")\n(check-sat)\n"
    result = subprocess.run([z3, "-in", "-smt2"], input=script, check=True, capture_output=True,
                            text=True, timeout=15)
    assert result.stdout.strip() == expected and not result.stderr, (assertion, result)
    return result.stdout.strip()


def compare_raw_words(z3, interrupted, body_query):
    """Compute raw-word expectations without Toolchain translation or admission logic."""
    identity = "(define-fun v4 () Bool (= v0 v0))"
    changed = "(define-fun v4 () Bool (= (bvxor v0 #x00000001) v0))"
    assert body_query.count(identity) == 1
    mutated = body_query.replace(identity, changed)
    results = {}
    for label, word in WORDS.items():
        expected_return = word
        wrong_return = word ^ 1
        word_pin = f"(= v0 #x{word:08x})"
        results[label] = {
            "input": f"{word:08x}", "identity_result": f"{expected_return:08x}",
            "changed_result": f"{wrong_return:08x}",
            "interrupted_feasibility": replay(z3, interrupted, word_pin, "sat"),
            "body_violation": replay(z3, body_query, word_pin, "unsat" if expected_return == word else "sat"),
            "changed_body_violation": replay(z3, mutated, word_pin, "unsat" if wrong_return == word else "sat"),
        }
    return mutated, results


def run_case(name, root, executable, z3, proxy):
    """Take observations at the refused commit, the preview, and the successful commit."""
    wanted_status, wanted_diagnostic, wanted_reuse, initial_count, final_count = CASES[name]
    root.mkdir()
    selected = root / "z3"
    shutil.copy2(proxy, selected)
    replacement = root / "replacement"
    if name == "replaced":
        replacement.write_text(REPLACEMENT)
        replacement.chmod(0o700)
    state = root / "state"
    trace = root / "trace"
    marker = root / "stalled"
    maps = root / "unlinked-maps"
    package = state / "packages/timeout_resume/1"
    env = {
        "Z3": str(selected), "LLMLANG_TEST_REAL_Z3": str(z3),
        "LLMLANG_TEST_STALLED": str(marker), "LLMLANG_TEST_Z3_TRACE": str(trace),
        "LLMLANG_TEST_Z3_REPLACEMENT": str(replacement) if name == "replaced" else "",
        "LLMLANG_TEST_UNFINGERPRINTABLE": str(root) if name == "unconfirmable" else "",
    }
    with patch.dict(os.environ, env), server(executable, state, state_store="json") as client:
        request = author(client)
        assert not marker.exists() and not package.parent.exists()
        previous_snapshots, committed, history = workspace_history(state, request)
        assert committed is None and not history
        failed = client.call("commit_workspace", request, succeeds=False)
        assert failed["code"] == "VerificationFailed" and "snapshot_id" not in failed, failed
        wrapper = failed["verification"]["report"]
        report = wrapper["report"]
        assert wrapper["ok"] is False and report["status"] == "UNKNOWN", failed
        rows = {row["kind"]: row for row in report["floating_checks"]}
        body, refinement = rows["body_conformance"], rows["public_refinement"]
        assert body["status"] == "UNKNOWN" and body["diagnostic"] == "verification time limit"
        assert not body.get("reused")
        assert refinement["status"] == wanted_status and refinement.get("diagnostic") == wanted_diagnostic
        assert marker.is_file()
        assert not any((state / "packages").rglob("bindings.json"))
        assert not package.parent.exists()
        snapshots, committed, history = workspace_history(state, request)
        assert snapshots == previous_snapshots and committed is None
        assert set(failed["verification"]["run_ids"]) == history.keys()
        assert sorted(history.values()) == sorted([
            ("UNKNOWN", "body_conformance"), (wanted_status, "public_refinement"),
        ])
        receipts_before = len(list((state / "proof-cache").glob("*")))
        assert receipts_before == initial_count, (name, receipts_before)
        mapped_before = len(maps.read_text().splitlines()) if maps.exists() else 0
        assert mapped_before == int(name == "unconfirmable")
        first_trace = trace.read_text()
        status, body_retry, refinement_retry = verify(client, request)
        assert status == body_retry["status"] == refinement_retry["status"] == "VERIFIED"
        assert not body_retry.get("reused") and refinement_retry.get("reused", False) is wanted_reuse
        assert not package.parent.exists()
        snapshots, committed, after_preview = workspace_history(state, request)
        assert snapshots == previous_snapshots and committed is None
        assert history.items() <= after_preview.items()
        assert sorted(after_preview[key] for key in after_preview.keys() - history.keys()) == [
            ("VERIFIED", "body_conformance"), ("VERIFIED", "public_refinement"),
        ]
        for first, retry in ((body, body_retry), (refinement, refinement_retry)):
            assert all(first.get(key) == retry.get(key) for key in (
                "implementation_hash", "interface_hash", "contract_hash", "provided_contract_hash",
            )), (first, retry)
        receipts_after = len(list((state / "proof-cache").glob("*")))
        assert receipts_after == final_count, (name, receipts_after)
        preview_trace = trace.read_text().removeprefix(first_trace)
        ok = client.call("commit_workspace", request)
        assert ok["revision"] == request["expected_revision"] and Path(ok["package_path"]) == package
        assert re.fullmatch("[0-9a-f]{64}", ok["snapshot_id"]), ok
        snapshots, committed, _ = workspace_history(state, request)
        assert snapshots == previous_snapshots | {ok["snapshot_id"]} and committed == ok["snapshot_id"]
        bindings = json.loads((package / "bindings.json").read_text())
        assert len(bindings) == 1, bindings
        binding = bindings[0]
        assert binding["implHash"] == body_retry["implementation_hash"]
        assert binding["interfaceHash"] == refinement_retry["interface_hash"]
        runs = published_verification_runs(package)
        assert {item[1]["kind"] for item in runs} == rows.keys(), runs
        published_attempts = {
            run["runId"]: (run["status"], obligation["kind"]) for run, obligation in runs
        }
        assert after_preview.items() <= published_attempts.items()
        assert sorted(published_attempts[key] for key in published_attempts.keys() - after_preview.keys()) == [
            ("VERIFIED", "body_conformance"), ("VERIFIED", "public_refinement"),
        ]
        compact_runs = []
        for run, obligation in runs:
            assert obligation["callerImplHash"] == binding["implHash"]
            assert re.fullmatch("[0-9a-f]{64}", run["toolchainDigest"])
            assert "certificate" not in run
            compact_runs.append({
                "obligation": obligation,
                "status": run["status"],
            })
    return query_blocks(first_trace)[0], query_blocks(preview_trace), {
        "first_commit": {"error": failed["code"], "status": report["status"], "checks": rows,
                         "package_directory_exists": False, "snapshot_returned": False,
                         "snapshots_added": 0, "attempts": sorted(history.values()),
                         "receipts": receipts_before, "unlinked_dependency_observations": mapped_before},
        "retry_preview": {"status": status, "checks": [body_retry, refinement_retry],
                          "package_directory_exists": False, "snapshots_added": 0, "receipts": receipts_after},
        "retry_commit": {"revision": ok["revision"], "package_directory_exists": True, "snapshots_added": 1,
                         "binding": binding, "runs": sorted(compact_runs, key=lambda item: json.dumps(item))},
    }


def main():
    """Execute the controlled replay and save the deterministic observations."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--z3", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    executable, z3 = args.server.resolve(), args.z3.resolve()
    rustc = Path(shutil.which("rustc")).resolve()
    assert not git("diff", "--name-only", BUILD, SOURCE, "--", "draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    checks = {name: source(name) for name in (PROXY, f"{TESTS}/solver_recovery_target.py",
                                              f"{TESTS}/mcp_e2e.py")}
    binaries = {name: digest(path) for name, path in (("server", executable), ("z3", z3), ("rustc", rustc))}
    archived = json.loads(PIN_RECORD.read_text())["binary_sha256"]
    assert all(archived[name] == value for name, value in binaries.items()), binaries
    results = {}
    interrupted_queries = set()
    preview_queries = {}
    with TemporaryDirectory(prefix="f32-deadline-") as directory:
        root = Path(directory)
        proxy, instrumented_digest = instrument_proxy(root)
        for name in CASES:
            try:
                interrupted, preview, result = run_case(name, root / name, executable, z3, proxy)
                interrupted_queries.add(interrupted)
                preview_queries[name] = preview
                results[name] = result
                print(name, "passed", flush=True)
            finally:
                shutdown_suite_daemons()
                shutil.rmtree(root / name)
    assert len(interrupted_queries) == 1
    interrupted, = interrupted_queries
    assert "(define-fun v4 () Bool (= v0 v0))" in interrupted and "(assert v2)" in interrupted
    assert interrupted in preview_queries["stable"] and interrupted in preview_queries["unconfirmable"]
    violation = "(define-fun v5 () Bool (not v4))\n(assert v2)\n(assert v5)"
    body_queries = {query for query in preview_queries["stable"] if violation in query}
    assert len(body_queries) == 1
    body_query, = body_queries
    assert body_query in preview_queries["unconfirmable"]
    mutated, oracle_results = compare_raw_words(z3, interrupted, body_query)
    payload = {
        "source_revision": SOURCE, "server_build_source_revision": BUILD,
        "python": platform.python_version(), "binary_sha256": binaries, "maintained_source_sha256": checks,
        "instrumented_proxy_source_sha256": instrumented_digest,
        "replacement_script_sha256": sha256(REPLACEMENT.encode()).hexdigest(),
        "normalized_interrupted_check": interrupted,
        "normalized_retry_body_violation": body_query,
        "mutated_retry_body_violation": mutated,
        "pinned_raw_word_oracle": oracle_results,
        "scenarios": results,
    }
    args.output.write_text(json.dumps(payload, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()

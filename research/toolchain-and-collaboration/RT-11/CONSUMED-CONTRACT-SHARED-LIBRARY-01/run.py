"""Observe compiler actions of the ordinary toolchain C shared-library route."""

import argparse
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
from pathlib import Path
import platform
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PREVIOUS = HERE.parent / "CONSUMED-CONTRACT-NATIVE-ACTION-01"
BASELINE = "3970ac7ac8e7a0e2df70bf5278aca3b5629460a8"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SYMBOL = "llmlang_c_contract_observation"


def load_fixture():
    spec = spec_from_file_location("prior_consumed_contract_fixture", PREVIOUS / "check.py")
    fixture = module_from_spec(spec)
    spec.loader.exec_module(fixture)
    original = fixture.export

    def with_consumer_c_export(key, package, provided):
        operations = original(key, package, provided)
        if package == fixture.CONSUMER:
            operations.append({
                "op": "put_export",
                "interface": fixture.local("api"),
                "declaration": {"abi": "linux-x86_64-sysv", "symbol": SYMBOL},
            })
        return operations

    fixture.export = with_consumer_c_export
    return fixture


def git_id(revision, path):
    return subprocess.check_output(["git", "rev-parse", f"{revision}:{path}"], cwd=ROOT, text=True).strip()


def source_boundaries():
    sources = {}
    for path in ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"):
        expected = git_id(BUILD, path)
        assert git_id(BASELINE, path) == expected
        sources[path] = expected
    implementation = subprocess.check_output(["git", "show", f"{BASELINE}:draft/src/server/lib.rs"],
                                             cwd=ROOT, text=True)
    build = implementation.split("    fn build(&self, args: Build)", 1)[1].split("\n    fn ", 1)[0]
    assert (build.index("tempfile::tempdir_in") < build.index("native::compile")
            < build.index("fs::rename(staged, &artifact)"))
    assert "fs::rename(staged_header, &destination)" in build
    native = subprocess.check_output(["git", "show", f"{BASELINE}:draft/src/server/native.rs"],
                                     cwd=ROOT, text=True)
    compile_body = native.split("pub(super) fn compile(", 1)[1].split("\npub(super) fn ", 1)[0]
    assert compile_body.index('fs::write(&source, &output.source)') < compile_body.index(
        'run_build_tool(compiler.arg("-o").arg(artifact).arg(&source))?'
    )
    return sources


def recorded(path):
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text().splitlines()]


def exact_identity(path):
    return {"sha256": sha256(path.read_bytes()).hexdigest(), "bytes": path.stat().st_size}


def returned_value(path):
    observer = """import ctypes, sys
library = ctypes.CDLL(sys.argv[1])
function = getattr(library, sys.argv[2])
function.argtypes = ()
function.restype = ctypes.c_int64
print(function())
"""
    completed = subprocess.run([sys.executable, "-B", "-c", observer, str(path), SYMBOL],
                               capture_output=True, text=True, check=True, timeout=10)
    assert not completed.stderr and completed.stdout == "41\n", completed
    return int(completed.stdout)


def observe_build(client, snapshot, compilation_log, verification_log, *, incumbent=None):
    previous_work = len(recorded(compilation_log))
    previous_proof_events = len(recorded(verification_log))
    request = {
        "snapshot_id": snapshot, "target": "linux-x86_64", "artifact_kind": "c_shared",
        "runtime_profile": "auto", "optimize": True,
    }
    result = client.call("build_package", request)
    assert result["verification_status"] == "unchecked"
    assert result["snapshot_id"] == snapshot
    assert not {"runtime_provider", "debug_artifact"} & result.keys()
    paths = {key: Path(result[key]) for key in ("artifact", "header")}
    assert paths["artifact"].read_bytes()[:7] == b"\x7fELF\x02\x01\x01"
    assert SYMBOL in paths["header"].read_text()
    events = recorded(compilation_log)[previous_work:]
    proof_events = recorded(verification_log)[previous_proof_events:]
    assert len(events) == 1 and events[0]["source"] == "package.rs", events
    assert "cdylib" in events[0]["arguments"], events
    identity = {key: exact_identity(value) for key, value in paths.items()}
    replacement = {}
    inodes = {key: path.stat().st_ino for key, path in paths.items()}
    if incumbent is not None:
        before_paths, before_inodes, before_identity = incumbent
        assert paths == before_paths
        for key, path in paths.items():
            replacement[key] = {"inode_replaced": inodes[key] != before_inodes[key],
                                "bytes_match_incumbent": identity[key] == before_identity[key]}
            assert replacement[key]["inode_replaced"]
    return ({
        "compiled": events,
        "verification_journal": proof_events,
        "artifact": identity,
        "incumbent_comparison": replacement,
        "symbol": SYMBOL,
        "result": returned_value(paths["artifact"]),
        "build_verification_status": result["verification_status"],
    }, (paths, inodes, identity))


def route(fixture, args, directory, providers, snapshots, *, prime):
    directory.mkdir()
    wrapper = directory / "rustc"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(HERE / "trace_rustc.py")]) + ' "$@"\n')
    wrapper.chmod(0o755)
    log, proofs = directory / "compiler.jsonl", directory / "verification.jsonl"
    state = directory / "state"
    env = {
        "RUSTC": str(wrapper),
        "LLMLANG_SHARED_REAL_RUSTC": str(args.rustc),
        "LLMLANG_SHARED_COMPILER_JOURNAL": str(log),
        "LLMLANG_CI_CACHE_JOURNAL": str(proofs),
    }
    try:
        with patch.dict(os.environ, env), fixture.server(args.server, state) as client:
            records = {}
            if prime:
                fixture.import_exact(client, providers["1"][0])
                baseline = fixture.import_exact(client, snapshots[0])
                records["baseline"], _ = observe_build(client, baseline, log, proofs)
            fixture.import_exact(client, providers["2"][0])
            edited = fixture.import_exact(client, snapshots[1])
            records["edited"], incumbent = observe_build(client, edited, log, proofs)
            if prime:
                records["repeated"], _ = observe_build(client, edited, log, proofs, incumbent=incumbent)
            return records
    finally:
        fixture.stop_suite_daemon(state)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "boogie", "z3", "rustc"):
        parser.add_argument(tool, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    fixture = load_fixture()
    earlier = json.loads((PREVIOUS / "evidence.json").read_text())
    assert fixture.file_digest(PREVIOUS / "check.py") == earlier["fixture_sha256"]["check.py"]
    tool_ids = {name: fixture.file_digest(getattr(args, name))
                for name in ("server", "boogie", "z3", "rustc")}
    assert tool_ids == {name: earlier["tools_sha256"][name] for name in tool_ids}, tool_ids
    with TemporaryDirectory(prefix="llmlang-shared-contract-") as temp:
        scratch = Path(temp)
        env = {"BOOGIE": str(args.boogie), "Z3": str(args.z3), "RUSTC": str(args.rustc)}
        try:
            with patch.dict(os.environ, env):
                providers, snapshots, authoring = fixture.author(args, scratch)
                fresh = route(fixture, args, scratch / "fresh", providers, snapshots, prime=False)
                warm = route(fixture, args, scratch / "warm", providers, snapshots, prime=True)
        finally:
            fixture.shutdown_suite_daemons()
    observations = [fresh["edited"], warm["edited"], warm["repeated"]]
    assert all(row["compiled"] == observations[0]["compiled"] for row in observations)
    comparisons = {key: len({row["artifact"][key]["sha256"] for row in observations}) == 1
                   for key in ("artifact", "header")}
    result = {
        "baseline": BASELINE, "binary_source": BUILD, "git_source_identities": source_boundaries(),
        "host": f"{platform.system()} {platform.machine()}", "python": platform.python_version(),
        "tools_sha256": tool_ids, "archived_fixture_sha256": earlier["fixture_sha256"]["check.py"],
        "provider": authoring["provider_identities"],
        "source_before": authoring["baseline"]["edge"], "source_after": authoring["edited"]["edge"],
        "different_query": authoring["baseline"]["boogie_source_sha256"] != authoring["edited"]["boogie_source_sha256"],
        "weak_premise_status": authoring["weak"]["status"], "weak_commit": authoring["weak_commit"],
        "fresh": fresh, "primed": warm, "same_complete_edited_deliveries": comparisons,
    }
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

"""Measure exact local reuse behind the unchanged consumed-contract verification gate."""

import argparse
from dataclasses import dataclass
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
from pathlib import Path
import platform
from random import Random
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
NATIVE = HERE.parent / "CONSUMED-CONTRACT-SHARED-LIBRARY-01"
BASELINE = "173e7ecd67c28ca9717d7d94750e199bdf6d7bc9"
OUTPUTS = ("artifact", "header")
ORDER_SEED = 402
REPEATS = 3
EXPECTED = {
    "baseline_prime": ("empty", 1),
    "baseline_repeat": ("exact-hit", 0),
    "changed_premise": ("different-premise", 1),
    "edited_repeat": ("exact-hit", 0),
    "incomplete_header": ("incomplete-output", 1),
}


@dataclass
class Entry:
    action: dict
    deliverables: dict
    bytes_by_role: dict


def load_native():
    spec = spec_from_file_location("prior_c_shared_cohort", NATIVE / "run.py")
    module = module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digests(data):
    return {role: {"bytes": len(raw), "sha256": sha256(raw).hexdigest()}
            for role, raw in data.items()}


def key(action):
    return sha256(json.dumps(action, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def authorized(fixture, client, snapshots, version, publication, toolchain):
    provider_snapshot, consumer_snapshot = snapshots
    assert (provider_snapshot, consumer_snapshot) == publication["snapshots"]
    workspace = client.call("open_workspace", {"snapshot_id": consumer_snapshot})
    assert workspace["base_snapshot"] == consumer_snapshot
    result = client.call("verify_workspace", fixture.scope(workspace))
    report = result["report"]["report"]
    assert result["report"]["ok"] and report["status"] == "VERIFIED", report
    expected = publication["authorization"]
    edge, = report["calls"]
    assert edge == expected["edge"]
    query = report["boogie_source_sha256"]
    assert query == expected["boogie_source_sha256"]
    return {
        "consumer_snapshot": consumer_snapshot,
        "dependency": {"version": version, "snapshot": provider_snapshot},
        "exact_call_edge": edge,
        "checked_query": query,
        "target": "linux-x86_64", "artifact_kind": "c_shared", "runtime_profile": "auto", "optimize": True,
        "toolchain": toolchain,
    }, result["cache_stats"]


def gate(entry, action):
    if entry is None:
        return "empty"
    if entry.action != action:
        assert entry.action["exact_call_edge"]["required_contract_hash"] != action["exact_call_edge"]["required_contract_hash"]
        return "different-premise"
    if set(entry.bytes_by_role) != set(OUTPUTS) or digests(entry.bytes_by_role) != entry.deliverables:
        return "incomplete-output"
    return "exact-hit"


def compile_current(client, observed, compiler_log, action):
    request = {name: action[name] for name in ("target", "artifact_kind", "runtime_profile", "optimize")}
    outcome = client.call("build_package", request | {"snapshot_id": action["consumer_snapshot"]})
    assert outcome["snapshot_id"] == action["consumer_snapshot"]
    assert outcome["verification_status"] == "unchecked"
    assert not {"runtime_provider", "debug_artifact"} & outcome.keys()
    stages = observed.recorded(compiler_log)
    physical = {role: Path(outcome[role]).read_bytes() for role in OUTPUTS}
    return physical, stages


def request(fixture, ordinary, client, catalog, version, publication, tools, compiler_log,
            expected_identity, entry, directory, *, use_cache):
    began = perf_counter_ns()
    action, verification_counters = authorized(fixture, client, catalog, version, publication, tools)
    checked = perf_counter_ns()
    previous_compilation = len(ordinary.recorded(compiler_log))
    label = gate(entry, action) if use_cache else "independent-clean"
    if label == "exact-hit":
        body = entry.bytes_by_role
        compiled = []
    else:
        body, stages = compile_current(client, ordinary, compiler_log, action)
        compiled = stages[previous_compilation:]
        assert len(compiled) == 1 and compiled[0]["source"] == "package.rs"
        entry = Entry(action, digests(body), body)
    ended = perf_counter_ns()

    assert len(ordinary.recorded(compiler_log)) - previous_compilation == len(compiled)
    assert digests(body) == expected_identity
    with TemporaryDirectory(dir=directory, prefix="independent-observation-") as temp:
        library = Path(temp) / "library.so"
        library.write_bytes(body["artifact"])
        assert ordinary.SYMBOL in body["header"].decode()
        result = ordinary.returned_value(library)
    row = {
        "decision": label,
        "action_key": key(action),
        "action": action,
        "normal_verification_status": "VERIFIED",
        "verification_counters": verification_counters,
        "full_artifacts": digests(body),
        "compiler": compiled,
        "observed_c_result": result,
        "timing_ns": {"verification": checked - began, "lookup_or_build": ended - checked,
                      "total": ended - began},
    }
    return row, entry


def import_publication(fixture, client, version, providers, consumers, authoring):
    provider = fixture.import_exact(client, providers[version][0])
    consumer = fixture.import_exact(client, consumers[int(version) - 1])
    published = (provider, consumer)
    expected = authoring[{"1": "baseline", "2": "edited"}[version]]
    path = Path(consumers[int(version) - 1]["package_path"]) / "manifest.json"
    manifest = json.loads(path.read_bytes())
    assert manifest["dependencies"] == {fixture.PROVIDER: version}
    return published, {"snapshots": published, "authorization": expected}


def route(directory, args, ordinary, fixture, tools, authoring, providers, consumers,
          expected_identity, *, cache_enabled):
    directory.mkdir()
    wrapper = directory / "rustc"
    journal = directory / "compiler.jsonl"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join([
        sys.executable, "-B", str(NATIVE / "trace_rustc.py"),
    ]) + ' "$@"\n')
    wrapper.chmod(0o755)
    env = {"RUSTC": str(wrapper), "LLMLANG_SHARED_REAL_RUSTC": str(args.rustc),
           "LLMLANG_SHARED_COMPILER_JOURNAL": str(journal)}
    state = directory / "state"
    try:
        with patch.dict(os.environ, env), fixture.server(args.server, state) as client:
            if not cache_enabled:
                catalog, approval = import_publication(fixture, client, "2", providers, consumers, authoring)
                cold, _ = request(fixture, ordinary, client, catalog, "2", approval, tools, journal,
                                  expected_identity, None, directory, use_cache=False)
                return cold
            active = {}
            entry = None
            approvals = {}
            for label, version in (("baseline_prime", "1"), ("baseline_repeat", "1"),
                                   ("changed_premise", "2"), ("edited_repeat", "2"),
                                   ("incomplete_header", "2")):
                if version not in approvals:
                    approvals[version] = import_publication(fixture, client, version, providers, consumers, authoring)
                catalog, approval = approvals[version]
                if label == "incomplete_header":
                    assert entry is not None
                    entry.bytes_by_role = {role: item for role, item in entry.bytes_by_role.items()
                                           if role != "header"}
                rec, entry = request(fixture, ordinary, client, catalog, version, approval, tools, journal,
                                     expected_identity, entry, directory, use_cache=True)
                assert (rec["decision"], len(rec["compiler"])) == EXPECTED[label], (label, rec)
                active[label] = rec
            return active
    finally:
        fixture.stop_suite_daemon(state)


def make_pair(args, root, ordinary, fixture, tools, exact, order):
    providers, consumers, authoring = fixture.author(args, root)
    assert authoring["weak"]["status"] == "UNKNOWN" and authoring["weak_commit"] == "VerificationFailed"
    candidates = {}
    for name in order:
        candidates[name] = route(root / name, args, ordinary, fixture, tools, authoring, providers,
                                 consumers, exact, cache_enabled=name == "candidate")
    first = candidates["cold"]
    retained = candidates["candidate"]
    assert first["action_key"] == retained["changed_premise"]["action_key"]
    assert first["compiler"] == retained["changed_premise"]["compiler"] == retained["incomplete_header"]["compiler"]
    assert retained["baseline_prime"]["compiler"] != first["compiler"]
    assert all(item["full_artifacts"] == first["full_artifacts"] for item in retained.values())
    return {"route_order": order, "cold": first, "candidate": retained,
            "weak_normal_verification": "UNKNOWN", "weak_normal_publication": "VerificationFailed"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3", "rustc"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    ordinary = load_native()
    fixture = ordinary.load_fixture()
    reference = json.loads((NATIVE / "evidence.json").read_bytes())
    tools = {name: fixture.file_digest(getattr(args, name)) for name in ("server", "boogie", "z3", "rustc")}
    assert tools == reference["tools_sha256"]
    source = ordinary.source_boundaries()
    assert source == reference["git_source_identities"]
    assert source == {path: ordinary.git_id(BASELINE, path) for path in source}
    exact = reference["fresh"]["edited"]["artifact"]
    approvals = [["cold", "candidate"], ["candidate", "cold"], ["cold", "candidate"]]
    Random(ORDER_SEED).shuffle(approvals)
    rounds = []
    try:
        with patch.dict(os.environ, {"BOOGIE": str(args.boogie), "Z3": str(args.z3), "RUSTC": str(args.rustc)}):
            for pair, order in enumerate(approvals, 1):
                with TemporaryDirectory(prefix="llmlang-consumed-cache-") as temp:
                    rounds.append({"pair": pair} | make_pair(
                        args, Path(temp), ordinary, fixture, tools, exact, list(order),
                    ))
    finally:
        fixture.shutdown_suite_daemons()
    assert len(rounds) == REPEATS
    print(json.dumps({"baseline": BASELINE, "scope": "local-generated-deliverables",
                      "python": platform.python_version(), "host": f"{platform.system()} {platform.machine()}",
                      "source_git_ids": source, "tools_sha256": tools,
                      "order_seed": ORDER_SEED, "timing_unit": "ns", "pairs": rounds},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    assert __debug__
    main()

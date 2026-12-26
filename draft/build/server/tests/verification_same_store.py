"""Compare exact admission work across preview, commit and restart on Linux."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
from time import monotonic_ns
from unittest.mock import patch

from f80_copysign_target import check_f80_copysign
from mcp_e2e import apply_request, create, first_operations, scope
from unified_active_named_e2e import FRAMING, PROVIDERS, ROOTS
from verification_maintained_cache import session


def lines(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def evidence(row):
    return {(e["obligation"], e["context"], e["toolchain"]) for e in row["trace"]["events"]
            if e["route"] == "sequence"}


def replay(binary, root, store, optimized, *, integrated=False):
    root.mkdir(parents=True)
    journal, timing = root / "ci", root / "timing"
    timing.touch()
    phases = []
    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing), LLMLANG_CI_CACHE_JOURNAL=str(journal),
                    LLMLANG_CI_CACHE_TRACE="1"):
        with session(binary, root / "control", store) as (client, _):
            check_f80_copysign(client)
            edit = client.call("apply_change_set", apply_request(
                create(client, "scalar_preview")["workspace_id"], 0, "proof", first_operations()))
            assert client.call("verify_workspace", scope(edit))["report"]["ok"]
            client.call("commit_workspace", scope(edit))
        controls = lines(journal)
        assert [r["cache_stats"]["direct_z3_checks_started"] for r in controls] == [5, 0, 10, 0, 0]
        assert [r["cache_stats"]["boogie_batches_started"] for r in controls] == [0, 0, 0, 1, 0]

        def check(name, phase, args):
            timing.write_text("")
            op = "commit_workspace" if phase == "commit" else "verify_workspace"
            cpu = cpu_ns()
            start = monotonic_ns()
            reply = client.call(op, args)
            wall, cpu = monotonic_ns() - start, cpu_ns() - cpu
            if phase == "commit":
                assert reply["version_hash"] == ROOTS[name]
            else:
                assert reply["report"]["ok"]
            row = lines(journal)[-1]
            assert row["operation"] == op and row["cache_stats"] == reply["cache_stats"]
            stats = row["cache_stats"]
            if phase != "cold":
                assert stats["direct_z3_checks_started"] == stats["boogie_batches_started"] == 0
                if name == FRAMING and not integrated:
                    assert stats["verification_runs"]["local_rows"] == 52
            if integrated:
                # The maintained publications now supply portable proofs.
                # Keep the older comparison on its own input and denominators.
                history = stats["verification_runs"]
                package = 51 if name == FRAMING else 7
                assert history["certificates_rechecked"] == history["package_rows"] == package
                assert history["local_rows"] == int(name == FRAMING and phase != "cold")
                assert len(evidence(row)) == (3 if name == FRAMING else 2)
            counts, elapsed = Counter(), Counter()
            for event in lines(timing):
                if event["step"] in ("check named signature", "reuse named signature", "encode named signature"):
                    counts[event["step"]] += event["count"]
                    elapsed[event["step"]] += event["elapsed_ns"]
            assert counts["check named signature"] > 0
            if optimized:
                assert counts["reuse named signature"] > 0
            phases.append(dict(name=name, phase=phase, version=ROOTS[name], counts=counts, ns=elapsed,
                               wall_ns=wall, cpu_ns=cpu, evidence=sorted(evidence(row)), stats=stats))
            print(root.name, store, name, phase, counts, round(wall / 1e6), flush=True)

        state = root / "state"
        with session(binary, state, store) as (client, cpu_ns):
            for name in ("builtin", "syscalls", "stdlib", FRAMING):
                path = (PROVIDERS if name != FRAMING else PROVIDERS.parents[1]) / name
                assert client.call("import_package", {"path": str(path)})["version_hash"] == ROOTS[name]
                if name in ("stdlib", FRAMING):
                    args = scope(client.call("open_workspace", {"package_name": name}))
                    for phase in ("cold", "warm", "commit"):
                        check(name, phase, args)
        with session(binary, state, store) as (client, cpu_ns):
            for name in ("stdlib", FRAMING):
                check(name, "restart", scope(client.call("open_workspace", {"package_name": name})))
            # The same daemon must still authenticate a changed live dependency.
            manifest = state / "packages/stdlib/@unified/manifest.pb"
            original = manifest.read_bytes()
            args = scope(client.call("open_workspace", {"package_name": FRAMING}))
            try:
                manifest.write_bytes(original + b"\x78\x01")
                rejected = client.client.call_tool("verify_workspace", args)
                assert rejected["isError"]
                error = rejected["_meta"]["llmlang/toolError"]
                assert error["code"] == "ValidationFailed" and "live publication stdlib" in error["message"]
            finally:
                manifest.write_bytes(original)
        for name in ("stdlib", FRAMING):
            cold, warm, commit, restarted = [p["evidence"] for p in phases if p["name"] == name]
            # Cold Z3 events can occupy some of the bounded trace slots.
            assert cold and set(cold) <= set(warm) and warm == commit == restarted
    (root / "phases.json").write_text(json.dumps(phases, sort_keys=True))
    return phases


def compare_journals(root):
    before, after = (lines(root / variant / "ci") for variant in ("before", "after"))
    for old, new in zip(before, after, strict=True):
        for key in ("operation", "history_misses", "cache_stats"):
            assert old[key] == new[key], (key, old[key], new[key])
    assert sum(r["cache_stats"]["direct_z3_checks_started"] for r in after) == 80
    for phase in ("before", "after"):
        rows = json.loads((root / phase / "phases.json").read_text())
        for row in rows:
            sample = 9 if row["name"] == "stdlib" else (16 if row["phase"] == "cold" else 32)
            assert len(row["evidence"]) == sample


def compare(baseline, candidate):
    for old, new in zip(baseline, candidate, strict=True):
        for key in ("name", "phase", "version", "stats"):
            assert old[key] == new[key], (key, old[key], new[key])
        assert [(o, c) for o, c, _ in old["evidence"]] == [(o, c) for o, c, _ in new["evidence"]]
        assert old["counts"]["check named signature"] == (
            new["counts"]["check named signature"] + new["counts"]["reuse named signature"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path, nargs="?")
    parser.add_argument("--integrated", action="store_true", help="check current certificate-bearing roots without a historical timing comparison")
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=["file", "sqlite"])
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    root = args.root.resolve() / args.store
    if args.integrated:
        if args.base:
            parser.error("the integrated check takes only the current binary")
        replay(args.candidate.resolve(), root, args.store, True, integrated=True)
        journal = lines(root / "ci")
        assert [r["operation"] for r in journal[5:]] == (
            ["build_verification", "build_verification", "verify_workspace", "verify_workspace", "commit_workspace"] * 2
            + ["verify_workspace", "verify_workspace"])
        assert [r["cache_stats"]["direct_z3_checks_started"] for r in journal[5:]] == [
            3, 0, 3, 0, 0, 4, 0, 1, 0, 0, 0, 0]
        raise SystemExit(0)
    if not args.base:
        parser.error("the paired benchmark requires a base binary")
    for binary in (args.base, args.candidate):
        print(binary, sha256(binary.read_bytes()).hexdigest(), flush=True)
    compare(replay(args.base.resolve(), root / "before", args.store, False),
            replay(args.candidate.resolve(), root / "after", args.store, True))
    compare_journals(root)

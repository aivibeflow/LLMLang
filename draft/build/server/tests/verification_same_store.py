"""Compare exact admission work across preview, commit and restart on Linux."""
import argparse
from collections import Counter
from contextlib import contextmanager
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


def evidence(row, *, integrated=False):
    # Compare only sequence identities across the two packages. The
    # decimal roles belong to stdlib and are pinned separately below.
    routes = {"sequence", "boolean_certificate"} if integrated else {"sequence"}
    return {(e["obligation"], e["context"], e["toolchain"]) for e in row["trace"]["events"]
            if e["route"] in routes}


def check_integrated(row, name, phase):
    # All current package witnesses replay independently, including the
    # trimmed suffix and framing lane. A bounded journal is only a sample.
    history = row["cache_stats"]["verification_runs"]
    package = 56 if name == FRAMING else 14
    assert history["certificates_rechecked"] == history["package_rows"] == package
    # The two scopes of the same wire both require replay. Only the first
    # avoids a distinct solver query.
    assert history["package_solver_checks_avoided"] == history["solver_checks_avoided"] == package - 1
    assert history["local_rows"] == 0
    trace = row["trace"]
    assert trace["unavailable"] == 0
    local = 3 if name == FRAMING or phase == "restart" else 0
    assert trace["dropped"] == (44 if name == FRAMING else 4 + local)
    assert len(evidence(row)) == local
    assert len(evidence(row, integrated=True)) == (32 if name == FRAMING else 11 + local)
    events = Counter((e["route"], e["decision"], e["outcome"]) for e in trace["events"])
    assert events["boolean_certificate", "package", "verified"] == (29 if name == FRAMING else 29 - local)
    assert events["sequence", "local", "verified"] == local
    if name == "stdlib":
        assert events["decimal_certificate", "package", "verified"] == 3
        assert {e["obligation"] for e in trace["events"] if e["route"] == "decimal_certificate"} == {
            "124a166d8602812d8e7a8e4bf15e07d60bd96e4da9ab74c8193b75aaa9e00422",
            "390322a0fa0046073a4123da72bd29d195e82b50d17f7df7b7827d02c583c0ee",
            "f3a5e3df92edad5e01cf7f4a49b9bdb0174f33516d3c51a32206cd9d1ea5d60a",
        }



@contextmanager
def measured_session(binary, state, store, timing, requests):
    with session(binary, state, store) as (client, cpu_ns):
        call = client.call

        def measured(op, args, *, succeeds=True):
            timing.write_text("")
            cpu = cpu_ns()
            start = monotonic_ns()
            reply = call(op, args, succeeds=succeeds)
            wall, cpu = monotonic_ns() - start, cpu_ns() - cpu
            counts, elapsed = Counter(), Counter()
            for event in lines(timing):
                step = event["step"]
                counts[step] += event.get("count", 1)
                elapsed[step] += event["elapsed_ns"]
            requests.append(dict(op=op, succeeds=succeeds, wall_ns=wall, cpu_ns=cpu,
                                 counts=counts, ns=elapsed, version=reply.get("version_hash"),
                                 identities=reply.get("identities")))
            return reply

        with patch.object(client, "call", measured):
            yield client, cpu_ns


def replay(binary, root, store, optimized, *, profile=False, integrated=False):
    root.mkdir(parents=True)
    journal, timing = root / "ci", root / "timing"
    timing.touch()
    phases = []
    requests = []

    def start_session(state):
        if profile:
            return measured_session(binary, state, store, timing, requests)
        return session(binary, state, store)

    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing), LLMLANG_CI_CACHE_JOURNAL=str(journal),
                    LLMLANG_CI_CACHE_TRACE="1"):
        with start_session(root / "control") as (client, _):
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
            if profile:
                wall, cpu = requests[-1]["wall_ns"], requests[-1]["cpu_ns"]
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
                check_integrated(row, name, phase)
            counts, elapsed = Counter(), Counter()
            for event in lines(timing):
                if event["step"] in ("check named signature", "reuse named signature", "encode named signature"):
                    counts[event["step"]] += event["count"]
                    elapsed[event["step"]] += event["elapsed_ns"]
            assert counts["check named signature"] > 0
            if optimized:
                assert counts["reuse named signature"] > 0
            phases.append(dict(name=name, phase=phase, version=ROOTS[name], counts=counts, ns=elapsed,
                               wall_ns=wall, cpu_ns=cpu, evidence=sorted(evidence(row, integrated=integrated)), stats=stats))
            print(root.name, store, name, phase, counts, round(wall / 1e6), flush=True)

        state = root / "state"
        with start_session(state) as (client, cpu_ns):
            for name in ("builtin", "syscalls", "stdlib", FRAMING):
                path = (PROVIDERS if name != FRAMING else PROVIDERS.parents[1]) / name
                assert client.call("import_package", {"path": str(path)})["version_hash"] == ROOTS[name]
                if name in ("stdlib", FRAMING):
                    args = scope(client.call("open_workspace", {"package_name": name}))
                    if profile and name == FRAMING:
                        edited = client.call("apply_change_set", {
                            **args, "idempotency_key": "same-pin",
                            "operations": [{"op": "put_import", "type": "native_package",
                                            "library": "stdlib", "version": ROOTS["stdlib"]}],
                        })
                        assert edited["revision"] == args["expected_revision"] + 1
                        args["expected_revision"] = edited["revision"]
                    for phase in ("cold", "warm", "commit"):
                        check(name, phase, args)
        with start_session(state) as (client, cpu_ns):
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
            if integrated and name == "stdlib":
                # At restart framing is already installed. Its selected-provider
                # checks contribute three additional sequence identities.
                assert cold == warm == commit
                framing = next(p["evidence"] for p in phases if p["name"] == FRAMING and p["phase"] == "restart")
                assert set(warm) < set(restarted) < set(framing)
            else:
                assert cold and set(cold) <= set(warm) and warm == commit == restarted
    (root / "phases.json").write_text(json.dumps(phases, sort_keys=True))
    if profile:
        (root / "requests.json").write_text(json.dumps(requests, sort_keys=True))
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


def compare_parsing(root):
    before, after = (json.loads((root / v / "requests.json").read_text()) for v in ("before", "after"))
    for old, new in zip(before, after, strict=True):
        for key in ("op", "succeeds", "version", "identities"):
            assert old[key] == new[key], key
        a, b = Counter(old["counts"]), Counter(new["counts"])
        for parser, reuse in (("parse signature", "reuse prototype"), ("parse named form", "reuse named form")):
            assert a[parser] == b[parser] + b[reuse], (old["op"], parser, a[parser], b[parser], b[reuse])
        for step in ("validate function", "check named signature", "reuse named signature",
                     "scan dump", "resolved call obligations", "workspace obligations",
                     "workspace validation obligations"):
            assert a[step] == b[step], (old["op"], step, a[step], b[step])
    for step in ("reuse prototype", "reuse named form"):
        assert sum(r["counts"].get(step, 0) for r in after) > 0


def compare(baseline, candidate, *, profile=False):
    for old, new in zip(baseline, candidate, strict=True):
        for key in ("name", "phase", "version", "stats"):
            assert old[key] == new[key], (key, old[key], new[key])
        assert [(o, c) for o, c, _ in old["evidence"]] == [(o, c) for o, c, _ in new["evidence"]]
        if profile:
            assert old["counts"] == new["counts"]
            continue
        assert old["counts"]["check named signature"] == (
            new["counts"]["check named signature"] + new["counts"]["reuse named signature"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path, nargs="?")
    parser.add_argument("--integrated", action="store_true", help="check current certificate-bearing roots without a historical timing comparison")
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=["file", "sqlite"])
    parser.add_argument("--profile-parsing", action="store_true",
                        help="compare two builds with named signature agreement reuse")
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
        assert [r["cache_stats"]["direct_z3_checks_started"] for r in journal[5:]] == [0] * 12
        raise SystemExit(0)
    if not args.base:
        parser.error("the paired benchmark requires a base binary")
    for binary in (args.base, args.candidate):
        print(binary, sha256(binary.read_bytes()).hexdigest(), flush=True)
    profile = args.profile_parsing
    compare(replay(args.base.resolve(), root / "before", args.store, profile, profile=profile),
            replay(args.candidate.resolve(), root / "after", args.store, True, profile=profile),
            profile=profile)
    if profile:
        compare_parsing(root)
    compare_journals(root)

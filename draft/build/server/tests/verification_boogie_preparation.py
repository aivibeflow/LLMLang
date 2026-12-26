"""HTTP MCP scalar preparation under real Boogie and Z3 installations."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
from time import monotonic_ns
from unittest.mock import patch

from unified_cycle_e2e import author
from unified_ordinary_scalar_e2e import PACKAGE, apply, create, operations, stock_calculator
from verification_same_store import lines, session, scope

PREPARE = "prepare Boogie query identities"
STEPS = ("Boogie version", "Z3 version", "fingerprint Boogie's loaded Z3",
         "validate Boogie probe inputs", "fingerprint Boogie toolchain",
         "scalar obligations", "assemble Boogie obligations", "Boogie function obligations",
         PREPARE, "derive Boogie keys and restore receipts")


def replay(binary, root, store):
    root.mkdir(parents=True)
    state, journal, timing = root / "state", root / "ci", root / "time"
    captures = {}

    def request(phase, ws, *, commit=False):
        timing.write_text("")
        op = "commit_workspace" if commit else "verify_workspace"
        start, prior = monotonic_ns(), cpu()
        reply = client.call(op, scope(ws))
        wall, used = monotonic_ns() - start, cpu() - prior
        row = lines(journal)[-1]
        stats = reply["cache_stats"]
        assert row["operation"] == op and row["cache_stats"] == stats
        counts, elapsed = Counter(), Counter()
        for event in lines(timing):
            counts[event["step"]] += event.get("count", 1)
            elapsed[event["step"]] += event["elapsed_ns"]
        events = row["trace"]["events"]
        assert not row["trace"]["dropped"]
        assert counts["Boogie and Z3"] == stats["boogie_batches_started"]
        assert stats["direct_z3_checks_started"] == 0
        if commit:
            result = reply["version_hash"]
        else:
            report = reply["report"]["report"]
            assert reply["report"]["ok"], report
            result = [report["boogie_source_sha256"], report["tools"], report["checks"]]
        captures[phase] = dict(wall=wall, cpu=used, counts=counts, elapsed=elapsed, result=result,
                               stats=stats, events=events)
        print(store, phase, [counts[k] for k in STEPS], stats["boogie_batches_started"],
              stats["verdicts"], round(wall/1e6, 2), round(used/1e6, 2), flush=True)
        return reply

    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing),
                    LLMLANG_CI_CACHE_JOURNAL=str(journal), LLMLANG_CI_CACHE_TRACE="1"):
        with session(binary, state, store) as (client, cpu):
            _, consumer = author(client)
            ws = apply(client, create(client, PACKAGE), "original", operations(stock_calculator()))
            request("cold", ws)
            for i in range(3):
                request(f"warm{i}", ws)
            request("commit", ws, commit=True)
            opened = client.call("open_workspace", {"package_name": consumer["package_name"]})
            request("selected", opened)
            request("selected_warm", opened)
        with session(binary, state, store) as (client, cpu):
            request("restart", client.call("open_workspace", {"package_name": PACKAGE}))
            request("selected_restart", client.call("open_workspace", {"package_name": consumer["package_name"]}))
    (root / "metrics.json").write_text(json.dumps(captures, sort_keys=True))
    return captures


def identities(x):
    return [(e["obligation"], e["context"], e["toolchain"]) for e in x["events"]
            if e["route"] == "boogie_receipt"]


def compare(before, after):
    for phase, a in before.items():
        b = after[phase]
        for key in ("result", "stats"):
            assert a[key] == b[key], (phase, key)
        for step in STEPS:
            if step != PREPARE:
                assert a["counts"].get(step) == b["counts"].get(step), (phase, step)
        for x, y in zip(a["events"], b["events"], strict=True):
            for key in ("route", "decision", "outcome", "obligation"):
                assert x[key] == y[key], (phase, key)
            if x["route"] == "boogie_receipt":
                assert x["context"] != y["context"] and x["toolchain"] != y["toolchain"]
        assert b["counts"].get(PREPARE, 0) == {"cold": 1, "restart": 1, "selected_restart": 2}.get(phase, 0)
        if phase != "cold":
            assert b["stats"]["boogie_batches_started"] == b["stats"]["verdicts"]["misses"] == 0
        assert b["counts"]["Boogie version"] == 1
        assert b["counts"]["Z3 version"] == (2 if phase.startswith("selected") else 1)
        assert identities(b) == identities(after["selected" if phase.startswith("selected") else "cold"])
    assert after["cold"]["counts"]["Boogie function obligations"] == 5
    assert after["cold"]["stats"]["boogie_batches_started"] == 1
    assert not after["restart"]["counts"].get("Boogie function obligations")
    assert after["restart"]["stats"]["generation_disk"]["hits"] >= 5


def controls(binary, root, store):
    # Keep the original installation immutable. Replace only a private copy
    # of the Linux apphost while preserving its ordinary managed deployment.
    root.mkdir(parents=True)
    installed = Path(shutil.which("boogie")).resolve()
    host = root / "boogie"
    shutil.copy2(installed, host)
    (root / ".store").symlink_to(installed.parent / ".store", target_is_directory=True)
    state, journal = root / "state", root / "ci"

    def verify(phase, batches, valid=True):
        reply = client.call("verify_workspace", scope(ws))
        stats = reply["cache_stats"]
        assert reply["report"]["ok"] == valid, phase
        assert stats["boogie_batches_started"] == batches, (phase, stats)
        assert not stats["direct_z3_checks_started"]
        if not valid:
            assert not stats["verdicts"]["hits"]
            assert client.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"
            return
        if phase == "regenerated":
            assert stats["generation_disk"]["misses"] >= 5 and not stats["generation_disk"]["hits"]
        if phase == "changed environment":
            assert stats["generation_disk"]["hits"] >= 5
        keys = identities(lines(journal)[-1]["trace"])
        assert len(keys) == 5
        assert stats["verdicts"]["hits"] == (0 if batches else 5)
        print(store, phase, keys[0], flush=True)
        return keys

    with patch.dict(os.environ, BOOGIE=str(host), LLMLANG_CI_CACHE_JOURNAL=str(journal),
                    LLMLANG_CI_CACHE_TRACE="1"):
        with session(binary, state, store) as (client, _):
            ws = apply(client, create(client, PACKAGE), "original", operations(stock_calculator()))
            cold = verify("cold", 1)
            assert verify("warm", 0) == cold
            original = root / "saved"
            host.rename(original)
            verify("missing", 0, False)
            shutil.copy2(original, host)
            with host.open("ab") as output:
                output.write(b"changed image")
            changed = verify("changed image", 1)
            assert [k[0] for k in changed] == [k[0] for k in cold]
            assert all(x[1] != y[1] and x[2] != y[2] for x, y in zip(changed, cold, strict=True))
            original.replace(host)
            assert verify("restored", 0) == cold
            client.call("commit_workspace", scope(ws))
        for path in (state / "generation-cache").iterdir():
            path.write_bytes(b"bad")
        with session(binary, state, store) as (client, _):
            ws = client.call("open_workspace", {"package_name": PACKAGE})
            assert verify("regenerated", 0) == cold
            for path in (state / "proof-cache").iterdir():
                path.write_bytes(b"bad")
            assert verify("damaged receipts", 1) == cold
        with patch.dict(os.environ, LLMLANG_TEST_PROVER_ENVIRONMENT="other"):
            with session(binary, state, store) as (client, _):
                changed = verify("changed environment", 1)
                assert all(x[0] == y[0] and x[1:] != y[1:] for x, y in zip(changed, cold, strict=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=["file", "sqlite"])
    parser.add_argument("--reverse", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    root = args.root.resolve() / args.store
    pair = [("before", args.base), ("after", args.candidate)]
    results = {key: replay(binary.resolve(), root / key, args.store)
               for key, binary in (reversed(pair) if args.reverse else pair)}
    compare(results["before"], results["after"])
    controls(args.candidate.resolve(), root / "controls", args.store)

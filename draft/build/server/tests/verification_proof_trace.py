"""Focused proof trace validation and paired numeric overhead sample on Linux."""
import argparse
import json
import os
from pathlib import Path
import resource
from statistics import median
from time import monotonic_ns
from unittest.mock import patch

from f80_copysign_target import check_f80_copysign
from mcp_e2e import server, shutdown_suite_daemons
from verification_history_misses import exercise
from verification_reuse_target import check_public_contract_rebind


def read(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def events(entry, route):
    return [event for event in entry["trace"]["events"] if event["route"] == route]


def identity(event):
    return tuple(event[field] for field in ("obligation", "context", "toolchain"))


def sequence(binary, root):
    root.mkdir()
    try:
        exact = exercise(binary, root, False)
    finally:
        shutdown_suite_daemons()
    rows = read(root / "journal.jsonl")
    proofs = [events(row, "sequence")[0] for row in rows]
    assert len({identity(event) for event in proofs}) == 1
    assert identity(proofs[0])[:2] == exact[:2]
    assert [e["decision"] for e in proofs] == ["absent", "local", "receipt", "local", "unadmitted"]
    scopes = [r["trace"]["workspace"] for r in rows]
    assert scopes[0] == scopes[1] == scopes[3] and len(set(scopes)) == 3
    assert [len(events(row, "z3")) for row in rows] == [1, 0, 0, 0, 1]
    assert events(rows[0], "z3")[0]["obligation"] == events(rows[-1], "z3")[0]["obligation"]


def rebind(binary, root):
    root.mkdir()
    journal = root / "journal.jsonl"
    with patch.dict(os.environ, LLMLANG_CI_CACHE_JOURNAL=str(journal)):
        try:
            check_public_contract_rebind(binary, root / "state")
        finally:
            shutdown_suite_daemons()
    rows = read(journal)
    first, rebound, incompatible, changed, warm, tool, restored = [events(r, "floating") for r in rows]
    public = [e for e in rebound if e["decision"] == "public_receipt"]
    assert len(public) == 2 and {e["context"] for e in public}.isdisjoint(e["context"] for e in first)
    assert any(e["outcome"] == "rejected" for e in incompatible)
    assert all(e["decision"] == "miss" for e in changed)
    assert set(map(identity, first)) == set(map(identity, warm)) == set(map(identity, restored))
    assert {identity(e)[:2] for e in tool} == {identity(e)[:2] for e in first}
    assert {e["toolchain"] for e in tool}.isdisjoint(e["toolchain"] for e in first)
    assert all(e["decision"] == "receipt" for e in warm + restored)
    assert all(e["decision"] == "miss" for e in tool)


def check_authoring(certificates, scalar):
    cold, damaged, *_ = read(certificates)
    assert [r["trace"]["intent"] for r in (cold, damaged)] == ["cold", "negative"]
    for row in (cold, damaged):
        assert len(row["trace"]["events"]) == 32 and row["trace"]["dropped"] > 0
    replayed = {identity(e)[:2] for e in events(cold, "boolean_certificate") if e["decision"] == "package"}
    refused = {identity(e)[:2] for e in events(damaged, "sequence") if e["decision"] == "certificate_miss"}
    assert len(replayed) == 2 and replayed == refused
    initial, commit, body, premise, _, opened, changed, *_ = read(scalar)
    assert len(events(initial, "boogie_batch")) == 1 and not events(commit, "boogie_batch")
    assert {e["decision"] for e in events(commit, "boogie_receipt")} == {"receipt"}
    def keys(row):
        return {identity(e) for e in events(row, "boogie_receipt")}
    assert keys(initial) == keys(commit) and keys(initial).isdisjoint(keys(body) | keys(premise))
    assert {k[0] for k in keys(opened)} == {k[0] for k in keys(changed)}
    assert {k[2] for k in keys(opened)}.isdisjoint(k[2] for k in keys(changed))


def cpu():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def numeric(binary, root, enabled):
    root.mkdir()
    journal = root / "journal.jsonl"
    before = cpu()
    start = monotonic_ns()
    with patch.dict(os.environ, LLMLANG_CI_CACHE_JOURNAL=str(journal),
                    LLMLANG_CI_CACHE_TRACE="1" if enabled else "0"):
        try:
            with server(binary, root / "state") as client:
                check_f80_copysign(client)
        finally:
            shutdown_suite_daemons()
    elapsed = (monotonic_ns() - start) / 1e6
    cpu_ms = (cpu() - before) * 1000
    rows = read(journal)
    assert [r["cache_stats"]["direct_z3_checks_started"] for r in rows] == [5, 0, 10]
    if enabled:
        cold, warm, negative = rows
        assert [len(events(r, "z3")) for r in rows] == [5, 0, 10]
        assert all(r["trace"]["dropped"] == r["trace"]["unavailable"] == 0 for r in rows)
        first = {identity(e) for e in events(cold, "floating")}
        assert len(first) == 2 and first == {identity(e) for e in events(warm, "floating")}
        assert {e["decision"] for e in events(warm, "floating")} == {"receipt"}
        rejected = [identity(e) for e in events(negative, "floating") if e["outcome"] == "rejected"]
        assert len(set(rejected)) == 2 and first.isdisjoint(rejected)
        for row in rows:
            wire = json.dumps(row["trace"])
            assert not any(s in wire for s in ("copy_sign", "significand", "(assert", str(root)))
    else:
        assert all("trace" not in r for r in rows)
    return [r["cache_stats"] for r in rows], (elapsed, cpu_ms, journal.stat().st_size)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("--pairs", type=int, default=3)
    parser.add_argument("--authoring", nargs=2, type=Path, metavar=("CERTIFICATES", "SCALAR"))
    args = parser.parse_args()
    if not __debug__ or args.pairs < 1:
        parser.error("requires assertions and at least one pair")
    if args.authoring:
        check_authoring(*args.authoring)
    binary, root = args.binary.resolve(), args.root.resolve()
    root.mkdir(parents=True)
    with patch.dict(os.environ, LLMLANG_CI_CACHE_TRACE="1"):
        sequence(binary, root / "sequence")
        rebind(binary, root / "rebind")
    samples = {"off": [], "on": []}
    for i in range(args.pairs):
        pair = []
        for enabled in ((True, False) if i % 2 else (False, True)):
            label = "on" if enabled else "off"
            counters, measurement = numeric(binary, root / f"{label}-{i}", enabled)
            samples[label].append(measurement)
            pair.append(counters)
        assert pair[0] == pair[1]
    print(json.dumps({k: dict(wall_ms=median(m[0] for m in v), child_cpu_ms=median(m[1] for m in v),
                              bytes=median(m[2] for m in v)) for k, v in samples.items()}))

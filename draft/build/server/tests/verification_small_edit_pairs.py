"""Balanced Linux HTTP MCP comparison of small provider and caller edits."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
from unittest.mock import patch

from mcp_e2e import local, scope
from unified_selected_repin_e2e import (
    BIND, FUNCTION, LINUX, RULE, apply, leaf, opened, pin, publish, stage_caller, update, verify,
)
from verification_same_store import lines, measured_session


def files(state):
    packages = state / "packages"
    result = {str(p.relative_to(packages)): sha256(p.read_bytes()).hexdigest()
              for p in packages.glob("*/@unified/*")
              if p.name not in ("verification_runs.dump", "verification_runs.index.pb")}
    assert len(result) == 70
    return result


def replay(binary, root, store):
    root.mkdir(parents=True)
    timing, journal, state = root / "timing", root / "ci", root / "state"
    timing.touch()
    rows, phases, publications = [], {}, []

    def mark(name):
        phases[name] = len(rows)

    def repin(pending, replacement, previous):
        assert c.call("verify_workspace", scope(pending), succeeds=False)["code"] == "MissingDependency"
        current = apply(c, pending, "repin", pin(replacement))
        verify(c, current)
        committed = publish(c, current)
        assert committed["imports"] != previous["imports"]
        publications.append(files(state))
        return committed

    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing),
                    LLMLANG_CI_CACHE_JOURNAL=str(journal), LLMLANG_CI_CACHE_TRACE="1"):
        with measured_session(binary, state, store, timing, rows) as (c, _):
            mark("initial")
            provider, ids = leaf(c, "adapter", LINUX, 7)
            mark("caller")
            published = publish(c, stage_caller(c, "combined", [(provider, LINUX)]))
            mark("body")
            pending = opened(c, "combined")
            replacement, new_pin = update(c, "adapter", ids, LINUX, "{ return 8i32; }")
            assert replacement["version_hash"] != provider["version_hash"] and new_pin != ids["body"]
            published = repin(pending, replacement, published)
            mark("contract")
            pending = opened(c, "combined")
            stronger = apply(c, opened(c, "adapter"), "strengthen",
                             {**RULE, "rules": [{"kind": "ensures", "predicate": "result >= 2"}]},
                             {**FUNCTION, **LINUX, "provided_contract": local("positive"),
                              "canonical_body": "{ return 8i32; }"},
                             {**BIND, **LINUX, "interface": ids["api"], "expected_implementation": new_pin})
            assert stronger["identities"]["positive"] != ids["positive"]
            assert stronger["identities"]["body"] != new_pin
            strong = publish(c, stronger)
            assert strong["version_hash"] != replacement["version_hash"]
            published = repin(pending, strong, published)
        with measured_session(binary, state, store, timing, rows) as (c, _):
            for phase in ("restart", "warm"):
                mark(phase)
                current = apply(c, opened(c, "combined"), phase, pin(strong))
                verify(c, current)
                assert publish(c, current)["version_hash"] == published["version_hash"]
                assert files(state) == publications[-1]
    result = dict(rows=rows, phases=phases, publications=publications, journal=lines(journal))
    (root / "profile.json").write_text(json.dumps(result, sort_keys=True))
    return result


def run(baseline, candidate, out, store):
    builds = [("before", baseline), ("after", candidate)]
    for i in range(4):
        order = builds if i in (0, 3) else builds[::-1]
        for label, binary in order:
            print(store, i, label, flush=True)
            replay(binary, out / str(i) / label, store)


def compare(a, b):
    assert a["publications"] == b["publications"]
    assert a["phases"] == b["phases"] == dict(initial=0, caller=3, body=7, contract=15, restart=23, warm=27)
    assert len(a["rows"]) == 31
    assert sum(len(r["trace"]["events"]) for r in a["journal"]) == 35
    assert all(not r["cache_stats"]["direct_z3_checks_started"] for r in a["journal"])
    for x, y in zip(a["rows"], b["rows"], strict=True):
        for key in ("op", "succeeds", "identities", "version"):
            assert x[key] == y[key], key
        for key in ("build owner graph", "validate function", "scan dump", "Boogie version",
                    "fingerprint Boogie toolchain", "validate Boogie probe inputs", "Boogie and Z3",
                    "Boogie function obligations", "workspace obligations", "resolved call obligations"):
            assert x["counts"].get(key) == y["counts"].get(key), (key, x["op"])
        counts = Counter(y["counts"])
        assert counts["encode graph function"] == counts["build graph function"] + counts["reuse graph function"]
        if counts["reuse graph function"]:
            assert counts["build graph function"]
    assert [r["cache_stats"]["boogie_batches_started"] for r in a["journal"]] == [
        1, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0]
    for x, y in zip(a["journal"], b["journal"], strict=True):
        for key in ("operation", "cache_stats", "history_misses"):
            assert x[key] == y[key], key
        assert x["trace"]["dropped"] == y["trace"]["dropped"] == 0
        for i, j in zip(x["trace"]["events"], y["trace"]["events"], strict=True):
            # Receipt lookup contexts include the binary fingerprint.
            changes = {"boogie_receipt": {"context", "toolchain"}, "boogie_batch": {"toolchain"}}
            assert i.keys() == j.keys()
            assert {k for k in i if i[k] != j[k]} == changes[i["route"]]


def summarize(root):
    # All durations in summary.json are milliseconds. Counts start with #.
    pairs = []
    for n in range(4):
        a, b = [json.loads((root / str(n) / label / "profile.json").read_bytes())
                for label in ("before", "after")]
        compare(a, b)
        if pairs:
            assert a["publications"] == pairs[0][0]["publications"]
        pairs.append((a, b))
    phases = dict(original=range(15), first=[2], body=range(7, 15), contract=range(15, 23),
                  restart=range(23, 27), warm=range(27, 31), all=range(31))
    report = {}
    for phase, indices in phases.items():
        def metric(row, key):
            if key in ("wall_ns", "cpu_ns"):
                return row[key] / 1e6
            if key.startswith("#"):
                return row["counts"].get(key[1:], 0)
            return row["ns"].get(key, 0) / 1e6

        report[phase] = {}
        for key in ("wall_ns", "cpu_ns", "Boogie and Z3", "Boogie version", "validate Boogie probe inputs",
                    "commit_workspace/persist state", "build owner graph", "encode graph function",
                    "build graph function", "reuse graph function", "#build owner graph", "#validate function",
                    "#Boogie version", "#Boogie and Z3", "#build graph function", "#reuse graph function"):
            values = [[round(sum(metric(run["rows"][i], key) for i in indices), 4)
                       for run in pair] for pair in pairs]
            delta = [round(y - x, 4) for x, y in values]
            report[phase][key.removesuffix("_ns")] = values
            print(root.name, phase, key, *(round(median(col), 3) for col in zip(*values)),
                  "paired changes", delta)
    (root / "summary.json").write_text(json.dumps(report, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    destination = args.root.resolve() / args.store
    run(args.baseline.resolve(), args.candidate.resolve(), destination, args.store)
    summarize(destination)

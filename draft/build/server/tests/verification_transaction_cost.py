"""Paired ordinary MCP import, unchanged transactions and edited provider on Linux."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
from unittest.mock import patch

from verification_same_store import FRAMING, PROVIDERS, ROOTS, scope, lines, measured_session
from verification_live_decode import sources
from unified_selected_repin_e2e import LINUX, leaf, stage_caller, update, pin, apply, publish, verify


def replay(binary, root, store):
    root.mkdir(parents=True)
    timing = root / "timing"
    timing.touch()
    requests = []
    transactions = []
    state = root / "state"
    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing),
                    LLMLANG_CI_CACHE_JOURNAL=str(root / "ci"), LLMLANG_CI_CACHE_TRACE="1"):
        for phases in (("cold", "warm"), ("restart",)):
            with measured_session(binary, state, store, timing, requests) as (c, _):
                if phases[0] == "cold":
                    for name in ("builtin", "syscalls", "stdlib", FRAMING):
                        path = (PROVIDERS if name != FRAMING else PROVIDERS.parents[1]) / name
                        assert c.call("import_package", {"path": str(path)})["version_hash"] == ROOTS[name]
                for phase in phases:
                    ws = c.call("open_workspace", {"package_name": FRAMING})
                    op = dict(op="put_import", type="native_package", library="stdlib", version=ROOTS["stdlib"])
                    staged = apply(c, ws, phase, op)
                    assert staged == apply(c, ws, phase, op)
                    verify(c, staged)
                    committed = publish(c, staged)
                    assert committed["version_hash"] == ROOTS[FRAMING]
                    transactions.append([staged["revision"], staged["identities"], committed["imports"],
                                         committed["version_hash"], committed["package_name"]])
                if phases == ("restart",):
                    args = scope(c.call("open_workspace", {"package_name": FRAMING}))
                    manifest = state / "packages/stdlib/@unified/manifest.pb"
                    original = manifest.read_bytes()
                    try:
                        manifest.write_bytes(original + b"\x78\x01")
                        error = c.call("verify_workspace", args, succeeds=False)
                        assert error["code"] == "ValidationFailed" and "live publication stdlib" in error["message"]
                    finally:
                        manifest.write_bytes(original)
        with measured_session(binary, root / "edit", store, timing, requests) as (c, _):
            provider, ids = leaf(c, "adapter", LINUX, 7)
            published = publish(c, stage_caller(c, "combined", [(provider, LINUX)]))
            pending = c.call("open_workspace", {"package_name": "combined"})
            replacement, new_pin = update(c, "adapter", ids, LINUX, "{ return 8i32; }")
            assert replacement["version_hash"] != provider["version_hash"] and new_pin != ids["body"]
            assert c.call("verify_workspace", scope(pending), succeeds=False)["code"] == "MissingDependency"
            current = apply(c, pending, "repin", pin(replacement))
            verify(c, current)
            assert publish(c, current)["imports"] != published["imports"]
    (root / "transactions.json").write_text(json.dumps(transactions, sort_keys=True))
    (root / "requests.json").write_text(json.dumps(requests, sort_keys=True))


def compare(out):
    old, new = (out / side for side in ("before", "after"))
    assert (old / "transactions.json").read_bytes() == (new / "transactions.json").read_bytes()
    assert sources(old / "state") == sources(new / "state")
    for a, b in zip(lines(old / "ci"), lines(new / "ci"), strict=True):
        for key in ("operation", "cache_stats", "history_misses"):
            assert a[key] == b[key], (key, a[key], b[key])
        assert a["trace"]["dropped"] == b["trace"]["dropped"]
        for x, y in zip(a["trace"]["events"], b["trace"]["events"], strict=True):
            # Receipt lookups include the binary fingerprint in their context.
            # The actual Boogie batch and sequence contexts must match.
            expected = {
                "boogie_receipt": {"toolchain", "context"},
                "boogie_batch": {"toolchain"},
                "sequence": {"toolchain"},
                "z3": set(),
            }[x["route"]]
            assert x.keys() == y.keys()
            assert {k for k in x if x[k] != y[k]} == expected, (a["operation"], x, y)
    before, after = (json.loads((p / "requests.json").read_text()) for p in (old, new))
    for a, b in zip(before, after, strict=True):
        for key in ("op", "succeeds", "identities", "version"):
            assert a[key] == b[key], (key, a[key], b[key])
        for step in ("resolved call obligations", "workspace obligations", "workspace validation obligations",
                     "validate function", "scan dump"):
            assert a["counts"].get(step) == b["counts"].get(step), (a["op"], step)
    assert len(before) == len(after) == 36
    for start, end, label in [(0, 4, "imports"), (4, 9, "cold"), (9, 14, "warm"),
                              (14, 19, "restart"), (21, None, "edit")]:
        for name, data in [("before", before), ("after", after)]:
            rows = data[start:end]
            counts = sum((Counter(r["counts"]) for r in rows), Counter())
            print(out.name, label, name, len(rows),
                  *(round(sum(r[k] for r in rows) / 1e9, 3) for k in ("cpu_ns", "wall_ns")),
                  *(counts[k] for k in ("build owner graph", "validate function",
                                        "build graph function", "reuse graph function")))
    assert sum(r["counts"].get("reuse graph function", 0) for r in after) > 0
    assert sum(r["counts"].get("build owner graph", 0) for r in after[:4]) < sum(
        r["counts"].get("build owner graph", 0) for r in before[:4])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("--reverse", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    out = args.root.resolve() / args.store
    builds = [(args.baseline, "before"), (args.candidate, "after")]
    if args.reverse:
        builds.reverse()
    for binary, label in builds:
        replay(binary.resolve(), out / label, args.store)
    compare(out)

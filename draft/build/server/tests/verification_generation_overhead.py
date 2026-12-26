"""Compare request-local lookup costs with equal proof and generation counters."""
import argparse
from collections import Counter
from contextlib import ExitStack
import json
from pathlib import Path
import shutil
from statistics import median
from time import monotonic_ns

from verification_live_decode import sources
from verification_same_store import compare_journals, lines, replay, scope, session


def metrics(root):
    requests = json.loads((root / "requests.json").read_bytes())
    phases = json.loads((root / "phases.json").read_bytes())
    assert len(requests) == 31 and len(phases) == 8
    elapsed = sum((Counter(r["ns"]) for r in requests), Counter())
    counts = sum((Counter(r["counts"]) for r in requests), Counter())
    for family, pair in (("sequence conditions", (472, 51)), ("provider conditions", (63, 6)),
                         ("record result", (6, 1))):
        assert (counts["request " + family], counts["derive " + family]) == pair
    result = {key: sum(r[key] for r in requests) for key in ("wall_ns", "cpu_ns")}
    for phase in ("cold", "warm", "commit", "restart"):
        for key in ("wall_ns", "cpu_ns"):
            result[phase + " " + key] = sum(r[key] for r in phases if r["phase"] == phase)
    result["signature lookup"] = elapsed["encode named signature"] + elapsed["compare named signature"]
    for label in ("request sequence conditions", "request provider conditions", "request record result",
                  "read receipt", "decode receipt", "validate function", "compare function",
                  "check named signature", "content digest", "generator input digest"):
        result[label] = elapsed[label]
    print(root, {k: round(v / 1e6, 3) for k, v in result.items()})
    return requests


def compare(root):
    before, after = (root / label for label in ("before", "after"))
    assert sources(before / "state") == sources(after / "state")
    compare_journals(root)
    for a, b in zip(lines(before / "ci"), lines(after / "ci"), strict=True):
        # A Boogie receipt context is the local key including the
        # renderer-bound toolchain. It must change across these builds.
        for key in ("dropped", "unavailable"):
            assert a["trace"][key] == b["trace"][key]
        for x, y in zip(a["trace"]["events"], b["trace"]["events"], strict=True):
            for key in ("route", "obligation", "decision", "outcome"):
                assert x[key] == y[key], key
            if x["route"] == "boogie_receipt":
                assert x["toolchain"] != y["toolchain"] and x["context"] != y["context"]
            else:
                assert x["context"] == y["context"]
    for a, b in zip(metrics(before), metrics(after), strict=True):
        for key in ("op", "succeeds", "version", "identities"):
            assert a[key] == b[key]
        for key in ("check named signature", "reuse named signature", "validate function", "scan dump",
                    "resolved call obligations", "workspace obligations", "workspace validation obligations",
                    "request sequence conditions", "derive sequence conditions", "request provider conditions",
                    "derive provider conditions", "request record result", "derive record result"):
            assert a["counts"].get(key, 0) == b["counts"].get(key, 0), key


def warm(root, store, pair):
    """Alternate build order on one CPU, without timing journals or compilation."""
    with ExitStack() as stack:
        servers = []
        for label, binary in pair:
            state = root / "warm" / label
            shutil.copytree(root / label / "state", state)
            client, cpu = stack.enter_context(session(binary.resolve(), state, store))
            args = scope(client.call("open_workspace", {"package_name": "stdlib"}))
            servers.append((client, cpu, args))
        rows = []
        for iteration in range(7):
            stats = []
            for index in ([0, 1] if iteration % 2 == 0 else [1, 0]):
                client, cpu, args = servers[index]
                start_cpu, start_wall = cpu(), monotonic_ns()
                reply = client.call("verify_workspace", args)
                wall, server = monotonic_ns() - start_wall, cpu() - start_cpu
                assert reply["report"]["ok"]
                counters = reply["cache_stats"]
                if iteration:
                    assert counters["direct_z3_checks_started"] == counters["boogie_batches_started"] == 0
                    rows.append((index, wall / 1e6, server / 1e6))
                stats.append(counters)
                print(store, iteration, pair[index][0], wall / 1e6, server / 1e6,
                      counters["direct_z3_checks_started"], flush=True)
            assert stats[0] == stats[1]
        for index in (0, 1):
            print(store, pair[index][0], "median ms",
                  *[median(r[k] for r in rows if r[0] == index) for k in (1, 2)])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("--reverse", action="store_true")
    parser.add_argument("--warm-only", action="store_true", help="reuse a completed pair on copied stores")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    root = args.root.resolve() / args.store
    pair = [("before", args.baseline), ("after", args.candidate)]
    if args.warm_only:
        warm(root, args.store, pair)
        raise SystemExit
    for label, binary in (reversed(pair) if args.reverse else pair):
        replay(binary.resolve(), root / label, args.store, True, profile=True)
    compare(root)

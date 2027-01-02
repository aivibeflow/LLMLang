"""Post-run archive arithmetic only. Neither host nor checker is imported."""

from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
from statistics import median
import json

raw = Path(__file__).resolve().parent / "raw"
meta = json.loads((raw / "run.json").read_bytes())
assert meta["revision"] == "2d39b2d52a74862890b31a5c8e3a61b14f2d16fc"
assert len(meta["runs"]) == 3
for cmd in meta["runs"]:
    assert cmd["exit"] == 0 and not (raw / cmd["stderr"]).stat().st_size
    for file, digest in cmd["sha256"].items():
        assert sha256((raw / file).read_bytes()).hexdigest() == digest


def rows(name):
    return list(map(json.loads, (raw / (name + ".jsonl")).read_bytes().splitlines()))


def add(target, values):
    for j, value in enumerate(values):
        target[j] += value


receipts = rows("checks")
assert len(receipts) == 52
assert len({r["control"] for r in receipts[32:]}) == 20
cost = defaultdict(lambda: [0]*5)
counts = Counter()
pairs = {}
semantic = {}
for run in ("first", "clean"):
    data = rows(run)
    assert len(data) == 1618 and data[-1] == {"removed": True}
    assert data[0]["run"] == run
    source = data[0]["source"]
    assert source["revision"] == meta["revision"]
    for file, digest in source["hashes"].items():
        assert sha256((raw.parent / file).read_bytes()).hexdigest() == digest
    for pos in range(1, len(data)-1, 101):
        header, *ops, footer = data[pos:pos+101]
        b, mode = header["block"], header["mode"]
        live = {e[1]: e[2] for e in header["setup"]}
        counts["active"] += len(live)
        by_phase = defaultdict(lambda: [0]*5)
        launched = []
        for i, r in enumerate(ops):
            assert r["index"] == i
            req = r["request"]
            ref = [req, r["result"]]
            assert semantic.setdefault(i, ref) == ref
            if req[0] == "bind":
                phase = "update"
            elif req[4] == "w":
                phase = "rights"
            elif req[3] == "guest":
                phase = "guest"
            elif i < 8:
                phase = "cold"
            elif i >= 20 and i % 20 < 4:
                phase = "invalid"
            else:
                phase = "warm"
            counts[r["result"][0]] += 1
            counts["evicted"] += r["evicted"]
            starts = packets = 0
            for event in r["log"]:
                kind, role, pid = event[:3]
                if kind == "start":
                    assert role not in live and pid not in live.values()
                    launched.append(role)
                    live[role] = pid
                    starts += 1
                    packets += 1
                else:
                    assert kind == "rpc" and live[role] == pid
                    packets += 2
            elapsed = r["end"] - r["begin"]
            assert elapsed == r["ns"] and elapsed > 0
            values = [1, int(r["hit"]), starts, packets, elapsed]
            add(by_phase[phase], values)
            add(cost[mode, phase], values)
            add(cost[mode, "all"], values)
        assert launched == ["direct", "archive", "filtered"]
        assert footer["exits"] == [[k, v, 0] for k, v in live.items()]
        assert receipts[(pos-1)//101 + (16 if run == "clean" else 0)] == dict(
            run=run, block=b, mode=mode, costs=by_phase)
        pairs[run, b, mode] = [sum(x[j] for x in by_phase.values()) for j in (3, 4)]
assert len(pairs) == 32
print(counts)
for mode in ("C0", "D0", "C1", "D1"):
    for phase in ("cold", "warm", "invalid", "guest", "rights", "update", "all"):
        print("| " + " | ".join(map(str, [mode, phase, *cost[mode, phase]])) + " |")
for a, b in [("D0", "C0"), ("D1", "C1"), ("C1", "C0"), ("D1", "D0")]:
    for col in (0, 1):
        diffs = [pairs[run, block, a][col] - pairs[run, block, b][col]
                 for run in ("first", "clean") for block in range(4)]
        print(a, "-", b, ("packets", "ns")[col], diffs, median(diffs), min(diffs), max(diffs))

"""Reconstruct the prospective requests, check certificates, then price matched calls."""
from copy import deepcopy
from hashlib import sha256
from itertools import product
from pathlib import Path
from random import Random
from statistics import median
import gzip
import json
import sys

if not __debug__:
    raise RuntimeError("checks require assertions")

PIN = "468841c37bc953d4afc3a7e1686ab821306dd6fc"


def roster():
    for domains in [((0, 1, -1), (0, 2, -2)), ((-1, 1), (-2, 2), (-3, 3))]:
        clauses = [[v for v in row if v] for row in product(*domains)]
        for mask in range(2 ** len(clauses)):
            yield len(domains), [c for i, c in enumerate(clauses) if mask & (1 << i)]
    yield 0, []
    yield 0, [[]]
    yield 1, [[1, 1], [-1]]
    yield 3, [[1, 2, 3], [1, 2, -3], [1, -2, 3], [1, -2, -3]]
    yield 4, [[1, 2, -2], [1, 3, 4], [1, 3, -4]]


def rup(db, clause):
    # Simultaneous unit propagation on sets, starting from the negated claim.
    assigned = {-x for x in clause}
    while True:
        active = [set(c) - {-v for v in assigned} for c in db if assigned.isdisjoint(c)]
        if any(not c for c in active):
            return True
        units = {next(iter(c)) for c in active if len(c) == 1}
        if not units:
            return False
        if any(-x in units for x in units):
            return True
        assigned.update(units)


def check(rows):
    cases = list(roster())
    count = len(cases)
    assert len(rows) == 13 * count + 1
    sat = []
    events = evictions = 0
    for j, (n, original) in enumerate(cases):
        row = rows[j]
        assert row[:4] == ["solve", j, n, original] and len(row) == 9
        models = [bits for bits in product([False, True], repeat=n)
                  if all(any(bits[abs(x)-1] == (x > 0) for x in c) for c in original)]
        sat.append(bool(models))
        for model in row[4:7]:
            if not models:
                assert model is None
            else:
                assert type(model) is list and all(type(x) is bool for x in model)
                assert tuple(model) in models
        history, cert = row[7:]
        assert cert == [e[1] for e in history] + ([] if models else [[]])
        db = original
        prior = []
        for trail, clause, keep, installed in history:
            events += 1
            assert trail and len(set(trail)) == len(trail)
            assert set(trail) <= set(range(1, n+1))
            assert keep == trail[:len(keep)] and keep != trail
            assert clause == [trail[-1]] + keep[::-1]
            assert all(any(m[i-1] for i in clause) for m in models)
            assert all(any(m[i-1] for i in trail) for m in models)
            assert rup(db, clause)
            assert not any(set(c) <= set(clause) for c in db)
            db = [clause] + [c for c in db if not set(clause) <= set(c)]
            assert db == installed
            evictions += sum(c not in db for c in prior)
            prior = [clause] + [c for c in prior if c in db]
        if not models:
            assert rup(db, [])
        if j == 771:
            assert cert == [[2, 1], [1]] and db == [[1]]
        if j == 772:
            assert history[0][:3] == [[1, 2, 3], [3, 1], [1]]
    assert evictions >= 1
    assert rows[-1] == ["limit", [[1, 2], [1, -2]], 0, "UNKNOWN", [True, False]]
    times = []
    for p in range(4):
        calls = []
        for j in range(count):
            item = [0, 0, 0]
            for k in range(3):
                route = (max(0, p-1) + k) % 3
                entry = rows[count + (p*count+j)*3+k]
                assert entry[:-1] == ["time", j, p, route, sat[j]]
                assert type(entry[-1]) is int and entry[-1] >= 0
                item[route] = entry[-1]
            calls.append(item)
        times.append(calls)
    return {"sat": sum(sat), "unsat": count-sum(sat), "learned": events,
            "evicted_learned": evictions}, times


def costs(times):
    groups = {"two": (0, 512), "three": (512, 768), "controls": (768, 773), "all": (0, 773)}
    output = {}
    for name, (a, b) in groups.items():
        totals = [[sum(t[r] for t in run[a:b]) for r in range(3)] for run in times]
        deltas = [median(run[i][2]-run[i][1] for run in times[1:]) for i in range(a, b)]
        rng = Random(41033)
        boot = sorted(sum(rng.choices(deltas, k=len(deltas))) / len(deltas) for _ in range(2000))
        output[name] = {"calls_per_route_per_pass": b-a,
                        "measured_total_ns": [sum(pair) for pair in zip(*totals[1:])], "totals_ns_including_warmup_first": totals,
                        "optimized_minus_cdcl_total_ns": [z-y for _, y, z in totals[1:]],
                        "mean_paired_median_delta_ns": round(sum(deltas)/len(deltas), 2),
                        "resampled_input_range_ns": [round(boot[i], 2) for i in (49, 1949)]}
    return output


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def load(directory):
    binding = json.loads((directory / "binding.json").read_text())
    proof = json.loads((directory / "proof.json").read_text())
    raw = gzip.decompress((directory / "raw.jsonl.gz").read_bytes())
    assert binding == {"protocol": PIN, "producer": digest(Path("collect.py")),
                       "proof": digest(directory / "proof.json"), "status": 0,
                       "command": ["lean", "--run", "Main.lean"], "stdout": sha256(raw).hexdigest()}
    assert proof["protocol"] == PIN
    assert proof["lean"] == "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
    assert proof["leanchecker"] == "2b2ff08805ace61c935b023f8114ac3f7f1d3bc79cb4e8c47ef7801a5af58798"
    modules = ["../SAT-EXECUTABLE-01/Search", "../SAT-CDCL-01/CDCL", "../SAT-CDCL-01/Watches",
               "Scheduled", "Certificates", "Main"]
    assert proof["sources"] == {Path(p).name: digest(Path(p + ".lean")) for p in modules}
    for path in modules[:-1]:
        module = Path(path).name
        code, lines, artifact, replay, log = proof[module]
        assert code == replay == 0 and len(artifact) == 64 and log == ["replaying " + module]
        assert lines and all(l.endswith(("[propext, Classical.choice, Quot.sound]",
                                          "[propext, Quot.sound]")) for l in lines)
    assert len(proof["Scheduled"][1]) == 12 and len(proof["Certificates"][1]) == 2
    for name, line in [("priority", 55), ("deletion", 123), ("descent", 216)]:
        _, code, log = proof[name]
        assert code == 1 and log[0].startswith(f"Wrong.lean:{line}:") and "error:" in log[0]
    return [json.loads(line) for line in raw.splitlines()]


def controls(rows):
    def reject(changed):
        try:
            check(changed)
        except AssertionError:
            return
        raise AssertionError("accepted altered evidence")

    def replace(i, path, value):
        changed = rows.copy()
        changed[i] = deepcopy(rows[i])
        target = changed[i]
        for key in path[:-1]:
            target = target[key]
        target[path[-1]] = value
        reject(changed)

    reject(rows[1:])
    reject([rows[0]] + rows)
    reject([rows[1], rows[0]] + rows[2:])
    replace(0, [3], [[]])
    replace(0, [6], None)
    replace(4, [6], [False, True])
    replace(772, [7, 0, 1], [1])
    replace(1, [8], [])
    replace(772, [7, 0, 2], [])
    replace(771, [7, 1, 3], rows[771][7][0][3])
    replace(773, [4], False)
    # Coherent false claim must fail even if proof and event agree.
    wrong = rows.copy()
    wrong[772] = deepcopy(rows[772])
    wrong[772][7][0][1] = wrong[772][8][0] = [3]
    wrong[772][7][0][2] = []
    reject(wrong)
    assert not rup(rows[772][3], [3])
    assert not rup(rows[772][3], [])


def stable(rows):
    return [r[:-1] if r[0] == "time" else r for r in rows]


if __name__ == "__main__":
    observed = load(Path(sys.argv[1]))
    totals, timings = check(observed)
    controls(observed)
    pilot = [json.loads(line) for line in gzip.decompress(Path("development.jsonl.gz").read_bytes()).splitlines()]
    assert stable(pilot) == stable(observed)
    pilot_totals, pilot_times = check(pilot)
    assert pilot_totals == totals
    if len(sys.argv) > 2:
        original = load(Path(sys.argv[2]))
        assert stable(observed) == stable(original)
        assert digest(Path(sys.argv[1]) / "proof.json") == digest(Path(sys.argv[2]) / "proof.json")
    print(json.dumps({"counts": totals, "timing": costs(timings), "development": costs(pilot_times)}, indent=2, sort_keys=True))

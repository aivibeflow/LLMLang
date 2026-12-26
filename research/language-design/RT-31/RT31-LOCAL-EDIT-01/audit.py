"""Reconstruct the exact roster, strict verdicts, costs and paired contrasts."""
from itertools import combinations, product
import json
from pathlib import Path
import sys
import time

from run import HERE, b, digest, encode, execute, plan, setup


def grade(e, roster, records, replay=False):
    results = []
    for (slot, data, case), row in zip(roster, records, strict=True):
        obs = row.copy()
        output, status, wall, cpu = (obs.pop(key) for key in ("output", "status", "wall_ns", "cpu_us"))
        assert obs == slot and 0 < wall and 0 < cpu
        assert status in ("ok", "timeout", "cap", "crash")
        if status == "ok":
            assert wall <= 10**10 and len(output.encode()) + 1 <= 512
        if replay:
            repeat = execute(data)
            assert (repeat["output"], repeat["status"]) == (output, status)
        verdict = b.parse_and_grade(e, slot["profile"], case, output.encode()) if status == "ok" else {"status": status}
        results.append(verdict)
    return results


def summarize(records, results):
    costs, outcomes = {}, {}
    for p in b.PROFILES:
        subset = [(r, v) for r, v in zip(records, results, strict=True) if r["profile"] == p]
        success = {r["index"]: int(v["status"] == "accepted") for r, v in subset if r["family"] != "unsupported"}
        outcomes[p] = success
        costs[p] = dict(accepted=sum(success.values()), supported=len(success),
                        unsupported_correct=sum(v["status"] == "unsupported" for r, v in subset),
                        input_bytes=sum(len(encode(r["prompt"])) for r, v in subset),
                        output_bytes=sum(len(r["output"].encode()) for r, v in subset),
                        wall_ns=sum(r["wall_ns"] for r, v in subset),
                        cpu_us=sum(r["cpu_us"] for r, v in subset))
    pairs = {}
    if records[0]["phase"] == "heldout":
        families = {}
        for r in records:
            if r["family"] != "unsupported":
                families.setdefault(r["family"], set()).add(r["index"])
        assert len(families) == 4 and all(len(group) == 2 for group in families.values())
        for left, right in combinations(b.PROFILES, 2):
            d = {i: outcomes[right][i] - flag for i, flag in outcomes[left].items()}
            totals = [sum(d[i] for i in group) for group in families.values()]
            distribution = sorted(sum(a)/8 for a in product(totals, repeat=4))
            pairs[right+" minus "+left] = dict(delta=sum(d.values())/8,
                                               interval=[distribution[6], distribution[249]],
                                               losses=[i for i in d if d[i] < 0],
                                               gains=[i for i in d if d[i] > 0])
    return dict(costs=costs, qualified=all(c["accepted"] > 0 for c in costs.values()),
                contrasts=pairs, verdicts=results)


def audit(phase, replay=False):
    raw = (HERE / (phase+".json")).read_bytes()
    records = [json.loads(line) for line in raw.splitlines()]
    with setup() as engine:
        roster = list(plan(engine, phase))
        t = time.monotonic_ns()
        results = grade(engine, roster, records)
        timing = time.monotonic_ns() - t
        if replay:
            assert results == grade(engine, roster, records, True)
    return dict(raw=digest(raw), **summarize(records, results)), timing


def main():
    phase, op = sys.argv[1:]
    path = HERE / ("selection.json" if phase == "development" else "results.json")
    summary, ns = audit(phase, op == "verify")
    if op == "freeze":
        with path.open("x") as f:
            print(json.dumps(dict(summary, grading_ns=ns), indent=2), file=f)
    else:
        frozen = json.loads(path.read_bytes())
        assert op == "verify" and frozen.pop("grading_ns") > 0 and summary == frozen
    print(summary["costs"], summary["contrasts"])


if __name__ == "__main__":
    main()

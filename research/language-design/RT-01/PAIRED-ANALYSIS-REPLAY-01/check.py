"""Rehearse paired trial admission and uncertainty on invented public-fixture outcomes."""

from collections import Counter
from copy import deepcopy
from fractions import Fraction
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import random
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "c85c8a892d035670601ee456259013083dc5a555"
PROTOCOL = "agent-test-tasks/PROTOCOL.md"
TRACE = "agent-test-tasks/trace.py"
ROSTER = "research/language-design/RT-01/PUBLIC-CALIBRATION-ROSTER-01/evidence.json"
ARMS = "baseline", "intervention"
STUDY = "synthetic-paired-accounting-v1"
LIMITS = {"iterations": 2, "tokens": 100, "elapsed_ms": 1000, "cost_usd_micros": 1000}


def sha(data):
    """Identify frozen bytes without using path or version labels as substitutes."""
    return sha256(data).hexdigest()


def encoded(value):
    """Serialize the study card and invented identities consistently."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def check(ok, reason):
    """Refuse rather than score a detached claim or unmatched pair."""
    if not ok:
        raise ValueError(reason)


def pinned(path):
    """Read one unchanged input against the selected repository revision."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
    check(data == (ROOT / path).read_bytes(), f"changed source: {path}")
    return data


def card(inputs, fixtures):
    """Freeze the task bytes, budgets, and randomization before building a trace."""
    public = json.loads(inputs[ROSTER])["assignments"]
    tasks = {}
    for task in fixtures["clusters"]:
        item = public[task]
        brief = pinned(item["brief"])
        check(sha(brief) == item["brief_sha256"], "public roster does not match task")
        tasks[task] = {"brief": item["brief"], "sha256": sha(brief)}
    return {
        "study": STUDY,
        "fixture": "public-accounting-only",
        "contrast": fixtures["contrast"],
        "endpoint": "single schema-1 synthetic verdict for both arms",
        "limits": LIMITS,
        "replicates": fixtures["replicates_per_variant"],
        "randomization": "fixed alternating arm order across task indexes and replicates",
        "tasks": tasks,
        "analysis_seed": fixtures["bootstrap_seed"],
        "draws": fixtures["bootstrap_draws"],
    }


def assignments(plan):
    """Build the exact expected start record for every trial identifier."""
    expected = {}
    plan_pin = sha(encoded(plan))
    for task_index, (task, brief) in enumerate(sorted(plan["tasks"].items())):
        for replicate in range(1, plan["replicates"] + 1):
            order = ARMS if (task_index + replicate) % 2 else tuple(reversed(ARMS))
            for arm in order:
                run_id = f"{STUDY}-{task}-{replicate}-{arm}"
                pins = {name: sha(f"{STUDY}/{name}".encode()) for name in
                        ("baseline", "prompt", "tools", "environment", "oracle", "pricing")}
                pins.update(plan=plan_pin, task=brief["sha256"],
                            instructions=sha(f"{STUDY}/instruction/{arm}".encode()))
                expected[run_id] = {
                    "event": "start", "seq": 0, "elapsed_ms": 0, "run_id": run_id,
                    "schema": 1, "study_id": plan["study"], "arm": arm, "language": "llmlang",
                    "task_id": task, "replicate": replicate,
                    "manifest": {"model": "fixture-only", "reasoning": "fixture-only",
                                 "seed": 10 * task_index + replicate, "limits": plan["limits"],
                                 "sha256": pins},
                }
    return expected


def events(start, status, cost):
    """Build accounting-only trace input for the existing trace reducer."""
    run_id = start["run_id"]
    rows = [deepcopy(start)]

    def append(event, **fields):
        """Add an invented fixed clock increment for schema testing."""
        seq = len(rows)
        rows.append(dict(event=event, run_id=run_id, seq=seq, elapsed_ms=seq * 10, **fields))

    append("model", phase="author", iteration=1, latency_ms=1,
           tokens={"input": 4, "cached_input": 0, "output": 2, "reasoning": 0},
           cost_usd_micros=cost)
    judged = status in {"accepted", "rejected"}
    fields = {key: "unknown" for key in ("behavior", "regression", "scope", "obligations")}
    candidate = report = None
    if judged:
        append("tool", phase="judge", tool="fixture_oracle", outcome="ok", diagnostic=None,
               latency_ms=1, cost_usd_micros=0)
        candidate = sha(f"{run_id}/invented-candidate".encode())
        report = sha(encoded([run_id, status, candidate]))
        fields = dict.fromkeys(fields, "pass")
        if status == "rejected":
            fields["behavior"] = "fail"
    append("end", status=status, candidate_sha256=candidate, report_sha256=report, checks=fields)
    return rows


def admit(expected, traces, validate):
    """Check the full frozen roster and exact pair conditions before aggregation."""
    seen = {}
    for trace in traces:
        check(trace and isinstance(trace[0], dict), "missing start")
        start = trace[0]
        run_id = start.get("run_id")
        check(run_id in expected, "unscheduled trial")
        check(run_id not in seen, "duplicate trial")
        check(expected[run_id] == start, "frozen trial binding changed")
        seen[run_id] = validate(trace)
    check(seen.keys() == expected.keys(), "missing scheduled trial")
    groups = {}
    for trial in seen.values():
        groups.setdefault(trial["task_id"], {}).setdefault(trial["arm"], []).append(trial)
    return [tuple((trial["status"] == "accepted", trial["cost_usd_micros"])
                  for arm in ARMS for trial in sorted(groups[task][arm], key=lambda t: t["replicate"]))
            for task in sorted(groups)]


def metrics(clusters):
    """Calculate acceptance difference and a ratio of pooled arm costs per change."""
    by_arm = [[], []]
    for cluster in clusters:
        middle = len(cluster) // 2
        by_arm[0].extend(cluster[:middle])
        by_arm[1].extend(cluster[middle:])
    counts = tuple(sum(accepted for accepted, _ in arm) for arm in by_arm)
    charges = tuple(None if any(cost is None for _, cost in arm) else sum(cost for _, cost in arm)
                    for arm in by_arm)
    costs = tuple(Fraction(charge, count) if charge is not None and count else None
                  for charge, count in zip(charges, counts, strict=True))
    delta = Fraction(counts[1], len(by_arm[1])) - Fraction(counts[0], len(by_arm[0]))
    ratio = costs[1] / costs[0] if costs[1] is not None and costs[0] else None
    return {"assigned": tuple(map(len, by_arm)), "accepted": counts, "total_cost": charges,
            "cost_per_accepted": costs, "acceptance_delta": delta, "cost_ratio": ratio}


def exact_oracle(values):
    """Compute the same estimands from raw cells by independent arm tallies."""
    arms = [[entry for group in values for entry in group[arm]] for arm in ARMS]
    (nc, ni) = [sum(status == "accepted" for status, _ in arm) for arm in arms]
    totals = [sum(cost for _, cost in arm) if all(cost is not None for _, cost in arm) else None
              for arm in arms]
    left, right = totals
    ratio = Fraction(right * nc, left * ni) if left and right is not None and nc and ni else None
    return Fraction(ni * len(arms[0]) - nc * len(arms[1]), len(arms[0]) * len(arms[1])), ratio


def interval(values, count):
    """Return nearest-rank equal-tail bounds over defined values."""
    ordered = sorted(v for v in values if v is not None)
    size = len(ordered)

    def quantile(percentile):
        """Select the least rank with cumulative mass at the requested quantile."""
        return str(ordered[(size * percentile + 999) // 1000 - 1])

    return {"defined": size, "undefined": count - size,
            "percentile_95_conditional": [quantile(25), quantile(975)] if size else None}


def replay(clusters, plan, fixture_values):
    """Replay all possible small-cluster draws and the fixed 10,000-draw analysis."""
    indices = range(len(clusters))
    raw = [fixture_values[task] for task in sorted(fixture_values)]
    outcomes = {}
    for draw in product(indices, repeat=len(clusters)):
        measured = metrics([clusters[i] for i in draw])
        pair = measured["acceptance_delta"], measured["cost_ratio"]
        check(pair == exact_oracle([raw[i] for i in draw]), "independent draw disagreement")
        outcomes[draw] = pair
    check(len(outcomes) == 256 and sum(ratio is None for _, ratio in outcomes.values()) == 31,
          "changed finite oracle")
    rng = random.Random(plan["analysis_seed"])
    histogram = Counter(tuple(rng.randrange(len(clusters)) for _ in clusters)
                        for _ in range(plan["draws"]))
    draws = [outcomes[draw] for draw, count in histogram.items() for _ in range(count)]
    check(len(draws) == plan["draws"], "draw count")
    return {"exact_ordered_draws": len(outcomes), "exact_undefined_cost_draws": 31,
            "draw_histogram": {"".join(map(str, draw)): count for draw, count in sorted(histogram.items())},
            "acceptance_delta": interval([delta for delta, _ in draws], len(draws)),
            "cost_ratio": interval([ratio for _, ratio in draws], len(draws))}


def controls(expected, traces, validate, original):
    """Discriminate roster violations and undefined costs from valid failed trials."""
    failures = {}

    def refuse(name, input_rows, reason):
        """Verify the precise rejection class before recording it."""
        try:
            admit(expected, input_rows, validate)
        except ValueError as exc:
            check(str(exc) == reason, f"unexpected rejection for {name}: {exc}")
            failures[name] = reason
        else:
            raise ValueError(f"mutation was admitted: {name}")

    refuse("missing_pair_arm", traces[1:], "missing scheduled trial")
    refuse("duplicate", [*traces, traces[0]], "duplicate trial")
    for path in ("task", "oracle", "instructions"):
        modified = deepcopy(traces)
        modified[0][0]["manifest"]["sha256"][path] = "f" * 64
        refuse(f"changed_{path}_pin", modified, "frozen trial binding changed")
    modified = deepcopy(traces)
    modified[0][0]["manifest"]["limits"]["iterations"] += 1
    refuse("changed_budget", modified, "frozen trial binding changed")
    modified = deepcopy(traces)
    modified[0][0]["arm"] = "unexpected-arm"
    refuse("changed_arm", modified, "frozen trial binding changed")
    modified = deepcopy(traces)
    modified[0] = events(modified[0][0], "rejected", 100)[:-1]
    refuse("missing_terminal", modified, "missing end")

    reversed_result = metrics(admit(expected, list(reversed(traces)), validate))
    check(reversed_result == original, "reordering changed results")
    changed = deepcopy(traces)
    missing = next(trace for trace in changed if trace[-1]["status"] == "rejected")
    missing[1]["cost_usd_micros"] = None
    missing_cost = metrics(admit(expected, changed, validate))
    check(missing_cost["acceptance_delta"] == original["acceptance_delta"] and missing_cost["cost_ratio"] is None,
          "missing cost was silently treated as priced")
    zero_cost = deepcopy(traces)
    for trace in zero_cost:
        if trace[0]["arm"] == ARMS[0]:
            trace[1]["cost_usd_micros"] = 0
    free_baseline = metrics(admit(expected, zero_cost, validate))
    check(free_baseline["cost_per_accepted"][0] == 0 and free_baseline["cost_ratio"] is None,
          "unhandled zero baseline cost")
    return {"rejected": failures, "reordering_invariant": True,
            "missing_price_projection": missing_cost, "zero_cost_projection": free_baseline}


def main():
    """Emit the study card, raw controls, paired estimands and exact checks."""
    sources = {path: pinned(path) for path in (PROTOCOL, TRACE, ROSTER)}
    api = runpy.run_path(str(ROOT / TRACE))
    fixture_bytes = (HERE / "controls.json").read_bytes()
    fixture = json.loads(fixture_bytes)
    plan = card(sources, fixture)
    expected = assignments(plan)
    values = fixture["clusters"]
    traces = [events(start, *values[start["task_id"]][start["arm"]][start["replicate"] - 1])
              for start in expected.values()]
    clusters = admit(expected, traces, api["validate"])
    point = metrics(clusters)
    check((point["acceptance_delta"], point["cost_ratio"]) ==
          exact_oracle([values[task] for task in sorted(values)]), "point estimate disagrees with oracle")
    evidence = {
        "pin": PIN, "source_sha256": {path: sha(data) for path, data in sources.items()},
        "runner_sha256": sha(Path(__file__).read_bytes()), "fixtures_sha256": sha(fixture_bytes),
        "python": platform.python_version(), "synthetic": True, "live_trials": 0,
        "study_card": plan, "trace_records": traces, "point": point,
        "paired_cluster_bootstrap": replay(clusters, plan, values),
        "controls": controls(expected, traces, api["validate"], point),
    }
    print(json.dumps(evidence, indent=2, sort_keys=True, default=lambda value: str(value)))


if __name__ == "__main__":
    main()

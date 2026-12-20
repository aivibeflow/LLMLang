"""Independently recompute paired outcomes, request totals and timing figure."""

import argparse
from base64 import b64decode
from collections import Counter
import json
from pathlib import Path
import re
import runpy
from statistics import median

ARMS = ("independent/free", "fork/free", "independent/schema", "fork/schema")


def counts(cases):
    categorical = {}
    for arm in ARMS:
        attempts = [attempt for case in cases.values() for attempt in case[arm]["attempts"]]
        assert len(attempts) == 9
        for row in attempts:
            assert b64decode(row["reply_base64"], validate=True).decode("utf-8", "replace") == row["reply"]
            assert row["budget"] == min(144, 257 - len(row["prompt_ids"]))
            assert len(row["generated_ids"]) <= row["budget"]
            if row["stop"] == "budget":
                assert len(row["generated_ids"]) == row["budget"]
            else:
                assert row["stop"] == "eos" and row["generated_ids"][-1] in (1, 2)
        categorical[arm] = {
            "attempts": len(attempts),
            "preloads": sum(len(case[arm]["preloads"]) for case in cases.values()),
            "verdicts": dict(Counter(row["verdict"] for row in attempts)),
            "stops": dict(Counter(row["stop"] for row in attempts)),
            "sampled_positions": sum(len(row["generated_ids"]) for row in attempts),
            "prompt_ids": sum(len(row["prompt_ids"]) for row in attempts),
            "inferred_forward_positions": sum(len(row["prompt_ids"]) - 1 + len(row["generated_ids"]) for row in attempts),
            "whitespace_stall_count": sum(row["stop"] == "budget" and
                                          re.fullmatch(r'\{\s*"task"\s+', row["reply"]) is not None
                                          for row in attempts),
            "distinct_replies": len({row["reply_base64"] for row in attempts}),
            "accepted_cases": sum(any(row["verdict"] == "accepted" for row in case[arm]["attempts"])
                                  for case in cases.values()),
        }
    return categorical


def pairs(cases):
    results = {}
    for left, right in (("independent/free", "fork/free"), ("independent/schema", "fork/schema"),
                        ("independent/free", "independent/schema"), ("fork/free", "fork/schema")):
        rows = [pair for case in cases.values()
                for pair in zip(case[left]["attempts"], case[right]["attempts"], strict=True)]
        assert all(a["prompt_ids"] == b["prompt_ids"] and a["budget"] == b["budget"] for a, b in rows)
        changes = Counter((a["verdict"], b["verdict"]) for a, b in rows)
        results[f"{left} → {right}"] = {
            "pairs": len(rows),
            "equal_token_sequences": sum(a["generated_ids"] == b["generated_ids"] for a, b in rows),
            "equal_return_bytes": sum(a["reply_base64"] == b["reply_base64"] for a, b in rows),
            "paired_verdicts": {f"{a} → {b}": count for (a, b), count in sorted(changes.items())},
        }
    return results


def costs(timing, categorical):
    output = {}
    for arm in ARMS:
        rows = [row for row in timing["samples"] if row["arm"] == arm]
        assert len(rows) == 3 and len({row["case"] for row in rows}) == 3
        assert all(len(row["attempts"]) == 3 and row["total_ns"] == row["route_ns"] + row["oracle_ns"] for row in rows)
        spans = [call for row in rows for call in row["attempts"]]
        for row in rows:
            assert sum(call["total_ns"] for call in row["attempts"]) <= row["route_ns"]
        successes = categorical[arm]["verdicts"].get("accepted", 0)
        total = sum(row["total_ns"] for row in rows)
        output[arm] = {
            "total_ns": total,
            "median_case_ns": median(row["total_ns"] for row in rows),
            "route_ns": sum(row["route_ns"] for row in rows),
            "oracle_ns": sum(row["oracle_ns"] for row in rows),
            "model_request_ns": sum(call["total_ns"] for call in spans),
            "model_forward_ns": sum(call["model_forward_ns"] for call in spans),
            "mask_build_apply_ns": sum(call["mask_build_apply_ns"] for call in spans),
            "accepted_attempts": successes,
            "ns_per_accepted_attempt": (total / successes if successes else None),
        }
    return output


def validate_pairs(evidence, timings):
    """Keep the historical and revised designs separate and rescore the replies."""
    version = evidence.get("revision", 1)
    if len(timings) != 2 or {r["seed"] for r in timings} != {37, 91}:
        raise ValueError("expected one timing file per seed")
    if version not in (1, 2) or any(r.get("revision", 1) != version for r in timings):
        raise ValueError("mixed experiment revisions")
    audit = runpy.run_path(str(Path(__file__).with_name("audit_staged.py")))
    cases = evidence["cases"]
    if set(cases) != set(audit["TASKS"]):
        raise ValueError("incomplete task roster")
    for timing in timings:
        if len(timing["samples"]) != 12 or {(r["case"], r["arm"]) for r in timing["samples"]} != {
                (task, arm) for task in cases for arm in ARMS}:
            raise ValueError("incomplete paired times")
    for task, arms in cases.items():
        if set(arms) != set(ARMS):
            raise ValueError("incomplete arm roster")
        for arm in ARMS:
            rows = arms[arm]["attempts"]
            if len(rows) != 3 or len(arms[arm]["requests"]) != 3:
                raise ValueError("missing generation slot")
            for i, attempt in enumerate(rows):
                audit["check_reply"](task, attempt, "verdict")
                request = arms[arm]["requests"][i]
                audit["check_control"](evidence, task, i, request["text"], attempt, sglang=True)


def chart(path, values):
    import matplotlib
    matplotlib.use("Agg")
    matplotlib.rcParams.update({"svg.hashsalt": "llmlang-sglang-pinned-inference-01", "svg.fonttype": "none"})
    import matplotlib.pyplot as plt

    fig, axis = plt.subplots(figsize=(8.8, 3.4), layout="constrained")
    for series, (seed, row) in enumerate(values.items()):
        xs = [index + (series - 0.5) * 0.33 for index in range(len(ARMS))]
        vals = [row[arm]["total_ns"] / 1e9 for arm in ARMS]
        bars = axis.bar(xs, vals, width=0.30, label=f"Replay {seed}",
                        color=("#658fb4", "#4f4e56")[series], hatch=("", "///")[series])
        axis.bar_label(bars, fmt="%.1f", fontsize=8, padding=3)
    axis.set_ylim(top=axis.get_ylim()[1] * 1.10)
    axis.set_xticks(range(len(ARMS)), ("Independent\nfree", "Fork\nfree", "Independent\nschema", "Fork\nschema"))
    axis.set_ylabel("Total seconds per 9 attempts")
    axis.legend(loc="upper left", frameon=False)
    axis.spines[["right", "top"]].set_visible(False)
    fig.savefig(path, metadata={"Date": None})
    plt.close(fig)
    path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines()) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("timings", type=Path, nargs=2)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    evidence = json.loads(args.evidence.read_bytes())
    timing = [json.loads(path.read_bytes()) for path in args.timings]
    validate_pairs(evidence, timing)
    categorical = counts(evidence["cases"])
    samples = {str(run["seed"]): costs(run, categorical) for run in timing}
    if args.chart:
        chart(args.chart, samples)
    print(json.dumps({"counts": categorical, "paired": pairs(evidence["cases"]), "cost_per_replay": samples,
                      "common_setup_ns": {str(run["seed"]): run["setup_ns"] for run in timing}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

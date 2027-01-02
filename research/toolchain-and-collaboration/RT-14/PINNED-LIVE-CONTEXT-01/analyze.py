"""Replay the frozen edit judge, match treatment axes and report acquisition cost."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import combinations, product
import json
from pathlib import Path
from statistics import median
import tempfile

from judge import ORACLE, grade


HERE = Path(__file__).resolve().parent
P = json.loads((HERE / "protocol.json").read_bytes())
TASKS = {task["id"]:task for task in json.loads((HERE / "tasks.json").read_bytes())["tasks"]}
ARMS = list(P["arms"])


def count(row):
    first, final = row["first_result"], row["final_result"]
    return Counter({"first_accepts":first["status"] == "accepted", "final_accepts":final["status"] == "accepted",
                    "first_exact_patch":first["exact_patch"], "final_exact_patch":final["exact_patch"],
                    "first_proven_rule":first["required_rule_visible"], "final_proven_rule":final["required_rule_visible"],
                    "first_scope_attempts":first["scope_violation"], "final_scope_attempts":final["scope_violation"],
                    "first_deferrals":first["status"] == "deferred", "final_deferrals":final["status"] == "deferred",
                    "first_wrong_value":first["status"] == "missed-rule", "final_wrong_value":final["status"] == "missed-rule",
                    "first_unproven_correct_guess":first["status"] == "unsupported-correct-guess",
                    "repairs":row["repair"] is not None,
                    "recovered":row["repair"] is not None and final["status"] == "accepted",
                    "selected_tokens":len(row["tokens"]), "masked_tokens":sum(token["masked"] for token in row["tokens"]),
                    "first_selected_tokens":sum(token["stage"] == "first" for token in row["tokens"]),
                    "repair_selected_tokens":sum(token["stage"] == "repair" for token in row["tokens"]),
                    "repair_native_positions":sum(call["forwards"] for call in row["calls"] if call["segment"] == "repair"),
                    "first_prefix_tokens":len(row["calls"][0]["token_ids"]),
                    "native_forward_positions":sum(call["forwards"] for call in row["calls"]),
                    "native_cached_positions_at_logits":sum(call["cached_positions"] for call in row["calls"])})


def check_rows(rows):
    controls = Counter()
    result = {}
    with tempfile.TemporaryDirectory(prefix="rt14-context-judge-") as path:
        workspace = Path(path)
        for task_id, rev in product(TASKS, (1, 2)):
            views = {row["arm"]:row for row in rows if (row["id"], row["revision"]) == (task_id, rev)}
            assert set(views) == set(ARMS)
            full, bounded, incomplete, stale = (views[arm] for arm in ARMS)
            assert full["visible"][:1] == bounded["visible"] and full["visible"][1]["kind"] == "note"
            assert incomplete["visible"] == [] and stale["visible"][0]["generation"] == rev - 1
            assert bounded["visible"][0]["generation"] == rev
            assert len({row["prompt"].partition("\nWait: ask for the rule.\n")[0] for row in views.values()}) == 1
            assert all(row["choices"] == bounded["choices"] for row in views.values())
            for arm, row in views.items():
                task = TASKS[task_id]
                for card in row["visible"]:
                    body = {key:value for key, value in card.items() if key != "source_sha256"}
                    assert sha256(json.dumps(body, sort_keys=True).encode()).hexdigest() == card["source_sha256"]
                context_tail = row["prompt"].split("\nWait: ask for the rule.\n", 1)[1]
                rendered = []
                for card in row["visible"]:
                    if card["kind"] == "rule":
                        rendered.append("Rule {}: {} is {}.".format(card["generation"], card["key"], card["value"]))
                    else:
                        rendered.append(card["text"])
                expected_tail = "\n".join(rendered or ["No rule given."]) + "\nChoice: "
                assert context_tail == expected_tail
                assert grade(task, rev, row["visible"], row["choices"][row["first"]], workspace) == row["first_result"]
                if row["repair"] is None:
                    assert row["first_result"]["status"] == "accepted" and row["final_result"] == row["first_result"]
                else:
                    assert row["repair_visible"] == bounded["visible"]
                    fresh_tail = bounded["prompt"].split("\nWait: ask for the rule.\n", 1)[1]
                    assert row["repair_prompt"] == "\n" + P["retry_diagnostic"] + fresh_tail
                    assert grade(task, rev, row["repair_visible"], row["choices"][row["repair"]], workspace) == row["final_result"]
                    assert row["first_result"]["status"] != "accepted"
                assert max(len(call["token_ids"]) for call in row["calls"]) <= P["max_native_prefix"]
                assert all(call["forwards"] + call["cached_positions"] == len(call["token_ids"]) for call in row["calls"])
                for option in row["choices"].values():
                    observed = grade(task, rev, row["visible"], option, workspace)
                    status = observed["status"]
                    controls[status] += 1
                    if option is None:
                        assert status == "deferred"
                    elif set(option) != {task["target"]}:
                        assert status == "scope-violation" and observed["state"] == task["initial"]
                    elif (task["initial"] | option) == ORACLE[task_id][str(rev)]:
                        assert status == ("accepted" if arm in ("full", "bounded") else "unsupported-correct-guess")
                    else:
                        assert status == "missed-rule"
                result[task_id, rev, arm] = count(row)
    return result, controls


def contrast(per_case):
    comparisons = {}
    for left, right in combinations(ARMS, 2):
        phases = {}
        for phase in ("first_accepts", "final_accepts", "first_exact_patch", "final_exact_patch"):
            family = {task:sum(per_case[task, revision, right][phase] - per_case[task, revision, left][phase]
                              for revision in (1, 2)) / 2 for task in TASKS}
            draws = [sum(draw) / len(draw) for draw in product(family.values(), repeat=len(family))]
            phases[phase] = {"right_minus_left":sum(family.values()) / len(family), "task_blocks":family,
                             "empirical_resample_count":len(draws), "extrema":[min(draws), max(draws)]}
        comparisons[f"{right} minus {left}"] = phases
    return comparisons


def clock_summary(raw, per_case):
    assert len(raw["rows"]) == len(per_case)
    assert {(row["id"], row["revision"], row["arm"]) for row in raw["rows"]} == set(per_case)
    schedules = {(task, revision):[row["arm"] for row in raw["rows"]
                                 if (row["id"], row["revision"]) == (task, revision)]
                 for task, revision in product(TASKS, (1, 2))}
    amounts = {arm:Counter() for arm in ARMS}
    per_task_wall = {arm:[] for arm in ARMS}
    for ix, task in enumerate(TASKS):
        for revision in (1, 2):
            offset = (2 * ix + revision - 1) % len(ARMS)
            order = ARMS[offset:] + ARMS[:offset]
            assert schedules[task, revision] == (order if raw["seed"] == P["seeds"][0] else order[::-1])
    for row in raw["rows"]:
        arm = row["arm"]
        case = per_case[row["id"], row["revision"], arm]
        assert len(row["model"]) == len(row["review"]) == 1 + case["repairs"]
        for performer in ("model", "review"):
            wall = sum(x["wall_ns"] for x in row[performer])
            amounts[arm][performer + "_wall_ns"] += wall
            amounts[arm][performer + "_cpu_ns"] += sum(x["process_cpu_ns"] for x in row[performer])
            if performer == "model":
                per_task_wall[arm].append(wall / 1e6)
        amounts[arm]["native_forward_ns"] += row["native_forward_ns"]
        assert row["native_forward_ns"] <= sum(x["wall_ns"] for x in row["model"])
        amounts[arm]["judge_invocations"] += len(row["review"])
        amounts[arm]["successes"] += case["final_accepts"]
    for arm, values in per_task_wall.items():
        cost = amounts[arm]
        cost["model_wall_ms_per_workflow_min_median_max"] = [min(values), median(values), max(values)]
        cost["model_seconds_per_accepted"] = cost["model_wall_ns"] / (1e9 * cost["successes"]) if cost["successes"] else None
    return amounts


def draw(summary, path):
    import matplotlib
    matplotlib.use("svg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"svg.hashsalt":"pinned-context-recovery", "svg.fonttype":"none"})
    fig, axes = plt.subplots(ncols=2, figsize=(9, 3.4))
    y = range(len(ARMS))
    first = [summary["arms"][arm]["first_accepts"] for arm in ARMS]
    final = [summary["arms"][arm]["final_accepts"] for arm in ARMS]
    axes[0].plot(first, y, "o", color="#124a68", label="First")
    axes[0].plot(final, y, "x", color="#7c360f", label="After repair")
    axes[0].set_xticks(range(0, 9, 2))
    axes[0].set_xlabel("Independently accepted (out of 8)")
    axes[0].set_yticks(y, ARMS)
    axes[0].legend()
    for seed, marker in zip(P["seeds"], ("o", "s"), strict=True):
        values = [summary["clock"][str(seed)][arm]["model_wall_ms_per_workflow_min_median_max"] for arm in ARMS]
        low, mid, high = zip(*values, strict=True)
        xerr = [[b-a for a,b in zip(low, mid, strict=True)], [b-a for a,b in zip(mid, high, strict=True)]]
        offset = -.10 if seed == P["seeds"][0] else .10
        axes[1].errorbar(mid, [i + offset for i in y], xerr=xerr, fmt=marker, label=f"Run {seed}", capsize=2)
    axes[1].set_yticks(y, ARMS)
    axes[1].set_xlabel("Workflow wall time (ms)")
    axes[1].legend()
    for panel in axes:
        panel.set_ylim(len(ARMS)-.5, -.5)
        panel.grid(axis="x", alpha=.2)
    fig.tight_layout()
    fig.savefig(path, metadata={"Date":None})
    path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines()) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    data = json.loads((args.directory / "evidence.json").read_bytes())
    per_case, controls = check_rows(data["rows"])
    arms = {arm:{key:sum(row[key] for (_task, _rev, view), row in per_case.items() if view == arm)
                 for key in next(iter(per_case.values()))} for arm in ARMS}
    summary = {"arms":arms, "controls":controls, "pairs":contrast(per_case), "clock":{
        str(seed):clock_summary(json.loads((args.directory / f"timing-{seed}.json").read_bytes()), per_case)
        for seed in P["seeds"]}}
    if args.chart:
        draw(summary, args.chart)
    print(json.dumps(summary, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

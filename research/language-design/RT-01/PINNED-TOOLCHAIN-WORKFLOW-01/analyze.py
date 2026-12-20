"""Recompute paired pricing pilot evidence, witness behavior and measured resource costs."""
import argparse
from collections import Counter
from itertools import product
import json
from operator import add, ge, gt, lt, mul, sub
from pathlib import Path

from oracle import expected
from toolchain_trial import body


HERE = Path(__file__).resolve().parent
P = json.loads((HERE / "protocol.json").read_bytes())
TASKS = json.loads((HERE / "tasks.json").read_bytes())
ARMS = [tuple(arm) for arm in P["arms"]]
OPERATORS = {"+":add, "-":sub,"*":mul, "<":lt, ">":gt, ">=":ge}


def observed(shape, fields, u, q):
    if shape == "line":
        return OPERATORS[fields["operator"]](u, q) + int(fields["fee"])
    gross = u*q
    applies = OPERATORS[fields["comparator"]](gross, int(fields["cutoff"]))
    return gross - (int(fields["rebate"]) if applies else 0)


def validate_outcome(task, fields, route, out):
    assert set(fields) == set(task["options"])
    assert all(value in task["options"][name] for name, value in fields.items())
    assert out["canonicalBody"] == body(task["shape"], fields, route)
    if out["status"] == "accepted":
        assert out["proof"]["verified"] and out["snapshot"] and out["native_artifact_sha256"]
        assert out["independent"] == {"calls":40020,"mismatches":0,"first_mismatch":None}
        assert all(observed(task["shape"], fields, u, q) == expected(task["id"], u, q)
                   for u,q in product(range(2001),range(1,21)))
    if out["status"] == "verification-refused":
        assert not out["proof"]["verified"] and out["snapshot"] is None
        assert out["operations"][-1] == {"operation":"commit_workspace","refused":True}
    for witness in (out["proof"] or {}).get("source_witnesses", ()):
        u,q = (int(witness["arguments"][name]) for name in ("u","q"))
        actual = observed(task["shape"], fields, u, q)
        assert 0 <= u <= 2000 and 1 <= q <= 20
        assert int(witness["observed_outcome"]["value"]) == actual
        assert actual != expected(task["id"], u, q)


def arm_name(arm):
    return "/".join(arm)


def paired(rows, split):
    tasks = [task["id"] for task in TASKS[split]]
    comparisons = {}
    for a,b in ((("semantic","generic"),("semantic","witness")),
                (("text","generic"),("text","witness")),
                (("semantic","generic"),("text","generic")),
                (("semantic","witness"),("text","witness"))):
        phases = {}
        for phase in ("first_result","final_result"):
            deltas = {name:int(rows[name,*b][phase]["status"] == "accepted") -
                          int(rows[name,*a][phase]["status"] == "accepted") for name in tasks}
            draws = [sum(sample)/len(sample) for sample in product(deltas.values(),repeat=len(tasks))]
            phases[phase] = {"right_minus_left":sum(deltas.values())/len(tasks),"per_task":deltas,
                             "resample_draws":len(draws),"empirical_min_max":[min(draws),max(draws)]}
        comparisons[f"{arm_name(b)} minus {arm_name(a)}"] = phases
    return comparisons


def measures(receipts, clocks, split):
    scopes = {}
    for arm in ARMS:
        counts = Counter()
        first_fail, final_fail = Counter(), Counter()
        for task in TASKS[split]:
            row, clock = receipts[task["id"],*arm], clocks[task["id"],*arm]
            counts["tasks"] += 1
            counts["first_accepted"] += row["first_result"]["status"] == "accepted"
            counts["final_accepted"] += row["final_result"]["status"] == "accepted"
            counts["repairs"] += row["repair"] is not None
            counts["recovered"] += row["repair"] is not None and row["final_result"]["status"] == "accepted"
            for phase in ("first","repair"):
                if clock[phase]:
                    for resource, elapsed in clock[phase].items():
                        counts[resource + "_ns"] += elapsed
            for phase, table in (("first_result",first_fail),("final_result",final_fail)):
                table[row[phase]["status"]] += 1
            counts["masked_tokens"] += sum(token["masked"] for token in row["selected_tokens"])
            counts["selected_tokens"] += len(row["selected_tokens"])
            counts["actual_native_forward_positions"] += sum(call["forwards"] for call in row["native_calls"])
            counts["native_forward_ns"] += clock["native_forward_ns"]
            counts["witness_feedbacks"] += row["repair_prompt"] is not None and "Counterexample " in row["repair_prompt"]
            assert clock["native_forward_ns"] <= sum(record["model"] for record in (clock["first"],clock["repair"]) if record)
        counts["workflow_ns"] = counts["model_ns"] + counts["solver/toolchain_ns"]
        counts["workflow_seconds_per_accepted"] = counts["workflow_ns"] / (1e9 * counts["final_accepted"]) if counts["final_accepted"] else None
        scopes[arm_name(arm)] = {"counts":counts,"first_dispositions":first_fail,"final_dispositions":final_fail}
    return scopes


def draw(summaries, path):
    import matplotlib
    matplotlib.use("svg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"svg.hashsalt":"pinned-toolchain-workflow", "svg.fonttype":"none"})
    fig, axes = plt.subplots(1, 2, figsize=(9, 3.2), sharey=True)
    y = range(len(ARMS))
    for panel, split in zip(axes, TASKS, strict=True):
        measures = summaries[split]["arms"]
        model = [measures[arm_name(arm)]["counts"]["model_ns"]/1e9 for arm in ARMS]
        tools = [measures[arm_name(arm)]["counts"]["solver/toolchain_ns"]/1e9 for arm in ARMS]
        panel.barh(y, model, label="Model", color="#185d7b")
        panel.barh(y, tools, left=model, label="Toolchain", color="#93511f")
        panel.set_yticks(y, [arm_name(arm) for arm in ARMS])
        panel.set_title(split.capitalize())
        panel.set_xlabel("Total workflow wall time (s)")
    axes[1].legend()
    fig.tight_layout()
    fig.savefig(path, metadata={"Date":None})
    path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines())+"\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    def read(file):
        return json.loads((args.directory / file).read_bytes())
    all_tasks = {row["id"]:row for split in TASKS.values() for row in split}
    raw = read("evidence.json")["rows"]
    clocks = read("timing.json")["rows"]
    checked = read("controls.json")
    for control in checked:
        validate_outcome(all_tasks[control["case"]], control["fields"], control["route"], control["outcome"])
    expected_control_counts = Counter({"accepted":4,"verification-refused":4})
    assert Counter(row["outcome"]["status"] for row in checked) == expected_control_counts
    heldout_controls = read("heldout-controls.json")
    assert {(row["case"],row["route"]) for row in heldout_controls} == {
        (task["id"], route) for task, route in product(TASKS["heldout"], ("semantic", "text"))}
    assert len(heldout_controls) == 2 * len(TASKS["heldout"])
    for control in heldout_controls:
        assert control["outcome"]["status"] == "accepted"
        validate_outcome(all_tasks[control["case"]], control["fields"], control["route"], control["outcome"])
    entries = {(row["id"],row["route"],row["feedback"]):row for row in raw}
    timing = {(row["id"],row["route"],row["feedback"]):row for row in clocks}
    assert len(entries) == len(raw) == len(timing) == len(clocks) == len(all_tasks)*len(ARMS)
    expected_order = [(task["id"], *arm) for tasks in TASKS.values() for ix, task in enumerate(tasks)
                      for arm in ARMS[ix:] + ARMS[:ix]]
    assert list(entries) == list(timing) == expected_order
    for name, task in all_tasks.items():
        assert len({entries[name,*arm]["prompt"] for arm in ARMS}) == 1
        assert len({json.dumps(entries[name,*arm]["first"],sort_keys=True) for arm in ARMS}) == 1
        for arm in ARMS:
            row = entries[name,*arm]
            validate_outcome(task, row["first"], arm[0], row["first_result"])
            assert all(call["forwards"]+call["cached_positions"] == len(call["token_ids"])
                       and len(call["token_ids"]) <= 256 for call in row["native_calls"])
            if row["repair"] is not None:
                assert row["first_result"]["status"] != "accepted"
                validate_outcome(task, row["repair"], arm[0], row["final_result"])
                initial = row["first_result"]
                source = (initial["proof"] or {}).get("source_witnesses", [])
                witness_text = ""
                if arm[1] == "witness" and source:
                    example = source[0]
                    u, q = (example["arguments"][name] for name in ("u", "q"))
                    got = example["observed_outcome"]["value"]
                    witness_text = f" Counterexample u={u}, q={q}, got {got}."
                expected_feedback = f"\nToolchain: {initial['status']}.{witness_text} Recheck the request.\n"
                assert row["repair_prompt"] == expected_feedback
            else:
                assert row["first_result"] == row["final_result"] and row["first_result"]["status"] == "accepted"
    result = {split:{"arms":measures(entries,timing,split),"pairs":paired(entries,split),
                     "repair_changed_from_first": [
                         [task["id"],*arm] for task, arm in product(TASKS[split], ARMS)
                         if entries[task["id"],*arm]["repair"] is not None
                         and entries[task["id"],*arm]["repair"] != entries[task["id"],*arm]["first"]],
                     "witness_changed_repair": [
                         [task["id"], route] for task, route in product(TASKS[split], ("semantic", "text"))
                         if entries[task["id"],route,"generic"]["repair"] != entries[task["id"],route,"witness"]["repair"]]}
              for split in TASKS}
    result["control_counts"] = {"development":dict(expected_control_counts), "heldout":{"accepted":len(heldout_controls)}}
    if args.chart:
        draw(result,args.chart)
    print(json.dumps(result,sort_keys=True,indent=2))


if __name__ == "__main__":
    main()

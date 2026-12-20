"""Audit development freeze, paired live outcomes, and operational costs."""

import argparse
import json
from itertools import product

from oracle import grade, unique_pairs
from prompts import BASE, FIXTURES, HERE, PROPOSER, packet, repair_text


def read(file):
    return json.loads((HERE / f"{file}.json").read_bytes(), object_pairs_hook=unique_pairs)


def byte_size(text):
    return len(text.encode("utf-8"))


def cost(calls):
    return {"calls": len(calls), **{field + "_bytes": sum(byte_size(call[field]) for call in calls)
                                   for field in ("prompt", "reply")}}


def check_call(call):
    assert isinstance(call, dict) and set(call) == {"agent", "prompt", "reply"}
    assert all(isinstance(value, str) for value in call.values())
    assert call["agent"] and call["agent"] == call["agent"].strip()


def verify_development(raw):
    assert set(raw) == {"dev", "proposer"}
    assert set(raw["dev"]) == {"original", "alternative"}
    for call in [raw["proposer"], *raw["dev"].values()]:
        check_call(call)
    assert len({raw["proposer"]["agent"], *(call["agent"] for call in raw["dev"].values())}) == 3
    proposer = raw["proposer"]
    proposed = proposer["reply"]
    assert proposer["prompt"] == PROPOSER and proposed.strip() == proposed and 0 < byte_size(proposed) <= 300
    assert not any(char.isdigit() for char in proposed)
    assert proposed != BASE
    arms = {"original": BASE, "alternative": proposed}
    dev = FIXTURES["development"]
    evaluated = {}
    for name, instruction in arms.items():
        call = raw["dev"][name]
        assert call["prompt"] == packet(instruction, dev)
        statuses = grade(call["reply"], dev)
        evaluated[name] = {"accepts": sum(status == "accepted" for status in statuses.values()),
                           "reply_bytes": byte_size(call["reply"]), "status": statuses}
    order = lambda arm: (evaluated[arm]["accepts"], -evaluated[arm]["reply_bytes"], arm == "original")
    winner = max(arms, key=order)
    return {"selected_arm": winner, "instruction": arms[winner], "arms": arms, "dev": evaluated,
            "optimization_overhead": cost([proposer, *raw["dev"].values()])}


def verify_heldout(freeze, raw):
    assert set(raw) == set(FIXTURES["heldout"])
    results = {}
    all_agents = set()
    for family, tasks in FIXTURES["heldout"].items():
        assert set(raw[family]) == set(freeze["arms"])
        results[family] = {}
        for arm, instruction in freeze["arms"].items():
            calls = raw[family][arm]
            assert isinstance(calls, list) and 1 <= len(calls) <= 2
            for call in calls:
                check_call(call)
            assert calls[0]["prompt"] == packet(instruction, tasks)
            agent = calls[0]["agent"]
            assert agent not in all_agents
            all_agents.add(agent)
            initial = grade(calls[0]["reply"], tasks)
            eligible_for_repair = [task for task in tasks if initial[task["id"]] != "accepted"]
            final = dict(initial)
            assert len(calls) == 1 + bool(eligible_for_repair)
            if eligible_for_repair:
                assert calls[1]["agent"] == agent and calls[1]["prompt"] == repair_text(initial)
                final.update(grade(calls[1]["reply"], eligible_for_repair))
            results[family][arm] = {"first": initial, "final": final, "cost": cost(calls)}
    return results


def aggregate(results, frozen):
    totals = {}
    for arm in frozen["arms"]:
        arms = [row[arm] for row in results.values()]
        totals[arm] = {
            phase: sum(verdict == "accepted" for block in arms for verdict in block[phase].values())
            for phase in ("first", "final")
        }
        totals[arm]["evaluation_cost"] = {
            key: sum(block["cost"][key] for block in arms) for key in ("calls", "prompt_bytes", "reply_bytes")
        }
    intervals = {}
    for phase in ("first", "final"):
        blocks = []
        regressions = []
        improvements = []
        for name, arms in results.items():
            first, second = [arms[arm][phase] for arm in ("original", "alternative")]
            signs = {case: (second[case] == "accepted") - (first[case] == "accepted") for case in first}
            blocks.append((name, sum(signs.values()) / len(signs)))
            regressions.extend(case for case, sign in signs.items() if sign < 0)
            improvements.extend(case for case, sign in signs.items() if sign > 0)
        # Enumerating the two-cluster empirical bootstrap shows sensitivity to family composition.
        distribution = sorted(sum(draw) / len(draw) for draw in product([v for _, v in blocks], repeat=len(blocks)))
        intervals[phase] = {"family_differences": dict(blocks), "cluster_resample_distribution": distribution,
                            "regressions": regressions, "improvements": improvements}
    chosen = frozen["selected_arm"]
    workflow = {key: totals[chosen]["evaluation_cost"][key] + extra
                for key, extra in frozen["optimization_overhead"].items()}
    accepted = totals[chosen]["final"]
    return {"totals": totals, "paired": intervals, "selected_workflow_including_optimization": workflow,
            "selected_workflow_per_accepted_edit": {key: (count / accepted if accepted else None) for key, count in workflow.items()}}


def gate_controls():
    rows = FIXTURES["development"]
    values = {row["id"]: {"revision": row["revision"], "body": row["expected"]} for row in rows}
    assert set(grade(json.dumps(values), rows).values()) == {"accepted"}
    values["d1"]["revision"] = "r7"
    values["d2"]["body"] = "2 * x"
    values["d3"]["body"] = "(x - 1) if x <= -1 else (x + 3)"
    status = grade(json.dumps(values), rows)
    assert status == {"d1": "stale-revision", "d2": "value-refused", "d3": "outside-edit-scope"}
    return status


def audit(development, frozen, capture):
    freeze = verify_development(development)
    assert json.dumps(frozen, sort_keys=True) == json.dumps(freeze, sort_keys=True)
    assert set(capture) == {"families", "order"}
    families = capture["families"]
    results = verify_heldout(freeze, families)
    dev_agents = {development["proposer"]["agent"], *(call["agent"] for call in development["dev"].values())}
    assert dev_agents.isdisjoint(calls[0]["agent"] for group in families.values() for calls in group.values())

    # Match every recorded event to a graded call, including same-agent retries.
    first_order = [("precedence", "original"), ("precedence", "alternative"),
                   ("branch", "alternative"), ("branch", "original")]
    assert [(family, arm) for family, arm, phase in capture["order"] if phase == "first"] == first_order
    for family, arm in first_order:
        phases = [phase for group, name, phase in capture["order"] if (group, name) == (family, arm)]
        assert phases == ["first", "repair"][:len(families[family][arm])]
    assert len(capture["order"]) == sum(len(calls) for group in families.values() for calls in group.values())
    return {"development": freeze, "evaluation": results, "offline_gate_controls": gate_controls(),
            **aggregate(results, freeze)}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--freeze", action="store_true")
    args = cli.parse_args()
    development = read("development-replies")
    if args.freeze:
        return verify_development(development)
    return audit(development, read("freeze"), read("heldout-replies"))


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

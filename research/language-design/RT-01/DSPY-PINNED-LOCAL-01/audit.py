"""Audit the development freeze, matched outcomes and complete local costs."""
from argparse import ArgumentParser
from itertools import product
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent


def read(path):
    return json.loads(path.read_bytes())


def sampled(row):
    return len(row["generated"]) + (row["stop_token"] is not None)


def costs(records, durations):
    assert records.keys() == durations.keys()
    return {
        "calls": len(records),
        "prompt_tokens": sum(len(row["prompt_token_ids"]) for row in records.values()),
        "sampled_positions": sum(sampled(row) for row in records.values()),
        "forward_calls": sum(row["forward_calls"] for row in records.values()),
        "wall_ns": sum(elapsed["wall_ns"] for elapsed in durations.values()),
        "child_cpu_ns": sum(elapsed["child_cpu_ns"] for elapsed in durations.values()),
    }


def exact_data(repo, development, heldout):
    dev = read(HERE / "development.json")
    expected = read(HERE / "heldout.json")
    standard = read(HERE / "protocol.json")["baseline"]
    path = "research/language-design/RT-01/DSPY-INHERITED-LIVE-01/fixtures.json"
    prior = json.loads(subprocess.check_output(["git", "-C", repo, "show", f"{standard}:{path}"]))
    assert prior["development"] == dev and prior["heldout"] == expected
    assert set(development["development"]) == {"original", "alternative"}
    assert set(heldout["cases"]) == set(expected)
    for cohort in development["development"].values():
        assert set(cohort) == {row["id"] for row in dev}
    for family, tasks in expected.items():
        by_id = {case["id"]: case for case in tasks}
        assert set(heldout["cases"][family]) == set(by_id)
        for ident, rows in heldout["cases"][family].items():
            assert rows.keys() == {"baseline", "selected"}
            case = by_id[ident]
            for arm, replies in rows.items():
                first, *repairs = replies
                assert len(repairs) == int(first["decision"] != "accepted")
                assert first["diagnostic"] is None
                for reply in replies:
                    assert case["expected"] not in reply["prompt"], ident
                    assert heldout["arms"][arm] in reply["prompt"]
                    assert "".join(item[1] for item in reply["generated"]) == reply["reply_bytes_hex"]
                    assert len(reply["prompt_token_ids"]) + reply["completion_limit"] <= 256
                    assert sampled(reply) <= 64
                if repairs:
                    assert repairs[0]["diagnostic"] == first["decision"]


def matches(heldout, repeats):
    cases = heldout["cases"]
    compare = {}
    for stage, index in (("first", 0), ("after_repair", -1)):
        changes = {}
        rates = {}
        counts = {"baseline": 0, "selected": 0}
        for family, block in cases.items():
            points = []
            for label, rows in block.items():
                accepted = {arm: values[index]["decision"] == "accepted" for arm, values in rows.items()}
                for arm, value in accepted.items():
                    counts[arm] += value
                diff = accepted["selected"] - accepted["baseline"]
                changes[label] = diff
                points.append(diff)
            rates[family] = sum(points) / len(points)
        draws = sorted(sum(draw) / len(rates) for draw in product(rates.values(), repeat=len(rates)))
        compare[stage] = {"counts": counts, "improvements": sorted(k for k,v in changes.items() if v > 0),
                          "regressions": sorted(k for k,v in changes.items() if v < 0),
                          "family_differences": rates, "empirical_paired_resamples": draws,
                          "cases_per_arm": sum(map(len, cases.values()))}
    eval_records = {"baseline": {}, "selected": {}}
    for block, cohort in cases.items():
        for label, rows in cohort.items():
            for arm, values in rows.items():
                for i, reply in enumerate(values):
                    suffix = "initial" if i == 0 else "repair"
                    eval_records[arm][f"{block}/{label}/{arm}/{suffix}"] = reply
    dev_records = {f"{arm}/{label}": row for arm, cohort in repeats["development"].items()
                   for label, row in cohort.items()}
    return compare, eval_records, dev_records


def main():
    p = ArgumentParser(description=__doc__)
    p.add_argument("repo", type=Path)
    for tag in ("37", "91"):
        for name in ("dev", "held", "dev_time", "held_time"):
            p.add_argument(f"{name}_{tag}", type=Path)
    a = p.parse_args()
    assert a.dev_37.read_bytes() == a.dev_91.read_bytes()
    assert a.held_37.read_bytes() == a.held_91.read_bytes()
    development, heldout = read(a.dev_37), read(a.held_37)
    exact_data(a.repo, development, heldout)
    counts, eval_records, dev_records = matches(heldout, development)
    totals = {}
    for tag in ("37", "91"):
        dev_times = read(getattr(a, f"dev_time_{tag}"))
        held_times = read(getattr(a, f"held_time_{tag}"))
        measured = {"optimization": costs(dev_records, dev_times["calls"])}
        for arm, rows in eval_records.items():
            measured[arm] = costs(rows, {k: held_times["calls"][k] for k in rows})
        measured["selected_including_optimization"] = {k: measured["selected"][k] + measured["optimization"][k]
                                                      for k in measured["selected"]}
        measured["separate_setup_wall_ns"] = [dev_times["setup_wall_ns"], held_times["setup_wall_ns"]]
        totals[tag] = measured
    result = {"development_scores": development["scores"], "selected": development["selected"],
              "same_heldout_instruction": heldout["arms"]["baseline"] == heldout["arms"]["selected"],
              "paired_outcomes": counts, "local_costs": totals}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

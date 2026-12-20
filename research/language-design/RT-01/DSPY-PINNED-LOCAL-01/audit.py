"""Audit the development freeze, matched outcomes and complete local costs."""
from argparse import ArgumentParser
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent


def read(path):
    def unique(fields):
        assert len(fields) == len(dict(fields)), "duplicate receipt field"
        return dict(fields)
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def sampled(row):
    return len(row["generated"]) + (row["stop_token"] is not None)


def costs(records, durations):
    assert records.keys() == durations.keys()
    for duration in durations.values():
        assert set(duration) == {"wall_ns", "child_cpu_ns"}
        assert all(type(value) is int and value > 0 for value in duration.values())
    return {
        "calls": len(records),
        "prompt_tokens": sum(len(row["prompt_token_ids"]) for row in records.values()),
        "sampled_positions": sum(sampled(row) for row in records.values()),
        "forward_calls": sum(row["forward_calls"] for row in records.values()),
        "wall_ns": sum(elapsed["wall_ns"] for elapsed in durations.values()),
        "child_cpu_ns": sum(elapsed["child_cpu_ns"] for elapsed in durations.values()),
    }


# Byte identities from the original study, available in a single checkout.
PRIOR = Path("research/language-design/RT-01/DSPY-INHERITED-LIVE-01")
PINS = {
    "oracle.py": "338110d3d7b0528353817af403759dfcc8ac5e6b638ad2299ed3ff97c4959054",
    "fixtures.json": "592541c4e924854f530b69a2edda46d24a887b5ee18a37b57d69dc1d321f8b15",
    "freeze.json": "4faed65a8e64e0764742ff86b52c7bf68accef9484452a33ebcf9998f00e4c22",
}


def pinned(repo, name):
    path = repo / PRIOR / name
    assert sha256(path.read_bytes()).hexdigest() == PINS[name]
    return path


def fingerprint(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def check_call(row, task, instruction, grade, prompt, diagnostic=None):
    assert set(row) == {"prompt", "prompt_token_ids", "generated", "stop_token", "completion_limit",
                        "forward_calls", "reply_bytes_hex", "visible_bytes_hex", "visible_text",
                        "decision", "diagnostic"}
    assert row["prompt"] == prompt(task, instruction, diagnostic)
    assert row["diagnostic"] == diagnostic and row["completion_limit"] == 64
    ids = row["prompt_token_ids"]
    assert ids[0] == 1 and len(ids) + 64 <= 256
    assert all(type(i) is int and 0 <= i < 32000 for i in ids)
    stop = row["stop_token"]
    assert stop is None or (type(stop) is int and stop == 1)
    assert sampled(row) <= 64 and (sampled(row) == 64 or stop == 1)
    assert row["forward_calls"] == len(ids) - 1 + sampled(row)
    pieces = []
    for token, text in row["generated"]:
        assert type(token) is int and 0 <= token < 32000 and token != 1
        pieces.append(bytes.fromhex(text))
    assert b"".join(pieces).hex() == row["reply_bytes_hex"]
    # The native stdout filter omits non-printable single-byte pieces.
    visible = b"".join(b for b in pieces if len(b) != 1 or 9 <= b[0] <= 13 or 32 <= b[0] <= 126)
    assert visible.hex() == row["visible_bytes_hex"]
    reply = visible.decode("utf-8", errors="replace")
    assert row["visible_text"] == reply
    decision = grade(reply, [task])[task["id"]]
    assert row["decision"] == decision
    return decision


def verify_freeze(repo, frozen):
    """Verify candidate selection before the runner loads any held-out task."""
    assert set(frozen) == {"arms", "scores", "selected", "development", "scope_sha256"}
    dev = read(HERE / "development.json")
    arms = read(pinned(repo, "freeze.json"))["arms"]
    assert arms == read(HERE / "arms.json") == frozen["arms"]
    assert fingerprint(dev) == frozen["scope_sha256"]
    grade = runpy.run_path(str(pinned(repo, "oracle.py")))["grade"]
    prompt = runpy.run_path(str(HERE / "run.py"))["prompt"]
    assert set(frozen["development"]) == {"original", "alternative"}
    scores = {}
    for name, cohort in frozen["development"].items():
        assert set(cohort) == {task["id"] for task in dev}
        decisions = [check_call(cohort[task["id"]], task, arms[name], grade, prompt) for task in dev]
        scores[name] = {"accepted": decisions.count("accepted"),
                        "sampled_tokens": sum(sampled(row) for row in cohort.values())}
    winner = min(scores, key=lambda arm: (-scores[arm]["accepted"], scores[arm]["sampled_tokens"],
                                          arm != "original"))
    assert fingerprint(scores) == fingerprint(frozen["scores"]) and winner == frozen["selected"]
    return grade, prompt


def exact_data(repo, development, heldout):
    assert set(heldout) == {"cases", "arms", "freeze_sha256", "compiler", "native_runner_sha256"}
    frozen = {key: row for key, row in development.items() if key not in ("compiler", "native_runner_sha256")}
    assert frozen == read(HERE / "freeze-37.json")
    grade, prompt = verify_freeze(repo, frozen)
    assert heldout["freeze_sha256"] == fingerprint(frozen)
    for name in ("compiler", "native_runner_sha256"):
        assert development[name] == heldout[name]
    arms = {"baseline": frozen["arms"]["original"], "selected": frozen["arms"][frozen["selected"]]}
    assert arms == heldout["arms"]
    prior = read(pinned(repo, "fixtures.json"))
    expected = read(HERE / "heldout.json")
    assert prior["development"] == read(HERE / "development.json") and prior["heldout"] == expected
    assert set(heldout["cases"]) == set(expected)
    for family, tasks in expected.items():
        cases = heldout["cases"][family]
        assert set(cases) == {task["id"] for task in tasks}
        for task in tasks:
            rows = cases[task["id"]]
            assert rows.keys() == arms.keys()
            for arm, replies in rows.items():
                assert replies
                first = check_call(replies[0], task, arms[arm], grade, prompt)
                assert len(replies) == 1 + (first != "accepted")
                if first != "accepted":
                    check_call(replies[1], task, arms[arm], grade, prompt, first)


def matches(heldout, repeats, repo=HERE.parents[3]):
    exact_data(repo, repeats, heldout)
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


def summarize(repo, development, heldout, timings):
    assert set(timings) == {"37", "91"}
    counts, eval_records, dev_records = matches(heldout, development, repo)
    totals = {}
    for tag in ("37", "91"):
        dev_times, held_times = timings[tag]
        for record in (dev_times, held_times):
            assert set(record) == {"calls", "setup_wall_ns"}
            assert type(record["setup_wall_ns"]) is int and record["setup_wall_ns"] > 0
        assert set(held_times["calls"]) == set().union(*eval_records.values())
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
    return result


def archived():
    timings = {seed: [read(HERE / f"{phase}-timing-{seed}.json") for phase in ("development", "heldout")]
               for seed in ("37", "91")}
    return summarize(HERE.parents[3], read(HERE / "development-37.json"), read(HERE / "heldout-37.json"), timings)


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
    timings = {tag: [read(getattr(a, f"{phase}_time_{tag}")) for phase in ("dev", "held")]
               for tag in ("37", "91")}
    print(json.dumps(summarize(a.repo, development, heldout, timings), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

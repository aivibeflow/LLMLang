"""Replay live profile edits with a shared checked graph and independent oracle."""

import argparse
import hashlib
import itertools
import json
import runpy
import subprocess
import sys
import tempfile
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOTYPE = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"


def load(name):
    return json.loads((HERE / f"{name}.json").read_bytes())


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def unique_fields(items):
    value = dict(items)
    if len(value) != len(items):
        raise ValueError("duplicate envelope field")
    return value


def edits(reply):
    try:
        value = json.loads(reply, object_pairs_hook=unique_fields)
    except ValueError:
        return {}
    if type(value) is not dict or set(value) != {"P", "Q", "R", "S"} or any(
        type(text) is not str for text in value.values()
    ):
        return {}
    return value


def fixture(directory, policy):
    revision = policy["baseline"]
    selected = []
    for row in policy["pins"].values():
        path = row["path"]
        assert git("rev-parse", f"{revision}:{path}").decode().strip() == row["blob"]
        selected.append(path)
    for path in git("ls-tree", "-r", "--name-only", revision, "--",
                    PROTOTYPE + "/src", PROTOTYPE + "/tests").decode().splitlines():
        if path.endswith(".py"):
            selected.append(path)
    for path in selected:
        output = directory / path
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_bytes(git("show", f"{revision}:{path}"))
    runner = directory / policy["pins"]["runner"]["path"]
    sys.path.insert(0, str(runner.parent))
    return runpy.run_path(str(runner))


def oracle(case, x, choose):
    if not choose:
        return x + case["offset"], ("fallback",)
    order = ("right", "left") if case["swap"] else ("left", "right")
    return (0 if case["mode"] == "pin" else 5), (*order, "compute")


def measure(engine, policy, cards, capture):
    population = tuple(itertools.product(policy["inputs"], [False, True]))
    assert len(population) == 14
    def graph(profile, source):
        term = engine["parse"](profile, source)
        result = engine["compile_program"](engine["make_program"]("alternate", term))
        engine["validate"](result)
        return result
    base_graphs = [graph(profile, card[1]) for profile, card in cards.items()]
    assert len({engine["encode"](value) for value in base_graphs}) == 1
    def outcome(g, case):
        differences = {"value": 0, "ordered_events": 0}
        for x, choose in population:
            actual = engine["observe"](g, "entry", (x, choose))
            expected = oracle(case, x, choose)
            differences["value"] += actual[0] != expected[0]
            differences["ordered_events"] += actual[1] != expected[1]
        return differences
    result = {}
    for profile, call in capture.items():
        proposal = edits(call["response"])
        cases = {}
        for name, case in policy["expected_cases"].items():
            if name not in proposal:
                cases[name] = {"disposition": "unreadable-envelope"}
                continue
            try:
                candidate = graph(profile, proposal[name])
            except engine["FrontendError"] as error:
                cases[name] = {"disposition": "parse-refused", "reason": str(error)}
                continue
            except engine["RepresentationError"] as error:
                cases[name] = {"disposition": "graph-refused", "reason": str(error)}
                continue
            losses = outcome(candidate, case)
            exact = engine["compile_program"](engine["make_program"]("alternate",
                engine["entry_term"](case["mode"], 0, case["offset"], swap=case["swap"])))
            exact_identity = engine["encode"](candidate) == engine["encode"](exact)
            cases[name] = {"disposition": "semantic-refusal" if any(losses.values()) else "accepted",
                           "observations": len(population), "differences": losses,
                           "matches_expected_graph": exact_identity}
            cases[name]["graph_sha256"] = hashlib.sha256(engine["encode"](candidate)).hexdigest()
        wrong = outcome(graph(profile, cards[profile][1]), policy["expected_cases"]["R"])
        assert wrong == {"value": 0, "ordered_events": 7}
        try:
            graph(profile, cards[profile][1] + ")")
        except engine["FrontendError"]:
            pass
        else:
            raise AssertionError("syntax defect unexpectedly parsed")
        result[profile] = {
            "cases": cases,
            "unsupported": "declared-unsupported" if proposal.get("S") == "UNSUPPORTED" else "unsupported-task-mishandled",
            "wrong_order_control": wrong,
            "response_bytes": len(call["response"].encode()),
            **{key + "_sha256": hashlib.sha256(call[key].encode()).hexdigest() for key in ("prompt", "response")},
        }
    return result


def measure_ready(policy, cards):
    with tempfile.TemporaryDirectory(prefix="rt31-syntax-preflight-") as directory:
        engine = fixture(Path(directory), policy)
        baseline = {}
        for profile, (_, source) in cards.items():
            submitted = engine["parse"](profile, source)
            assert submitted == engine["entry_term"]("op", 0, -4)
            cases = {
                name: engine["render"](profile, engine["entry_term"](case["mode"], 0, case["offset"], swap=case["swap"]))
                for name, case in policy["expected_cases"].items()
            }
            baseline[profile] = {"prompt": load("prompts")[profile],
                                 "response": json.dumps(cases | {"S": "UNSUPPORTED"})}
        observations = measure(engine, policy, cards, baseline)
    return {
        profile: {
            "deterministic_controls_accepted": sum(case["disposition"] == "accepted" for case in row["cases"].values()),
            "wrong_order_control": row["wrong_order_control"],
            "unsupported_control": row["unsupported"],
        }
        for profile, row in observations.items()
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preflight", action="store_true")
    settings = parser.parse_args()
    policy, cards, prompts = map(load, ("protocol", "cards", "prompts"))
    if settings.preflight:
        return {"evidence": "deterministic readiness controls", "profiles": measure_ready(policy, cards)}
    capture = load("live-replies")
    if set(capture) != set(cards):
        raise ValueError("all preregistered live profiles must be recorded")
    assert len({call["agent"] for call in capture.values()}) == len(cards)
    shared = set()
    for profile, card in cards.items():
        assert capture[profile]["prompt"] == prompts[profile]
        preamble, syntax, base, task = prompts[profile].split("\n", 3)
        assert syntax == card[0] and base == "Base: " + card[1]
        shared.add((preamble, task))
    assert len(shared) == 1
    with tempfile.TemporaryDirectory(prefix="rt31-inherited-profiles-") as directory:
        result = measure(fixture(Path(directory), policy), policy, cards, capture)
    pair_counts = {}
    for left, right in itertools.combinations(sorted(result), 2):
        counts = {"both_accepted": 0, "neither_accepted": 0, "left_only": 0, "right_only": 0}
        for case in policy["expected_cases"]:
            pair = tuple(result[profile]["cases"][case]["disposition"] == "accepted" for profile in (left, right))
            names = {(True, True): "both_accepted", (False, False): "neither_accepted",
                     (True, False): "left_only", (False, True): "right_only"}
            counts[names[pair]] += 1
        pair_counts[f"{left} / {right}"] = counts
    return {"profiles": result, "paired_cases": pair_counts,
            "prototype_src_tree": git("rev-parse", f"{policy['baseline']}:{PROTOTYPE}/src").decode().strip(),
            "live_calls": len(capture), "timing_samples": 0}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

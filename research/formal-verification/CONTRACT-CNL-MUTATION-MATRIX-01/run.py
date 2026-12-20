"""Exercise every admitted CNL clause form and compare three review gates."""

import argparse
from collections import Counter
from dataclasses import replace
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import runpy
from statistics import median
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "CONTRACT-CNL-01/run.py"
PRIOR = runpy.run_path(str(SOURCE))
Clause = PRIOR["Clause"]
FORMS = {
    "indexed-result": ("pre", "post"),
    "preserve-array": ("-",),
    "release-once": ("-",),
    "service-opportunity": ("1", "2", "3"),
    "service-completion": ("1", "2", "3"),
}
MODES = ("sentence", "hybrid")
SCOPES = (("assume", "every"), ("ensure", "every"), ("ensure", "some"))


def digest(blob):
    """Address a review packet or source file without changing its content."""
    return sha256(blob).hexdigest()


def forms():
    """Enumerate the independently listed closed vocabulary and all admitted qualifiers."""
    checks = []
    for predicate, arguments in FORMS.items():
        for argument, (role, quantifier), polarity, mode in product(
                arguments, SCOPES, ("affirm", "negate"), MODES):
            clause = Clause("Q1", role, quantifier, polarity, predicate, argument)
            rendered = PRIOR["render"]((clause,), mode)
            assert PRIOR["read_contract"](rendered, mode) == (clause,)
            checks.append({"predicate": predicate, "argument": argument, "role": role,
                           "quantifier": quantifier, "polarity": polarity, "form": mode,
                           "packet_sha256": digest(rendered.encode("utf-8"))})
    return checks


def variants(family):
    """Generate exact render changes, independently of what scenarios detect."""
    baseline = PRIOR["CONTRACTS"][family]
    for index, clause in enumerate(baseline):
        key = clause.id
        yield f"{key}:omit", baseline[:index] + baseline[index + 1:]
        inverted = "negate" if clause.polarity == "affirm" else "affirm"
        yield f"{key}:retain-plus-inverse", (*baseline, replace(clause, id="X1", polarity=inverted))
        yield f"{key}:flip-polarity", (*baseline[:index], replace(clause, polarity=inverted), *baseline[index + 1:])
        if clause.role == "ensure":
            yield f"{key}:weaken-quantifier", (*baseline[:index], replace(clause, quantifier="some"),
                                              *baseline[index + 1:])
        for argument in FORMS[clause.predicate]:
            if argument != clause.argument:
                yield f"{key}:change-argument-to-{argument}", (
                    *baseline[:index], replace(clause, argument=argument), *baseline[index + 1:])
    for name, mutant in PRIOR["changes"](family).items():
        yield f"historical:{name}", mutant


def timed(action, repeats, clock):
    """Time repeatable local evaluation without assigning operator time."""
    observations = []
    for _ in range(repeats):
        start = clock()
        verdict = action()
        observations.append(clock() - start)
    return verdict, observations


def compare(family, timing, repeats):
    """Replay intended semantics, presentation-only checks and exact roster binding."""
    baseline = PRIOR["normalize"](PRIOR["CONTRACTS"][family])
    rows = tuple(PRIOR["subjects"](family))
    oracle = [PRIOR["expected"](family, row) for row in rows]
    assert PRIOR["assess"](baseline, rows) == oracle
    results = []
    samples = {}
    for name, clauses in (("baseline", baseline), *variants(family)):
        if not clauses:
            for mode in MODES:
                for candidate in (lambda: PRIOR["render"](clauses, mode),
                                  lambda: PRIOR["read_contract"](f"Profile {PRIOR['VERSION']}\n", mode)):
                    try:
                        candidate()
                    except ValueError as refusal:
                        assert str(refusal) == "missing or repeated clause identifier"
                    else:
                        raise AssertionError("An empty review packet was accepted")
            results.append({"case": name, "packet": "refused-empty-clause-roster"})
            continue
        for mode in MODES:
            content = PRIOR["render"](clauses, mode)
            expected_packet = PRIOR["render"](baseline, mode)

            def syntax():
                return PRIOR["read_contract"](content, mode) == PRIOR["normalize"](clauses)

            def scenarios():
                reconstructed = PRIOR["read_contract"](content, mode)
                return PRIOR["assess"](reconstructed, rows) == oracle

            def exact_scope():
                reconstructed = PRIOR["read_contract"](content, mode)
                return reconstructed == baseline and digest(content.encode()) == digest(expected_packet.encode())

            verdicts = {}
            for key, function in (("round_trip", syntax), ("scenarios", scenarios), ("exact_packet", exact_scope)):
                answer, elapsed = timed(function, repeats, perf_counter_ns) if timing else (function(), [])
                verdicts[key] = answer
                samples.setdefault(mode, {}).setdefault(key, []).extend(elapsed)
            assert verdicts["round_trip"]
            assert verdicts["exact_packet"] == (name == "baseline")
            results.append({"case": name, "form": mode, "expected_observations": len(rows),
                            "packet_sha256": digest(content.encode()), **verdicts})
    counts = Counter()
    for row in results:
        if row.get("form"):
            counts["parsed_packets"] += 1
            if row["case"] != "baseline":
                counts["changed_typed_packets"] += 1
                counts["scenario_detected"] += not row["scenarios"]
                counts["scenario_indistinguishable"] += row["scenarios"]
                counts["exact_roster_refused"] += not row["exact_packet"]
        else:
            counts["empty_roster_refused"] += 1
    return {"case_results": results, "totals": counts}, samples


def main():
    """Write deterministic conformance observations plus optional measured gate costs."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--time", type=Path)
    parser.add_argument("--repetitions", type=int, default=11)
    args = parser.parse_args()
    outcomes = {}
    elapsed = {}
    for family in PRIOR["CONTRACTS"]:
        outcomes[family], elapsed[family] = compare(family, args.time is not None, args.repetitions)
    forms_checked = forms()
    assert len(forms_checked) == 120
    metadata = {"python": platform.python_version(), "source_sha256": {
        "original_runner": digest(SOURCE.read_bytes()), "differential_runner": digest(Path(__file__).read_bytes())
    }}
    args.out.write_text(json.dumps(metadata | {"form_checks": forms_checked, "family_checks": outcomes},
                                   indent=2) + "\n")
    if args.time:
        medians = {family: {mode: {check: median(rows) for check, rows in checks.items()}
                           for mode, checks in modes.items()} for family, modes in elapsed.items()}
        args.time.write_text(json.dumps(metadata | {"repetitions": args.repetitions,
                                                    "kernel": platform.release(),
                                                    "cpus": sorted(os.sched_getaffinity(0)),
                                                    "elapsed_ns": elapsed, "median_ns": medians}, indent=2) + "\n")


if __name__ == "__main__":
    main()

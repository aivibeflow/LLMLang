"""Recompute native state transitions and Rust profile verdicts from exact receipts."""

import argparse
from collections import Counter
from itertools import product
import json
from pathlib import Path
import re

POLICIES = {"flat": "forbidden", "embedded": "copyable"}


def evaluate(raw):
    """Cross-check the state stream against the public bodies and finite invariant domain."""
    domains = {(lower, upper) for lower, upper in product(range(3), repeat=2) if lower <= upper}
    distributions = Counter()
    observations = {}
    for layout, records in raw["layouts"].items():
        assert len(records["native"]) == 4
        archive = records["author"]
        assert archive["published_copy_policy"] == POLICIES[layout]
        assert archive["authored_owned_transition"]["status"] == "UNSUPPORTED"
        refusals = archive["embedded_move_only_refusals"]
        assert len(refusals) == (3 if layout == "embedded" else 0)
        assert all(row["status"] == "UNSUPPORTED" for row in refusals)
        for native in records["native"]:
            version, optimize = native["version"], native["build_optimization_requested"]
            source = native["export"]
            selected = source["function"]
            binding = source["binding"]
            assert source["import_status"] == "unchecked"
            assert binding["implHash"] == selected["implHash"] == archive["providers"][int(version) - 1]
            assert binding["interfaceHash"] == archive["interface"]
            assert selected["functionSignatureHash"] == archive["signature_hash"]
            for record in source["structures"].values():
                assert record["declared_copy_policy"] == POLICIES[layout]
            writes = [(target, int(value)) for target, value in
                      re.findall(r"\b(?:self|owner)(?:\.cell)?\.(lower|upper)\s*=\s*([0-9]+)",
                                 selected["canonicalBody"])]
            assert writes == ([("upper", 2)] if version == "1" else [("upper", 2), ("lower", 2)])
            results = {}
            for start_lower, start_upper, end_lower, end_upper in native["observation"]:
                assert (start_lower, start_upper) not in results
                assert (start_lower, start_upper) in domains
                state = {"lower": start_lower, "upper": start_upper}
                for field, value in writes:
                    state[field] = value
                    assert (state["lower"], state["upper"]) in domains
                assert (end_lower, end_upper) == (state["lower"], state["upper"])
                results[start_lower, start_upper] = (end_lower, end_upper)
            assert len(results) == 6 and set(results) == domains
            assert native["exit"] == 0 and not native["stderr"]
            flags = [arg for arg in native["compiler"]["arguments"] if arg.startswith("opt-level=")]
            assert flags == (["opt-level=3"] if optimize else [])
            controls = {}
            for control, refusal in (("copy_bound", "E0277"), ("read_after_assignment", "E0382")):
                result = native["controls"][control]
                assert result["codes"] == ([refusal] if layout == "flat" else [])
                assert (result["exit"] == 0) == (layout == "embedded")
                controls[control] = result["codes"]
                distributions["copy_controls_passed" if result["exit"] == 0 else "copy_controls_refused"] += 1
            name = f"{layout}_v{version}_{'O3' if optimize else 'O0'}"
            assert name not in observations
            distributions["matched_native_builds"] += 1
            distributions["executed_state_transitions"] += len(results)
            observations[name] = {"states": native["observation"], "native_compiler_flags": flags,
                                  "copy_policy": POLICIES[layout], "copy_controls": controls}
    assert len(observations) == 8
    return {"cells": observations, "counts_per_seed": dict(distributions)}


def main():
    """Compare stable outcomes between two separately authored native sequences."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    first, second = (json.loads(path.read_text()) for path in (args.first, args.second))
    assert (first["seed"], second["seed"]) == ("37", "91")
    for key in ("baseline", "native_source", "sources", "server", "rustc"):
        assert first[key] == second[key]
    observed = evaluate(first)
    assert observed == evaluate(second)
    print(json.dumps(observed, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

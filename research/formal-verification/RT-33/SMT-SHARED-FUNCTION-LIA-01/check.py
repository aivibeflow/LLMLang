"""Capture actual local solver decisions and exact projections for a fixed theory fixture."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
QUERIES = json.loads((HERE / "queries.json").read_bytes())
PROFILE = "research/formal-verification/RT-33/SMT-INITIAL-CAPABILITIES-01/capabilities.json"
PINS = {
    "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
    "cvc5": "6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102",
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def render(query):
    return "\n".join((f"(set-logic {query['logic']})", *query["declarations"],
                      *(f"(assert {term})" for term in query["assertions"]))) + "\n"


def run(name, executable, submitted, options=()):
    typical = ["-in", "-smt2"] if name == "z3" else ["--lang=smt2"]
    command = [executable, *typical, *options]
    proc = subprocess.run(command, input=submitted, capture_output=True, text=True, timeout=10, check=False)
    return {"command_options": [*typical, *options], "submitted": submitted, "sha256": sha(submitted.encode()),
            "exit": proc.returncode, "stdout": proc.stdout, "stderr": proc.stderr}


def request(wire, prefix=""):
    return f"{prefix}(set-option :produce-models true)\n{wire}(check-sat)\n"


def followup(name, executable, decision, instruction, budget=()):
    return run(name, executable, decision["submitted"] + instruction + "\n(exit)\n", budget)


def observations(paths):
    selected = {}
    for label, subject in QUERIES.items():
        base = render(subject)
        scope = [PLAN["id"], label, "satisfiability_of_assertions", PLAN["baseline"], subject["logic"],
                 sha(base.encode()), subject["projection"]]
        query = {"scope": scope, "scope_sha256": sha(json.dumps(scope, separators=(",", ":")).encode()),
                 "wire": base, "solvers": {}}
        for name, path in paths.items():
            first = run(name, path, request(base))
            result = {"decision": first}
            if first["exit"] == 0 and first["stdout"] == "sat\n" and not first["stderr"]:
                projection_request = f"(get-value ({' '.join(subject['projection'])}))"
                result["model"] = followup(name, path, first, projection_request)
            query["solvers"][name] = result
        selected[label] = query

    exact = selected["mixed_conflict"]["wire"]
    controls = {}
    for name, path in paths.items():
        budget = () if name == "z3" else ("--rlimit=1",)
        prefix = "(set-option :rlimit 1)\n" if name == "z3" else ""
        capped = run(name, path, request(exact, prefix), budget)
        reason = None
        if capped["exit"] == 0 and capped["stdout"] == "unknown\n":
            reason = followup(name, path, capped, "(get-info :reason-unknown)", budget)
        changed = exact.replace("(declare-const q Int)", "(declare-const q Bool)")
        nominal = exact.replace("(declare-const q Int)", "(declare-sort Wrong 0)\n(declare-const q Wrong)")
        controls[name] = {"resource_limit": capped, "resource_reason": reason,
                          "wrong_bool_sort": run(name, path, request(changed)),
                          "wrong_nominal_sort": run(name, path, request(nominal))}
    return selected, controls


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "z3", "cvc5"):
        parser.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    args = parser.parse_args()
    paths = {name: getattr(args, name) for name in PINS}
    assert {key: sha(path.read_bytes()) for key, path in paths.items()} == PINS
    profile = subprocess.check_output(["git", "-C", args.checkout, "show", f"{PLAN['baseline']}:{PROFILE}"])
    assert profile == (args.checkout / PROFILE).read_bytes()
    manifest = json.loads(profile)
    assert manifest["status"] == "research_only"
    assert "uninterpreted_function_application" in manifest["out_of_scope"]
    assert "unlisted_theory_combinations" in manifest["out_of_scope"]
    capabilities = {"status": "unsupported_by_frozen_research_profile", "production_probe": "unexercised",
                    "manifest_sha256": sha(profile), "manifest_path": PROFILE,
                    "unsupported": ["uninterpreted_function_application", "unlisted_theory_combinations"]}
    raw, controls = observations(paths)
    inputs = {name: sha((HERE / name).read_bytes()) for name in ("check.py", "protocol.json", "queries.json", "diagnostic-addendum.json")}
    versions = {key: subprocess.check_output([path, "--version"], text=True).splitlines()[0] for key, path in paths.items()}
    print(json.dumps({"baseline": PLAN["baseline"], "tool_sha256": PINS, "versions": versions, "exact_inputs": inputs,
                      "capability": capabilities, "comparative": raw, "controls": controls}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Replay exact array-frame scopes and reject misbound finite derivations."""

import argparse
from copy import deepcopy
from hashlib import file_digest, sha256
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ARRAY_MODEL = HERE.parent / "SMT-ARRAY-FRAME-01/Frames.lean"
ARRAY_MODEL_DIGEST = "f442e7c3dddfc16dccaefd3b4887b610c66dea15f2d05aa81646a992ae80af3d"
CONTRACT_DIGEST = "a5c7f5eaaedd9e373db06a77f0c01e20f145d1e70a89c1a11f018b831dade7b7"
PROOF_DIGEST = "e1cae9f1706d78c4ff01de2c2c64a9e98e41aab6a3d73c5dd3de205fc0e962e6"
TOOLS = {
    "lean": "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00",
    "z3": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
    "cvc5": "6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102",
}
CASE_THEOREMS = {
    "full": "HeaderFrame.composed",
    "missing_first": "HeaderFrame.missing_first",
    "missing_second": "HeaderFrame.missing_second",
    "shared_payload": "HeaderFrame.shared_payload",
}
STEPS = [
    {"rule": "positive_offset_frame", "update": "first", "guard": "firstPayload",
     "input": "before", "output": "afterFirst", "read": "header"},
    {"rule": "positive_offset_frame", "update": "second", "guard": "secondPayload",
     "input": "afterFirst", "output": "afterSecond", "read": "header"},
]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def replay(binary, arguments, work, data=None, lean_path=None):
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}
    if lean_path is not None:
        env["LEAN_PATH"] = str(lean_path)
    result = subprocess.run([binary, *arguments], input=data, cwd=work, env=env,
                            text=True, capture_output=True, timeout=35, check=False)
    require(result.returncode == 0 and not result.stderr, f"{binary.name}: {result.stderr or result.stdout}")
    return result.stdout


def wire(source, active, case):
    """Translate the one pinned source structure into SMT-LIB for comparison only."""
    lines = ["(set-logic QF_AUFLIA)"]
    for name in source["integer_inputs"]:
        lines.append(f"(declare-const {name} Int)")
    array = source["array_input"]
    lines.append(f"(declare-const {array} (Array Int Int))")
    for update in source["updates"]:
        op, base, offset = update["address"]
        lines.append(f"(define-fun {update['output']} () (Array Int Int) "
                     f"(store {update['input']} ({op} {base} {offset}) {update['value']}))")
    for name in active:
        kind, offset = source["guards"][name]
        require(kind == "positive", "unsupported fixture guard")
        lines.append(f"(assert (! (<= 1 {offset}) :named {name}))")
    frame = source["preserves"]
    index = frame["address"]
    preserved = f"(= (select {frame['output']} {index}) (select {frame['input']} {index}))"
    if case == "shared_payload":
        lines += ["(assert (= header 0))", "(assert (= firstOffset 1))",
                  "(assert (= secondOffset 1))", "(assert (= (select before header) 0))",
                  f"(assert {preserved})", "(assert (= (select afterSecond 1) 20))"]
    else:
        lines.append(f"(assert (! (not {preserved}) :named frameViolation))")
    return "\n".join([*lines, "(check-sat)", "(exit)", ""])


def decide(certificate, request):
    """Admit only the exact two-step checked derivation for the bound fixture."""
    if certificate["binding"] != request:
        return "binding_mismatch"
    if request["polarity"] != "negated_frame":
        return "unsupported_polarity"
    if certificate["steps"] != STEPS or certificate["conclusion"] != "HeaderFrame.composed":
        return "unsupported_step_or_frame_link"
    if any(step["guard"] not in request["active_guards"] for step in STEPS):
        return "missing_guard"
    return "checked_fixture"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in TOOLS:
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    binaries = {name: getattr(args, name).resolve() for name in TOOLS}
    for name, binary in binaries.items():
        with binary.open("rb") as executable:
            require(file_digest(executable, "sha256").hexdigest() == TOOLS[name], f"unexpected {name}")
    source_bytes = (HERE / "contract.json").read_bytes()
    require(digest(source_bytes) == CONTRACT_DIGEST, "source contract differs")
    source = json.loads(source_bytes)
    lean_model = (HERE / "Header.lean").read_bytes()
    array_model = ARRAY_MODEL.read_bytes()
    require(digest(lean_model) == PROOF_DIGEST, "proof theorem identities differ")
    require(digest(array_model) == ARRAY_MODEL_DIGEST, "array frame lemma differs")
    proof_identity = {"lean_sha256": TOOLS["lean"], "array_lemma_sha256": digest(array_model),
                      "proof_module_sha256": digest(lean_model)}
    guard_sets = {"full": list(source["guards"]), "missing_first": ["secondPayload"],
                  "missing_second": ["firstPayload"], "shared_payload": list(source["guards"])}
    with TemporaryDirectory(prefix="llmlang-header-frame-") as directory:
        work = Path(directory)
        (work / "Frames.lean").write_bytes(array_model)
        (work / "Header.lean").write_bytes(lean_model)
        replay(binaries["lean"], ["-DwarningAsError=true", "-o", "Frames.olean", "Frames.lean"],
               work, lean_path=work)
        axioms = replay(binaries["lean"], ["-DwarningAsError=true", "Header.lean"],
                        work, lean_path=work).splitlines()
        require(len(axioms) == 5 and all(any(f"'{name}'" in row for row in axioms)
                                        for name in CASE_THEOREMS.values()),
                "expected Lean reports for all witnesses and refutations")
        versions = {name: replay(binary, ["--version"], work).splitlines()[0]
                    for name, binary in binaries.items()}
        cases = {}
        for case, active in guard_sets.items():
            query = wire(source, active, case)
            binding = {
                "profile": source["profile"], "scope": source["scope"],
                "evidence_profile": "two-payload-header-frame-v1",
                "polarity": "witness" if case == "shared_payload" else "negated_frame",
                "active_guards": active, "source_sha256": CONTRACT_DIGEST,
                "query_sha256": digest(query.encode()), **proof_identity,
            }
            status = "unsat" if case == "full" else "sat"
            solvers = {}
            for tool, flags in (("z3", ["-in", "-smt2"]), ("cvc5", ["--lang=smt2"])):
                stdout = replay(binaries[tool], flags, work, data=query)
                require(stdout == status + "\n", f"unexpected solver result for {case}")
                solvers[tool] = {"arguments": flags, "stdout": stdout}
            candidate = {"binding": binding, "steps": STEPS, "conclusion": "HeaderFrame.composed"}
            cases[case] = {"query": query, "binding": binding, "solver": solvers,
                           "lean_theorem": CASE_THEOREMS[case],
                           "frame_admission": decide(candidate, binding)}

    full = cases["full"]["binding"]
    candidate = {"binding": full, "steps": STEPS, "conclusion": "HeaderFrame.composed"}
    wrong_guard = deepcopy(candidate)
    wrong_guard["steps"][1]["guard"] = "firstPayload"
    wrong_link = deepcopy(candidate)
    wrong_link["steps"][1]["input"] = "before"
    stale_scope = {**candidate, "binding": {**full, "scope": "other-contract"}}
    controls = {
        "replayed_on_missing_guard_query": decide(candidate, cases["missing_first"]["binding"]),
        "wrong_guard": decide(wrong_guard, full),
        "skipped_intermediate_state": decide(wrong_link, full),
        "stale_scope": decide(stale_scope, full),
    }
    require([case["frame_admission"] for case in cases.values()] ==
            ["checked_fixture", "missing_guard", "missing_guard", "unsupported_polarity"],
            "frame disposition differs")
    require(controls == {
        "replayed_on_missing_guard_query": "binding_mismatch",
        "wrong_guard": "unsupported_step_or_frame_link",
        "skipped_intermediate_state": "unsupported_step_or_frame_link",
        "stale_scope": "binding_mismatch",
    }, "control disposition differs")
    print(json.dumps({"python": platform.python_version(), "tools": versions, "tool_hashes": TOOLS,
                      "lean_axioms": axioms, "cases": cases, "certificate": candidate,
                      "negative_controls": controls}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

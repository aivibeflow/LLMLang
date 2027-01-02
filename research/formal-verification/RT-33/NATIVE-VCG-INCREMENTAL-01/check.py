"""Check scoped SMT push/pop and reset on exact typed scalar queries."""

import argparse
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
DIRECT = HERE.parent / "NATIVE-VCG-DIRECT-SMT-01"
PIN = "e93cf268bb08d26114fed229baab0d7da3249a36"
ENV = environ | {"LC_ALL": "C"}
HEADER = ["(set-logic QF_LIA)", "(declare-const n Int)"]
OPTIONS = ["(set-option :produce-models true)"]
CANDIDATES = ("guarded.agrees", "changed-guard-cut", "increment.agrees", "missing-overflow",
              "saturating.agrees", "pretend-success")


def sha(raw):
    """Identify the full request or executable rather than just its check command."""
    return sha256(raw).hexdigest()


def scoped(raw):
    """Decode the narrow pinned wire into its exact ordered assertion pair."""
    first, second, domain, proposition, check = raw.splitlines()
    assert [first, second] == HEADER and check == "(check-sat)"
    assert domain.startswith("(assert ") and proposition.startswith("(assert ")
    return domain, proposition


def wire(lines):
    """Preserve canonical command boundaries and line endings."""
    return "\n".join(lines) + "\n"


def run(executable, backend, lines):
    """Execute the exact replay stream using the pinned solver protocol."""
    arguments = ["-in", "-smt2"] if backend == "z3" else ["--lang=smt2", "--incremental"]
    process = subprocess.run([executable, *arguments], input=wire(lines), env=ENV,
                             capture_output=True, text=True, timeout=20, check=True)
    assert not process.stderr, process.stderr
    return process.stdout.splitlines()


def expected_value(lines):
    """Read the one exact model slot from a complete selected SAT response."""
    assert len(lines) == 2 and lines[0] == "sat"
    value = re.fullmatch(r"\(\(n (\d+|\(- \d+\))\)\)", lines[1])
    assert value, lines
    return int(value[1]) if value[1].isdigit() else -int(value[1][3:-1])


def query_schedule(cases):
    """Retain paired fresh requests and explicit state transitions for a persistent session."""
    stream = [*OPTIONS, *HEADER]
    expected = []
    for index, name in enumerate(CANDIDATES):
        domain, predicate = scoped(cases[name]["wire_smt2"])
        status = cases[name]["searches"]["cvc5"]["search"]
        queries = ["(check-sat)"] + (["(get-value (n))"] if status == "sat" else [])
        if index in (2, 4):
            stream += ["(reset)", *OPTIONS, *HEADER]
        stream += ["(push 1)", domain, "(push 1)", predicate, *queries, "(pop 1)", "(pop 1)"]
        expected.append((name, status, [*OPTIONS, *HEADER, domain, predicate, *queries, "(exit)"]))
    domain, predicate = scoped(cases[CANDIDATES[0]]["wire_smt2"])
    stream += ["(push 1)", domain, predicate, "(check-sat)", "(pop 1)", "(exit)"]
    expected.append((CANDIDATES[0], "unsat", [*OPTIONS, *HEADER, domain, predicate, "(check-sat)", "(exit)"]))
    return stream, expected


def verify_replies(args, backend, stream, schedule, cases, adapter):
    """Match each persistent reply to a fresh full request and independently replay every model slot."""
    actual = iter(run(getattr(args, backend), backend, stream))
    rows = []
    for label, status, cold in schedule:
        expected_count = 2 if status == "sat" else 1
        incremental = [next(actual) for _ in range(expected_count)]
        fresh = run(getattr(args, backend), backend, cold)
        assert fresh[0] == incremental[0] == status and len(fresh) == expected_count
        case = cases[label]
        query = case["typed_query"]
        outcome = {"label": label, "scope_sha256": case["wire_sha256"],
                   "full_typed_subject": query["subject"], "fresh_request_sha256": sha(wire(cold).encode()),
                   "incremental": incremental, "fresh": fresh}
        if status == "sat":
            models = [expected_value(output) for output in (incremental, fresh)]
            sort = adapter["decode"](query["formula"])
            assert all(query["lower"] <= value <= query["upper"] and
                       adapter["evaluate"](sort, value) for value in models)
            outcome["witnesses"] = models
        rows.append(outcome)
    assert next(actual, None) is None
    return rows


def main():
    """Reproduce both persistent sessions and every independent exact-context check."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("z3", "cvc5"):
        parser.add_argument(tool, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    path = DIRECT / "evidence.json"
    raw = path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    cases = json.loads(raw)["cases"]
    adapter = runpy.run_path(str(HERE.parent / "NATIVE-VCG-INDEPENDENT-01/check.py"))
    direct = runpy.run_path(str(DIRECT / "check.py"))
    # The second reader validates the frozen typed statement against the independently decoded wire.
    for name in CANDIDATES:
        item = cases[name]
        assert sha(item["wire_smt2"].encode()) == item["wire_sha256"]
        typed = item["typed_query"]
        adapter["validate_binding"](item["wire_smt2"], typed["formula"], typed["lower"], typed["upper"])
    adapter = {"decode": lambda value: decode(value, direct["Term"]), "evaluate": direct["evaluate"]}
    stream, schedule = query_schedule(cases)
    outcomes = {name: verify_replies(args, name, stream, schedule, cases, adapter) for name in ("z3", "cvc5")}
    assert all(result[-1]["scope_sha256"] == result[0]["scope_sha256"] for result in outcomes.values())
    unsat = outcomes["z3"][0]
    sat = outcomes["z3"][1]
    assert unsat["scope_sha256"] != sat["scope_sha256"]
    assert unsat["incremental"] == ["unsat"] and sat["incremental"][0] == "sat"
    print(json.dumps({"base_revision": PIN, "python": platform.python_version(), "query_receipt_sha256": sha(raw),
                      "tools_sha256": {name: sha(getattr(args, name).read_bytes()) for name in outcomes},
                      "persistent_wire": wire(stream), "outcomes": outcomes,
                      "command_only_reuse_refused": {"unsat_scope": unsat["scope_sha256"],
                                                     "satisfiable_scope": sat["scope_sha256"]}},
                     sort_keys=True, indent=2))


def decode(value, term):
    """Restore exact typed term constructors for witness replay."""
    assert set(value) == {"op", "sort", "args", "atom"}
    return term(value["op"], value["sort"], tuple(decode(a, term) for a in value["args"]), value["atom"])


if __name__ == "__main__":
    main()

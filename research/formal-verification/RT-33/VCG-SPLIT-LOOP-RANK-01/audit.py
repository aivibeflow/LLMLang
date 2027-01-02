"""Check each captured split counterexample disjunct with an independent oracle."""

import argparse
import hashlib
from itertools import product
import json
import operator
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
MAX = 2**64 - 1
ARM = ("callback", "match", "miss", "terminal")
EXPECTED = {
    "reference": (False, False, False, False),
    "stutter": (False, False, True, False),
    "skip": (False, False, True, False),
    "repeat_tail": (False, False, False, True),
}
FUNCTIONS = {"and": lambda *v: all(v), "or": lambda *v: any(v), "not": operator.not_,
             "=": operator.eq, "<": operator.lt, "<=": operator.le, "+": operator.add}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def parse(raw):
    levels = [[]]
    for token in re.findall(r"[()]|[^\s()]+", raw):
        if token == "(":
            levels.append([])
        elif token == ")":
            node = levels.pop()
            levels[-1].append(node)
        else:
            levels[-1].append(token)
    assert len(levels) == 1
    return levels[0]


def evaluate(term, context):
    if isinstance(term, str):
        return int(term) if term.isdecimal() else context[term]
    name, *fields = term
    return FUNCTIONS[name](*(evaluate(field, context) for field in fields))


def solve(z3, query):
    return subprocess.check_output([z3, "-in", "-smt2"], input=query + "\n(check-sat)\n", text=True, timeout=10).strip()


def split_wire(raw):
    headers = parse(raw)
    assert headers[0] == ["define-fun", "max_usize", [], "Int", str(MAX)]
    assert headers[1:5] == [["declare-const", name, typ] for name, typ in (
        ("len", "Int"), ("start", "Int"), ("end", "Int"), ("matched", "Bool"),
    )]
    tags = [row[0] for row in headers[5:]]
    assert tags == ["assert", "assert"]
    invariant, (disjunction, *tests) = [row[1] for row in headers[5:]]
    assert disjunction == "or" and len(tests) == 4
    return invariant, tests


def bounded(case, wire):
    invariant, tests = split_wire(wire)
    rows = [(length, start, end, matched)
            for length in range(6) for start in range(length + 1)
            for end in range(start, length + 1) for matched in (False, True)]
    directed = [(MAX, MAX-2, MAX-2), (MAX, MAX-2, MAX-1), (MAX, MAX, MAX)]
    rows.extend((*row, matched) for row, matched in product(directed, (False, True)))
    violations = dict.fromkeys(ARM, 0)
    first = {}
    decreasing_exact_failures = 0
    for length, start, end, matched in rows:
        context = {"len": length, "start": start, "end": end, "matched": matched,
                   "max_usize": MAX, "true": True, "false": False}
        assert evaluate(invariant, context)
        step = {"stutter": 0, "skip": 2}.get(case, 1)
        active = end < length
        following = end + step
        results = (False, False, active and not matched and (following != end+1 or following > length),
                   not active and case == "repeat_tail")
        assert tuple(evaluate(item, context) for item in tests) == results
        if active and not matched and following <= length:
            assert (length - following < length - end) == (step != 0)
            decreasing_exact_failures += bool(results[2] and following > end)
        for arm, failed in zip(ARM, results, strict=True):
            violations[arm] += failed
            if failed:
                first.setdefault(arm, [length, start, end, matched])
    assert tuple(bool(violations[arm]) for arm in ARM) == EXPECTED[case]
    return {"head_rows": len(rows), "directed": len(directed)*2, "violations": violations, "first_witness": first,
            "skipping_with_in_bounds_decrease": decreasing_exact_failures}


def render(node):
    return node if isinstance(node, str) else "(" + " ".join(map(render, node)) + ")"


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("raw", "z3", "lean"):
        cli.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    arg = cli.parse_args()
    ordinary = json.loads(arg.raw.read_bytes())
    assert sha(arg.z3) == ordinary["z3_sha256"]
    assert sha(arg.lean) == "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
    checks = {}
    for case, row in ordinary["ordinary"].items():
        roles = row["sequence_rows"]
        if case == "unsupported":
            assert not roles and row["assertions"] is None and row["status"] == "UNSUPPORTED"
            checks[case] = {"selected_query": None}
            continue
        assert {role["kind"] for role in roles} == {"body_conformance", "public_refinement"}
        assert all(role["implementation_hash"] == row["implementation"] for role in roles)
        wire = row["assertions"]
        checks[case] = bounded(case, wire)
        checks[case]["fresh_z3"] = solve(arg.z3, wire)
        assert checks[case]["fresh_z3"] == ("unsat" if case == "reference" else "sat")
    modified = parse(ordinary["ordinary"]["stutter"]["assertions"])
    del modified[-1][1][3]  # Miss is the third fault arm (after the disjunction operator).
    omitted_wire = "\n".join(map(render, modified))
    status = solve(arg.z3, omitted_wire)
    assert status == "unsat"

    lean_source = HERE / "Rank.lean"
    proof = subprocess.check_output([arg.lean, "-DwarningAsError=true", lean_source], text=True, timeout=30).splitlines()
    assert len(proof) == 6 and all("sorryAx" not in row and "native" not in row for row in proof)
    print(json.dumps({"source_sha256": sha(arg.raw), "auditor_sha256": sha(Path(__file__)), "rank_sha256": sha(lean_source),
                      "lean_version": subprocess.check_output([arg.lean, "--version"], text=True).strip(), "axioms": proof,
                      "checks": checks, "omitted_miss_arm": {"wire": omitted_wire, "detached_z3": status}}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

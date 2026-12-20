"""Validate each finite generic vector-tail length, destination and frame conjunct separately."""

import argparse
from hashlib import file_digest
from itertools import product
import json
from pathlib import Path
import re
import subprocess


def digest(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def parse(wire):
    tokens = iter(re.findall(r"\(|\)|[^\s()]+", wire))

    def group():
        fields = []
        for token in tokens:
            if token == ")":
                return fields
            fields.append(group() if token == "(" else token)
        raise ValueError("unfinished emitted term")

    forms = []
    for start in tokens:
        assert start == "("
        forms.append(group())
    return forms


def boolean(value):
    assert type(value) is bool
    return value


def integer(value):
    assert type(value) is int
    return value


def evaluate(term, environment):
    if isinstance(term, str):
        return int(term) if term.isdecimal() else environment[term]
    operator, *args = term
    values = [evaluate(argument, environment) for argument in args]
    if operator == "=":
        a, b = values
        assert type(a) is type(b) and type(a) in {str, int}
        return a == b
    if operator == "ite":
        condition, yes, no = values
        assert type(yes) is type(no)
        return yes if boolean(condition) else no
    if operator == "=>":
        left, right = map(boolean, values)
        return not left or right
    if operator == "and":
        return all(map(boolean, values))
    if operator == "not":
        value, = values
        return not boolean(value)
    if operator == "+":
        return sum(map(integer, values))
    if operator == "<":
        left, right = map(integer, values)
        return left < right
    if operator == "<=":
        left, right = map(integer, values)
        return left <= right
    if operator in {"before", "after"}:
        address, = values
        return environment[operator](integer(address))
    raise ValueError(f"unsupported exact formula operator {operator}")


def components(wire):
    declarations = [
        ["declare-sort", "Element", "0"],
        ["declare-const", "initial", "Int"],
        ["declare-const", "probe", "Int"],
        ["declare-const", "value", "Element"],
        ["declare-fun", "before", ["Int"], "Element"],
    ]
    terms = parse(wire)
    assert terms[:5] == declarations and len(terms) == 8
    definition, domain, check = terms[5:]
    assert definition[:4] == ["define-fun", "after", [["i", "Int"]], "Element"]
    assert domain[0] == "assert" and len(domain) == 2
    assert check[0] == "assert" and check[1][0] == "not" and check[1][1][0] == "and"
    claims = check[1][1][1:]
    assert len(claims) == 3
    return definition[4], domain[1], check[1], claims


def modeled_effect(source):
    append = "vector::push(output, value);" in source
    overwrite = "output[0] = value;" in source
    assert append != overwrite
    return "append" if append else "overwrite"


def finite_rows(wire, source):
    after, assumption, aggregate, parts = components(wire)
    mode = modeled_effect(source)
    labels = ("a", "b")
    rows = []
    for length in range(4):
        for old in product(labels, repeat=length):
            for moving, default, probe in product(labels, labels, range(length + 1)):
                init = list(old)

                def before(address):
                    return init[address] if 0 <= address < len(init) else default

                environment = {"initial": length, "probe": probe, "value": moving, "before": before}
                def modeled_after(address):
                    return evaluate(after, environment | {"i": address})

                env = environment | {"after": modeled_after}
                independent_memory = dict(enumerate(old))
                # This is a total map projection. Overwrite at empty length has no native vector step.
                write_address = length if mode == "append" else 0
                independent_memory[write_address] = moving
                after_length = length + (mode == "append")
                projected = [after_length == length + 1, independent_memory.get(length, default) == moving,
                             probe >= length or independent_memory.get(probe, default) == before(probe)]
                observed = [boolean(evaluate(claim, env)) for claim in parts]
                violation = boolean(evaluate(aggregate, env))
                assert boolean(evaluate(assumption, env)) and projected == observed
                assert violation == (not all(projected))
                rows.append({"initial": old, "incoming": moving, "before_default": default, "probe": probe,
                             "write_address": write_address, "native_step_in_scope": length > 0 or mode == "append",
                             "length": observed[0], "tail_equality": observed[1], "prefix_at_probe": observed[2],
                             "violation": violation})
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordinary", type=Path)
    parser.add_argument("z3", type=Path)
    args = parser.parse_args()
    observation = json.loads(args.ordinary.read_bytes())
    assert digest(args.z3) == observation["z3_sha256"]
    comparisons = {}
    for case in ("append", "overwrite"):
        row = observation["ordinary"][case]
        wire = row["assertions"]
        finite = finite_rows(wire, row["source"])
        expected = "unsat" if case == "append" else "sat"
        result = subprocess.run([args.z3, "-in", "-smt2"], input=wire + "\n(check-sat)\n(exit)\n",
                                capture_output=True, text=True, timeout=8, check=True)
        assert result.stdout.strip() == expected and not result.stderr
        parts = ("length", "tail_equality", "prefix_at_probe")
        counts = {part: sum(not valuation[part] for valuation in finite) for part in parts}
        comparisons[case] = {"rows": finite, "size": len(finite), "failed_conjuncts": counts,
                             "violation_count": sum(row["violation"] for row in finite),
                             "detached_solver_result": result.stdout.strip()}
    print(json.dumps({"baseline": observation["baseline"], "ordinary_sha256": digest(args.ordinary),
                      "audit_sha256": digest(Path(__file__)), "comparisons": comparisons},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

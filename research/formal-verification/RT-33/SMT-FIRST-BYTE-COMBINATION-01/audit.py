"""Independently compare bounded source steps to the actual mixed first-byte assertions."""

import argparse
from dataclasses import dataclass
from hashlib import file_digest
from itertools import product
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ALPHABET = (0, 128, 255)
CASES = ("reference", "wrong_comparison", "wrong_position", "skipped_byte")
BV8_SORT = ["_", "BitVec", "8"]


@dataclass(frozen=True)
class Byte:
    """Represent an eight-bit value separately from an integer address."""
    value: int

    def __post_init__(self):
        assert type(self.value) is int and 0 <= self.value <= 255


@dataclass(frozen=True)
class Array:
    """A finite map and a single default represent a total integer-indexed array."""
    default: object
    cells: dict

    def select(self, address):
        assert type(address) is int
        return self.cells.get(address, self.default)

    def store(self, address, value):
        assert type(address) is int and type(value) is type(self.default)
        return Array(self.default, self.cells | {address: value})


def digest(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def parse(wire):
    """Read the emitted sequence forms without sharing the production parser."""
    tokens = iter(re.findall(r'\(|\)|[^\s()]+', wire))

    def group():
        result = []
        for token in tokens:
            if token == ")":
                return result
            result.append(group() if token == "(" else token)
        raise ValueError("unclosed proof term")

    groups = []
    for token in tokens:
        assert token == "("
        groups.append(group())
    return groups


def boolean(value):
    assert type(value) is bool, value
    return value


def integer(value):
    assert type(value) is int, value
    return value


def interpret(term, env):
    """Evaluate supported terms and the exact guarded prefix over a finite model."""
    if isinstance(term, str):
        if term.isdecimal():
            return int(term)
        if term in ("true", "false"):
            return term == "true"
        return env[term]
    operator, *args = term
    if operator == "forall":
        bindings, implication = args
        assert bindings == [["j", "Int"]] and implication[0] == "=>"
        _, guard, clause = implication
        assert guard[:2] == ["and", ["<=", "0", "j"]] and guard[2][:2] == ["<", "j"]
        limit = max(0, integer(interpret(guard[2][2], env)))
        assert limit <= 4, "outside bounded replay"
        return all(boolean(interpret(clause, env | {"j": index})) for index in range(limit))
    values = [interpret(arg, env) for arg in args]
    if operator == "and":
        return all(boolean(value) for value in values)
    if operator == "or":
        return any(boolean(value) for value in values)
    if operator == "not":
        value, = values
        return not boolean(value)
    if operator == "=>":
        left, right = map(boolean, values)
        return not left or right
    if operator == "=":
        left, right = values
        assert type(left) is type(right) and type(left) in {int, bool, Byte}, "equality sort mismatch"
        return left == right
    if operator == "+":
        return sum(map(integer, values))
    if operator in {"<", "<=", ">"}:
        first, second = map(integer, values)
        return {"<": first < second, "<=": first <= second, ">": first > second}[operator]
    if operator == "select":
        array, address = values
        return array.select(address)
    if operator == "store":
        array, address, value = values
        return array.store(address, value)
    raise ValueError(f"unsupported independently decoded operator: {operator}")


def decoded_assertions(wire):
    forms = parse(wire)
    definition = ["define-fun", "max_usize", [], "Int", "18446744073709551615"]
    assert forms[0] == definition
    declared = forms[1:8]
    assert declared == [
        ["declare-const", "len", "Int"],
        ["declare-const", "cursor", "Int"],
        ["declare-const", "calls", "Int"],
        ["declare-const", "bytes", ["Array", "Int", BV8_SORT]],
        ["declare-const", "needle", BV8_SORT],
        ["declare-const", "yielded", ["Array", "Int", "Bool"]],
        ["declare-const", "indices", ["Array", "Int", "Int"]],
    ]
    assert len(forms[8:]) == 2 and all(form[:1] == ["assert"] for form in forms[8:])
    return [form[1] for form in forms[8:]]


def decode_source(body):
    """Identify the three independent behavioral changes in the exact source text."""
    comparison = re.search(r"bytes\[index\]\s*(==|!=)\s*needle\s*\{", body)
    returned = re.search(r"return Some\(index(?: \+ (\d+))?\);", body)
    increment = re.search(r"index = index \+ (\d+);", body)
    assert comparison and returned and increment
    return comparison[1], int(returned[1] or 0), int(increment[1])


def source_step(tape, needle, cursor, candidate):
    comparator, returned_offset, advance = candidate
    if cursor == len(tape):
        return ["end", cursor]
    same = tape[cursor] == needle
    matched = same if comparator == "==" else not same
    if matched:
        return ["found", cursor + returned_offset]
    return ["continue", cursor + advance]


def ground(case, source):
    assertions = decoded_assertions(case["assertions"])
    candidate = decode_source(case["source"])
    result = []
    for length in range(3):
        for tape in product(ALPHABET, repeat=length):
            for needle in ALPHABET:
                for cursor in range(length + 1):
                    if needle in tape[:cursor]:
                        break
                    env = {"max_usize": 2**64 - 1, "len": length, "cursor": cursor, "calls": cursor,
                           "bytes": Array(Byte(0), {index: Byte(value) for index, value in enumerate(tape)}),
                           "needle": Byte(needle), "yielded": Array(False, {}),
                           "indices": Array(-1, {index: index for index in range(cursor)})}
                    expected = source_step(tape, needle, cursor, source)
                    actual = source_step(tape, needle, cursor, candidate)
                    domain, wire_violation = (boolean(interpret(term, env)) for term in assertions)
                    assert domain and wire_violation == (expected != actual), (tape, needle, cursor, expected, actual)
                    result.append({"bytes": tape, "needle": needle, "cursor": cursor, "prior_calls": cursor,
                                   "reference": expected, "candidate": actual, "violation": wire_violation})
    return result


def solver(z3, wire):
    return subprocess.run([z3, "-in", "-smt2"], input=wire + "\n(check-sat)\n(exit)\n",
                          capture_output=True, text=True, timeout=12)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordinary", type=Path)
    parser.add_argument("z3", type=Path)
    args = parser.parse_args()
    normal = json.loads(args.ordinary.read_bytes())
    assert digest(args.z3) == normal["z3_sha256"]
    observed = normal["ordinary"]
    reference = decode_source(observed["reference"]["source"])
    assert reference == ("==", 0, 1)
    cases = {}
    for case in CASES:
        row = observed[case]
        groundings = ground(row, reference)
        replied = solver(args.z3, row["assertions"])
        verdict = "unsat" if case == "reference" else "sat"
        assert replied.returncode == 0 and not replied.stderr and replied.stdout.strip() == verdict
        cases[case] = {"groundings": groundings, "exact_z3_replay": verdict,
                       "matches": len(groundings), "violations": sum(row["violation"] for row in groundings)}
    wire = observed["reference"]["assertions"]
    ill_sorted = wire.replace("(declare-const needle (_ BitVec 8))", "(declare-const needle Int)")
    assert ill_sorted != wire
    rejected = solver(args.z3, ill_sorted)
    assert rejected.returncode != 0 and ("incompatible" in rejected.stdout or "sort" in rejected.stdout), rejected
    try:
        decoded_assertions(ill_sorted)
    except AssertionError:
        refused = True
    else:
        refused = False
    assert refused
    print(json.dumps({"baseline": normal["baseline"], "ordinary_sha256": digest(args.ordinary),
                      "script_sha256": digest(Path(__file__)), "cases": cases,
                      "needle_sort_control": {"query": ill_sorted, "exit": rejected.returncode,
                                              "stdout": rejected.stdout, "stderr": rejected.stderr,
                                              "independent_reader_refused": refused}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

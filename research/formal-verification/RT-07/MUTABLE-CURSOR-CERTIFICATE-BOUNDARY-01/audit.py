"""Check exact Boolean next certificate and independent integer cursor interval semantics."""

import argparse
from base64 import b64decode
import hashlib
from itertools import product
import json
import operator
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
NEXT = "first_iterator_event(value)"
CURSOR = "enumerates_mut_slice(value)"
FORMAT = "llmlang-bool-enumeration/v1"
FUN = {"and": lambda *v: all(v), "or": lambda *v: any(v), "not": operator.not_,
       "<": operator.lt, "<=": operator.le, ">": operator.gt, "=": operator.eq, "+": operator.add}


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def parse(wire):
    stack = [[]]
    for token in re.findall(r"[()]|[^\s()]+", wire):
        if token == "(":
            stack.append([])
        elif token == ")":
            node = stack.pop()
            stack[-1].append(node)
        else:
            stack[-1].append(token)
    assert len(stack) == 1
    return stack[0]


def evaluate(term, env):
    if isinstance(term, str):
        return int(term) if term.isdecimal() else env[term]
    kind, *fields = term
    return FUN[kind](*(evaluate(field, env) for field in fields))


def render(term):
    return term if isinstance(term, str) else "(" + " ".join(map(render, term)) + ")"


def ask(z3, wire):
    reply = subprocess.run([z3, "-in", "-smt2"], text=True, input=wire + "\n(check-sat)\n",
                           capture_output=True, timeout=10, check=True)
    assert not reply.stderr and reply.stdout in ("sat\n", "unsat\n")
    return reply.stdout.strip()


def certificate(case, bool_wire, cold=None):
    shapes = parse(bool_wire)
    assert shapes[0] == ["declare-const", "yielded", "Bool"]
    certified, = [r for r in case["runs"] if r["certificate"]]
    assert certified["obligation"]["caller_impl_hash"] == case["ids"]["next"]
    assert certified["obligation"]["kind"] == "body_conformance"
    proof = certified["certificate"]
    assert proof["format"] == FORMAT
    payload = b64decode(proof["payload"], validate=True)
    manifest = case["manifest"]
    key = [FORMAT, manifest["language_version"], manifest["language_component_registry_digest"], bool_wire]
    expected = digest(json.dumps(key, separators=(",", ":")).encode())
    assert payload[:64] == expected.encode() and payload[64:] == b"\x00\x00"
    assert len(shapes) == 2 and shapes[1][0] == "assert"
    for i, value in enumerate((False, True)):
        assert not evaluate(shapes[1 + payload[64 + i]][1], {"yielded": value})
    if cold is not None:
        assert cold[NEXT] == {"certificate": proof, "obligation": certified["obligation"]["obligation_hash"],
                          "rechecked": True, "reuse_source": "package", "solver_check": False}
    return expected


def ground(row, wire):
    assert row in ("reference", "lost_tail", "lost_item")
    *declarations, domain, formula = parse(wire)
    assert declarations == [["declare-const", name, "Int"] for name in ("len", "cursor", "earlier")]
    assert domain[0] == formula[0] == "assert" and formula[1][0] == "or"
    _, current, tail, earlier = formula[1]
    env = {"true": True, "false": False}
    checked = 0
    errors = 0
    first = None
    for length in range(1, 7):
        for index, previous in product(range(length), range(-1, length+1)):
            state = env | {"len": length, "cursor": index, "earlier": previous}
            assert evaluate(domain[1], state)
            expected = row == "lost_item" or (row == "lost_tail" and index + 1 < length)
            results = tuple(evaluate(goal, state) for goal in (current, tail, earlier))
            assert results == (expected, False, False), (row, state, results)
            checked += 1
            errors += expected
            if expected and first is None:
                first = [length, index, previous]
    return {"checked": checked, "violations": errors, "first_witness": first}


def omitted_guards(z3, template):
    checks = {}
    for label, before, after, expected in (
        ("current_range", "(< cursor len)", "true", "sat"),
        ("nonnegative_current", "(<= 0 cursor)", "true", "unsat"),
        ("strict_old_order", "(< earlier cursor)", "true", "sat"),
        ("nonnegative_old", "(<= 0 earlier)", "true", "unsat"),
    ):
        assert template.count(before) == 1
        variant = template.replace(before, after)
        verdict = ask(z3, variant)
        assert verdict == expected
        if verdict == "sat":
            concrete = "(assert (= len 1))\n(assert (= cursor 1))" if label == "current_range" else (
                "(assert (= len 1))\n(assert (= cursor 0))\n(assert (= earlier 0))")
            assert ask(z3, variant + "\n" + concrete) == "sat"
        checks[label] = {"wire": variant, "status": verdict}
    return checks


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("raw", "z3", "lean"):
        cli.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    arg = cli.parse_args()
    raw = arg.raw.read_bytes()
    data = json.loads(raw)
    assert digest(arg.z3.read_bytes()) == data["tools"]["z3"]
    assert digest(arg.lean.read_bytes()) == "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
    cold = data["cold"]
    assert cold[CURSOR] == {"certificate": None, "obligation": None, "rechecked": False,
                            "reuse_source": None, "solver_check": True}
    results = {}
    for name, case in data["cases"].items():
        bool_wire, = [wire for wire in case["queries"] if "(declare-const yielded Bool)" in wire]
        assert ask(arg.z3, bool_wire) == "unsat"
        expected_key = certificate(case, bool_wire, cold if name == "reference" else None)
        assert all(not row.get("checked_certificate") for row in case["checks"] if row["predicate"] == CURSOR)
        assert case["gate"] == ("published" if name == "reference" else "VerificationFailed")
        int_wires = [wire for wire in case["queries"] if "(declare-const len Int)" in wire]
        if name == "grouped_tail":
            assert not int_wires and case["preview_status"] == "UNSUPPORTED"
            results[name] = {"next_query_key": expected_key, "cursor_query": None}
        else:
            int_wire, = int_wires
            counts = ground(name, int_wire)
            assert ask(arg.z3, int_wire) == ("sat" if counts["violations"] else "unsat")
            results[name] = {"next_query_key": expected_key, **counts, "cursor_query": digest(int_wire.encode())}
            if name == "reference":
                controls = omitted_guards(arg.z3, int_wire)
    lean = subprocess.check_output([arg.lean, "-DwarningAsError=true", HERE / "Intervals.lean"], text=True, timeout=35).splitlines()
    assert len(lean) == 6 and all("sorryAx" not in row and "native" not in row for row in lean)
    assert [row["result"] for row in data["native"]] == [35, 35]
    print(json.dumps({"cursor_results": results, "detached_controls": controls, "proof_axioms": lean,
                      "proof_sha256": digest((HERE / "Intervals.lean").read_bytes()), "raw_sha256": digest(raw),
                      "audit_sha256": digest(Path(__file__).read_bytes())}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

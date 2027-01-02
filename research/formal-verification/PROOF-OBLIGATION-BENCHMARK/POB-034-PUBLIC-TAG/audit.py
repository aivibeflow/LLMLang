"""Independently evaluate the selected proof programs and public-label results."""
import argparse
from collections import Counter
import gzip
import hashlib
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
VARIANTS = ("ordered_checks", "explicit_member", "refuse_all")
GLOBALS = {"__builtins__": {}}


def pinned(root, file, execute=False):
    name = f"{BENCH}/{file}"
    expected = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{name}"], cwd=root)
    assert (root / name).read_bytes() == expected
    return runpy.run_path(str(root / name)) if execute else json.loads(expected)


def public_rows(name, tags):
    result = {}
    for checked, tag, old in product(tags, tags, range(3)):
        permitted = checked == tag == 1
        actual = int(permitted and name != "refuse_all")
        admitted = checked == 1 and tag in (0, 1)
        if checked not in (0, 1) or tag not in (0, 1):
            label = "unknown_public_label"
        elif not admitted:
            label = "outside_benchmark_assumption"
        elif name == "refuse_all" and permitted:
            label = "admitted_overrefusal_control"
        else:
            label = "admitted_permitted" if permitted else "admitted_refusal"
        result[checked, tag, old] = {
            "input": [checked, tag, old], "permit": actual, "counter": old + actual,
            "benchmark_admitted": admitted, "label": label,
            "O1": not actual or permitted, "O2": old + actual == old + int(permitted),
        }
    return result


def packed_wire(subject, wire, goal, rows, negative, parse, execute, tags):
    proof = subject["proof"]
    report = proof["report"]
    assert report["status"] == ("REJECTED" if negative else "VERIFIED")
    assert subject["gate"] == ("VerificationFailed" if negative else "published")
    roles = {row["obligation"]["kind"]: row["status"] for row in proof["checks"]}
    assert roles == {"body_conformance": "REJECTED" if negative else "VERIFIED", "public_refinement": "VERIFIED"}
    text = (wire / (report["boogie_source_sha256"] + ".bpl")).read_text()
    check, = report["checks"]
    identity = report["identities"][check["function"]]
    assert identity["implementation_hash"] == subject["subject"]["implementation"]
    assert identity["provided_contract_hash"] == identity["required_or_public_contract_hash"] == subject["subject"]["contract"]
    header, body = text.split("procedure " + check["body_procedure"] + "(", 1)[1].split("\n{\n", 1)
    refinement_header, refinement = text.split("procedure " + check["refinement_procedure"] + "(", 1)[1].split("\n{\n", 1)
    requirements = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
    assert requirements == [line.strip()[9:-1] for line in refinement_header.splitlines()
                            if line.strip().startswith("requires ")]
    guarantee, = [line.strip()[8:-1] for line in header.splitlines()
                  if line.strip().startswith("ensures ") and "result_error == 0" in line]
    assert refinement.split("\n}\n", 1)[0].count(guarantee) == 2
    conditions = [parse["formula"](value) for value in requirements]
    goal_test = parse["formula"](guarantee)
    commands = parse["statements"](body.split("\n}\n", 1)[0])
    column, selected = ("permit", 0) if goal == "O1" else ("counter", 1)
    tested = rejected = 0
    for checked, tag, old, slot in product(range(-2, 4), range(-2, 4), range(-1, 4), range(-1, 3)):
        operands = {"arg_0": checked, "arg_1": tag, "arg_2": old, "arg_3": slot}
        admitted = all(eval(condition, GLOBALS, operands) for condition in conditions)
        assert admitted == ((checked, tag, old) in rows and slot == selected)
        if admitted:
            value, error = execute(commands, (checked, tag, old, slot))
            item = rows[checked, tag, old]
            assert error == 0 and value == item[column]
            assert eval(goal_test, GLOBALS, dict(operands, result_value=value, result_error=error)) == item[goal]
            tested += 1
            rejected += not item[goal]
    assert tested == 3 * len(tags) ** 2 and rejected == (3 if negative else 0)
    result = {"gate": subject["gate"], "roles": roles, "wire_rows": tested, "wire_refusals": rejected}
    if negative:
        failure, = proof["failures"]
        data = failure["evidence"]
        values = data["arguments"]
        assert values["checked"] == values["tag"] == values["slot"] == 1 and 0 <= values["old"] <= 2
        assert data["status"] == "confirmed-source" and data["observed_outcome"] == {
            "error": None, "value": values["old"]}
        result["counterexample"] = values
    return result


def compare_archive(path, wire, parse, execute, tags):
    raw = json.loads(gzip.decompress(path.read_bytes()))
    for name, count in raw["wire"].items():
        assert count > 0
        item = wire / name
        material = item.read_bytes() if item.is_file() else gzip.decompress((wire / (name + ".gz")).read_bytes())
        assert hashlib.sha256(material).hexdigest() == name.split(".")[0]
    rows = {name: public_rows(name, tags) for name in VARIANTS}
    proofs = {goal: {name: packed_wire(subject, wire, goal, rows[name], name == "refuse_all" and goal == "O2",
                                      parse, execute, tags)
                     for name, subject in subjects.items()} for goal, subjects in raw["finite_proofs"].items()}
    assert raw["plain_status"] == "NO_OBLIGATIONS"
    for level, build in raw["native"].items():
        assert level in ("O0", "O3") and build["status"] == "unchecked"
        for name, values in build["observed"].items():
            assert values == [[*row["input"], row["permit"], row["counter"]]
                              for row in rows[name].values()]
    summary = {name: Counter(row["label"] for row in cases.values()) for name, cases in rows.items()}
    return {"proofs": proofs, "row_counts": summary, "native": {name: list(values.values()) for name, values in rows.items()}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("wire", type=Path)
    parser.add_argument("raw", type=Path, nargs=2)
    parser.add_argument("--initial", action="store_true")
    args = parser.parse_args()
    parse = pinned(args.checkout, "POB015-DEFINED-DIVISION-01/check.py", execute=True)
    execute = pinned(args.checkout, "POB-037-COMMIT-MARKER/audit.py", execute=True)["execute"]
    case = pinned(args.checkout, PLAN["case"])
    assert case["oracle"] == "capability" and case["variants"][1]["expected"] == "disproven"
    tags = range(2) if args.initial else range(-1, 3)
    results = [compare_archive(path, args.wire, parse, execute, tags) for path in args.raw]
    assert results[0] == results[1]
    print(json.dumps(results[0], indent=2, sort_keys=True))

"""Check blinded rendering and bounded source agreement for CF-006."""

import argparse
from fractions import Fraction
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
SOURCE = "research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/cases/CF-006-bank-withdrawal.md"
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]

# Clause references use numbered sentences in §1. Neither this mapping nor the
# source text is included in the render request.
BASE = (("success", "iff", "strict", "inclusive"), ("post", True, "subtract"), ("post", False, "preserve"))
ITEMS = {
    "baseline": BASE,
    "NC-01": (("success", "necessary", "strict", "inclusive"), *BASE[1:]),
    "NC-02": (("success", "sufficient", "strict", "inclusive"), *BASE[1:]),
    "NC-03": (("success", "iff", "inclusive", "inclusive"), *BASE[1:]),
    "NC-04": (("success", "iff", "strict", "strict"), *BASE[1:]),
    "NC-05": (BASE[0], ("post", True, "amount"), BASE[2]),
    "NC-06": BASE[:2],
    "NC-07": (*BASE[:2], ("post", False, "subtract")),
    "NC-08": (*BASE, ("nonnegative",)),
    "renderer-only": BASE,
}
REFERENCES = {"success": 1, ("post", True): 2, ("post", False): 3}

SUCCESS = re.compile(r"The operation succeeds (if and only if|only if|if) the amount "
                     r"(is positive|is nonnegative) and (does not exceed|is less than) the old balance\.")
POST = re.compile(r"On (success|failure), the new balance equals "
                  r"(the old balance minus the amount|the amount|the old balance)\.")


def parse(line):
    if match := SUCCESS.fullmatch(line):
        relation, lower, upper = match.groups()
        return ("success", {"if and only if": "iff", "only if": "necessary", "if": "sufficient"}[relation],
                "strict" if lower == "is positive" else "inclusive",
                "inclusive" if upper == "does not exceed" else "strict")
    if match := POST.fullmatch(line):
        when, value = match.groups()
        return ("post", when == "success",
                {"the old balance minus the amount": "subtract", "the amount": "amount",
                 "the old balance": "preserve"}[value])
    if line == "The old balance is always nonnegative.":
        return ("nonnegative",)
    raise ValueError(f"unrecognized reconstruction: {line!r}")


def render(blind_dir, clauses):
    payload = json.dumps(clauses).encode()
    result = subprocess.run([sys.executable, "-I", "-B", "render.py"], cwd=blind_dir,
                            env={"LC_ALL": "C"}, input=payload, capture_output=True,
                            check=True, timeout=10)
    return json.loads(result.stdout)


def admits(clauses, old, amount, success, new):
    for clause in clauses:
        match clause:
            case ("success", relation, lower, upper):
                bound = amount >= 0 if lower == "inclusive" else amount > 0
                within = bound and (amount <= old if upper == "inclusive" else amount < old)
                test = {"iff": success == within, "necessary": not success or within,
                        "sufficient": not within or success}[relation]
            case ("post", when, balance):
                value = {"subtract": old - amount, "amount": amount, "preserve": old}[balance]
                test = success != when or value == new
            case ("nonnegative",):
                test = old >= 0
            case _:
                raise ValueError(f"unsupported clause {clause}")
        if not test:
            return False
    return True


def required_result(old, amount):
    """Reference execution from the three source sentences, without the IR."""
    if amount <= 0:
        return False, old
    if old < amount:
        return False, old
    return True, old - amount


def compare(clauses, population):
    counts = {"newly_admitted": 0, "newly_forbidden": 0}
    witnesses = {}
    for old, amount, success, new in population:
        source = required_result(old, amount) == (success, new)
        candidate = admits(clauses, old, amount, success, new)
        if source != candidate:
            direction = "newly_admitted" if candidate else "newly_forbidden"
            counts[direction] += 1
            if direction not in witnesses:
                witnesses[direction] = {"old_balance": str(old), "amount": str(amount),
                                        "success": success, "new_balance": str(new)}
    return counts | {"first_witness": witnesses}


def adjudicate(directory):
    pinned = subprocess.check_output(["git", "show", f"{BASELINE}:{SOURCE}"], cwd=ROOT)
    if (ROOT / SOURCE).read_bytes() != pinned:
        raise ValueError("CF-006 source has changed")
    fields = tuple(Fraction(value, 2) for value in range(-2, 7))
    post = tuple(Fraction(value, 2) for value in range(-10, 11))
    population = tuple(product(fields, fields, (False, True), post))
    (directory / "render.py").write_bytes((HERE / "render.py").read_bytes())
    observations = {}
    for name, model in ITEMS.items():
        rendered = render(directory, model)
        if name == "renderer-only":
            rendered[0] = rendered[0].replace("does not exceed", "is less than")
        decoded = tuple(map(parse, rendered))
        refs = [REFERENCES.get(clause[:2] if clause[0] == "post" else clause[0]) for clause in model]
        observations[name] = {"input": model, "source_sentence_by_clause": refs, "rendered": rendered,
                              "decoded_equals_input": decoded == model,
                              "input_against_source": compare(model, population),
                              "rendered_against_source": compare(decoded, population)}
    assert observations["baseline"]["decoded_equals_input"]
    assert not observations["baseline"]["input_against_source"]["first_witness"]
    for name in (f"NC-{index:02}" for index in range(1, 9)):
        assert observations[name]["decoded_equals_input"]
        assert observations[name]["rendered_against_source"]["first_witness"]
    assert not observations["renderer-only"]["decoded_equals_input"]
    assert observations["renderer-only"]["rendered_against_source"]["first_witness"]
    return {
        "baseline": BASELINE, "source": SOURCE, "source_sha256": sha256(pinned).hexdigest(),
        "renderer_sha256": sha256((HERE / "render.py").read_bytes()).hexdigest(),
        "python": platform.python_version(), "render_flags": ["-I", "-B"],
        "values": {"old_balance_and_amount": list(map(str, fields)), "new_balance": list(map(str, post)),
                   "success": [False, True], "observations_per_case": len(population)},
        "cases": observations,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    output = parser.parse_args().output.resolve()
    with tempfile.TemporaryDirectory(prefix="render-", dir=output.parent) as temporary:
        result = adjudicate(Path(temporary))
    output.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

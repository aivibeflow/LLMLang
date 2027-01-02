"""Check two finite Contract IR review presentations against three corpus slices."""

from collections import Counter
from dataclasses import asdict, dataclass, replace
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess
import sys


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
VERSION = "finite-contract-v1"
CORPUS = {
    "lookup": HERE.parent / "CONTRACT-FORMALIZATION-CORPUS/cases/CF-002-safe-array-lookup.md",
    "cleanup": HERE.parent / "PROOF-OBLIGATION-BENCHMARK/cases/POB-006.json",
    "progress": HERE.parent / "PROOF-OBLIGATION-BENCHMARK/cases/POB-009.json",
}
MODES = ("sentences", "hybrid")


@dataclass(frozen=True)
class Clause:
    id: str
    role: str
    quantifier: str
    polarity: str
    predicate: str
    argument: str = "-"


CONTRACTS = {
    "lookup": (
        Clause("L1", "ensure", "every", "affirm", "indexed-result", "pre"),
        Clause("L2", "ensure", "every", "affirm", "preserve-array"),
    ),
    "cleanup": (Clause("C1", "ensure", "every", "affirm", "release-once"),),
    "progress": (
        Clause("P1", "assume", "every", "affirm", "service-opportunity", "2"),
        Clause("P2", "ensure", "every", "affirm", "service-completion", "2"),
    ),
}
PHRASES = {
    "indexed-result": "the result equals the lookup on the {arg}-state array",
    "preserve-array": "the array remains unchanged",
    "release-once": "each acquisition has one later release and no other releases occur",
    "service-opportunity": "a continuously pending request has a service opportunity by tick {arg}",
    "service-completion": "the pending request completes by tick {arg}",
}
HEAD = re.compile(r"([A-Z][0-9]+) (assume|ensure) for (every|some) observation: (require|forbid) (.+)\.")
TAB = re.compile(r"\| ([A-Z][0-9]+) \| (assume|ensure) \| (every|some) \| (affirm|negate) \| ([a-z-]+) \| (-|[0-9]+|pre|post) \|")
PHRASE_RULES = (
    (re.compile(r"the result equals the lookup on the (pre|post)-state array"), "indexed-result"),
    (re.compile(r"the array remains unchanged"), "preserve-array"),
    (re.compile(r"each acquisition has one later release and no other releases occur"), "release-once"),
    (re.compile(r"a continuously pending request has a service opportunity by tick ([1-3])"), "service-opportunity"),
    (re.compile(r"the pending request completes by tick ([1-3])"), "service-completion"),
)
HEADER = "| Clause | Role | Quantifier | Polarity | Trace predicate | Argument |"
SEPARATOR = "| --- | --- | --- | --- | --- | --- |"


def normalize(clauses):
    """Check the finite clause grammar and produce ID-ordered exact IR."""
    if len({clause.id for clause in clauses}) != len(clauses) or not clauses:
        raise ValueError("missing or repeated clause identifier")
    for clause in clauses:
        if not re.fullmatch("[A-Z][0-9]+", clause.id):
            raise ValueError("invalid clause identifier")
        if clause.role not in ("assume", "ensure") or clause.quantifier not in ("every", "some"):
            raise ValueError("invalid role or quantifier")
        if clause.polarity not in ("affirm", "negate"):
            raise ValueError("invalid polarity")
        allowed_arguments = {
            "indexed-result": ("pre", "post"), "preserve-array": ("-",), "release-once": ("-",),
            "service-opportunity": ("1", "2", "3"), "service-completion": ("1", "2", "3"),
        }
        if clause.argument not in allowed_arguments.get(clause.predicate, ()):
            raise ValueError("unsupported predicate or argument")
        if clause.role == "assume" and clause.quantifier != "every":
            raise ValueError("unsupported existential premise")
    return tuple(sorted(clauses, key=lambda clause: clause.id))


def render(clauses, mode):
    """Render one exact IR in controlled sentences or sentences plus typed trace rows."""
    lines = [f"Profile {VERSION}"]
    table = []
    for clause in normalize(clauses):
        if mode == "hybrid" and clause.predicate not in ("indexed-result", "preserve-array"):
            table.append("| " + " | ".join(asdict(clause).values()) + " |")
        else:
            action = "require" if clause.polarity == "affirm" else "forbid"
            phrase = PHRASES[clause.predicate].format(arg=clause.argument)
            lines.append(f"{clause.id} {clause.role} for {clause.quantifier} observation: {action} {phrase}.")
    if table:
        lines += [HEADER, SEPARATOR, *table]
    return "\n".join(lines) + "\n"


def read_contract(text, mode):
    """Parse exact public forms without access to the renderer's phrase table."""
    first, *body = text.splitlines()
    if first != f"Profile {VERSION}":
        raise ValueError("unsupported presentation version")
    rows = []
    while body and body[0] != HEADER:
        match = HEAD.fullmatch(body.pop(0))
        if not match:
            raise ValueError("invalid clause sentence")
        identifier, role, quantifier, action, phrase = match.groups()
        for grammar, predicate in PHRASE_RULES:
            matched = grammar.fullmatch(phrase)
            if matched:
                argument = matched[1] if matched.groups() else "-"
                rows.append(Clause(identifier, role, quantifier, "affirm" if action == "require" else "negate",
                                   predicate, argument))
                break
        else:
            raise ValueError("unknown clause sentence")
    if body:
        if mode != "hybrid" or len(body) < 3 or body[:2] != [HEADER, SEPARATOR]:
            raise ValueError("incomplete trace table")
        for line in body[2:]:
            match = TAB.fullmatch(line)
            if not match:
                raise ValueError("invalid trace row")
            rows.append(Clause(*match.groups()))
    return normalize(rows)


def subjects(family):
    """Give identical bounded inputs to good and mutated implementations."""
    if family == "lookup":
        arrays = [values for length in range(3) for values in product((-1, 1), repeat=length)]
        for values, index, variant in product(arrays, range(-1, 4), ("good", "clamp", "write", "absent")):
            present = 0 <= index < len(values)
            post = values[::-1] if variant == "write" else values
            result = values[index] if present and variant != "absent" else None
            if not present and variant == "clamp" and values:
                result = values[0 if index < 0 else -1]
            yield {"variant": variant, "pre": values, "post": post, "index": index, "result": result}
    elif family == "cleanup":
        for count, fail, variant in product(range(4), (False, True), ("good", "skip", "double")):
            trace = [("acquire", n) for n in range(count)]
            released = list(reversed(range(count)))
            if fail and released and variant == "skip":
                released.pop()
            if released and variant == "double":
                released += released[:1]
            trace += [("release", n) for n in released]
            yield {"variant": variant, "fail": fail, "trace": trace}
    else:
        for opportunities, variant in product(product((False, True), repeat=3), ("good", "ignores-early")):
            service = next((i for i, active in enumerate(opportunities, 1)
                            if active and (variant == "good" or i == 3)), None)
            yield {"variant": variant, "opportunities": opportunities, "tick": service}


def expected(family, row):
    """Compute source expectations without interpreting the contract IR."""
    if family == "lookup":
        lookup = dict(enumerate(row["pre"]))
        return row["pre"] == row["post"] and lookup.get(row["index"]) == row["result"]
    if family == "cleanup":
        acquired = {resource: i for i, (kind, resource) in enumerate(row["trace"]) if kind == "acquire"}
        released = [(resource, i) for i, (kind, resource) in enumerate(row["trace"]) if kind == "release"]
        return Counter(resource for resource, _ in released) == Counter(acquired.keys()) and all(
            i > acquired[resource] for resource, i in released
        )
    if not any(row["opportunities"][:2]):
        return None
    return row["tick"] in (1, 2)


def evaluate(clause, row):
    """Interpret the admitted predicate and its explicit observation phase or bound."""
    match clause.predicate:
        case "indexed-result":
            source = row[clause.argument]
            index = row["index"]
            result = (source[index] if index in range(len(source)) else None) == row["result"]
        case "preserve-array":
            result = row["pre"] == row["post"]
        case "release-once":
            live = set()
            for action, resource in row["trace"]:
                if action == "acquire":
                    if resource in live:
                        return clause.polarity == "negate"
                    live.add(resource)
                elif resource not in live:
                    return clause.polarity == "negate"
                else:
                    live.remove(resource)
            result = not live
        case "service-opportunity":
            result = any(row["opportunities"][:int(clause.argument)])
        case "service-completion":
            result = row["tick"] is not None and row["tick"] <= int(clause.argument)
        case _:
            raise ValueError("unsupported predicate")
    return result == (clause.polarity == "affirm")


def assess(clauses, rows):
    """Separate unsatisfied premises, pointwise outcomes, and full-domain obligations."""
    assumptions = [clause for clause in clauses if clause.role == "assume"]
    guarantees = [clause for clause in clauses if clause.role == "ensure"]
    indexes = [i for i, row in enumerate(rows) if all(evaluate(clause, row) for clause in assumptions)]
    witnessed = {clause.id: any(evaluate(clause, rows[i]) for i in indexes)
                 for clause in guarantees if clause.quantifier == "some"}
    admitted = set(indexes)
    return [
        None if i not in admitted else all(
            witnessed[clause.id] if clause.quantifier == "some" else evaluate(clause, row)
            for clause in guarantees
        ) for i, row in enumerate(rows)
    ]


def changes(family):
    """Declare semantic mutations before evaluating variants or review packets."""
    initial = CONTRACTS[family]
    first = initial[0]
    if family == "lookup":
        return {
            "omitted-frame": initial[:1],
            "extra-inverted-frame": (*initial, replace(initial[1], id="L3", polarity="negate")),
            "wrong-state": (replace(first, argument="post"), *initial[1:]),
            "wrong-state-omitted-frame": (replace(first, argument="post"),),
            "changed-quantifier": (replace(first, quantifier="some"), *initial[1:]),
        }
    if family == "cleanup":
        return {"weakened-quantifier": (replace(first, quantifier="some"),),
                "inverted-polarity": (replace(first, polarity="negate"),)}
    return {
        "shifted-deadline": (first, replace(initial[1], argument="3")),
        "swapped-roles": (replace(first, role="ensure"), replace(initial[1], role="assume")),
        "missing-premise": initial[1:],
    }


def compare_family(family):
    """Compare the two review paths and retain independent expected outcomes."""
    rows = list(subjects(family))
    truth = [expected(family, row) for row in rows]
    original = normalize(CONTRACTS[family])
    if assess(original, rows) != truth:
        raise ValueError(f"base normalized IR disagrees with independent oracle: {family}")
    results = {}
    for mode in MODES:
        text = render(original, mode)
        if read_contract(text, mode) != original:
            raise ValueError(f"lossy review: {family}, {mode}")
        packet_controls = {}
        damaged = {
            "last-clause-missing": "\n".join(text.splitlines()[:-1]) + "\n",
            "wrong-version": text.replace(VERSION, "unknown-contract-version", 1),
        }
        for name, packet in damaged.items():
            try:
                if read_contract(packet, mode) == original:
                    raise AssertionError(f"damaged packet accepted: {family}, {mode}, {name}")
            except ValueError as exc:
                packet_controls[name] = str(exc)
            else:
                packet_controls[name] = "parsed but revision differs"
        if mode == "hybrid" and HEADER in text:
            malformed = text.replace(SEPARATOR + "\n", "", 1)
            try:
                read_contract(malformed, mode)
            except ValueError as exc:
                packet_controls["missing-table-separator"] = str(exc)
            else:
                raise AssertionError(f"damaged table accepted: {family}")
        mutations = {}
        for name, candidate in changes(family).items():
            rendered = render(candidate, mode)
            parsed = read_contract(rendered, mode)
            if parsed != normalize(candidate) or parsed == original:
                raise ValueError(f"mutation round trip inaccurate: {family}, {mode}, {name}")
            verdicts = assess(parsed, rows)
            disagreements = [
                {"index": i, "input": rows[i], "expected": reference, "actual": decision}
                for i, (reference, decision) in enumerate(zip(truth, verdicts, strict=True)) if reference != decision
            ]
            if (not disagreements) != (name == "wrong-state"):
                raise ValueError(f"unexpected visibility of mutation: {family}, {name}")
            # The unchanged-array frame makes pre and post reads equivalent
            # within this model. Preserve that negative discriminator.
            mutations[name] = {
                "false_acceptance": sum(r["actual"] is True and r["expected"] is not True for r in disagreements),
                "false_rejection": sum(r["expected"] is True and r["actual"] is False for r in disagreements),
                "changed_scope": sum((r["actual"] is None) != (r["expected"] is None) for r in disagreements),
                "differences": len(disagreements), "first_witness": disagreements[0] if disagreements else None, "rendered": rendered,
            }
        results[mode] = {"baseline": text, "packet_controls": packet_controls, "mutations": mutations}
    return {"population": len(rows), "source_counts": dict(Counter(map(str, truth))), "modes": results}


def pinned_hash(path):
    """Bind a benchmark input to its pre-existing source and exact bytes."""
    data = path.read_bytes()
    expected_source = subprocess.check_output(
        ["git", "show", f"{BASE}:{path.relative_to(ROOT)}"], cwd=ROOT, timeout=30
    )
    if data != expected_source:
        raise ValueError(f"corpus input changed: {path}")
    return sha256(data).hexdigest()


def benchmark():
    """Compare the bounded obligation inventory against the retained smoke runner."""
    pob = HERE.parent / "PROOF-OBLIGATION-BENCHMARK" / "run.py"
    pinned_hash(pob)
    result = json.loads(subprocess.check_output([sys.executable, "-B", pob, "run"], cwd=ROOT, timeout=90))
    counts = dict(Counter(row["status"] for row in result["records"]))
    if counts != {"bounded_pass": 68, "disproven": 40} or result["coverage_matrix"]["covered_cells"] != 80:
        raise ValueError(f"changed POB bounded coverage: {counts}")
    return {"runner_sha256": result["runner_sha256"], "statuses": counts, "witness_cells": 80,
            "coverage_scope": result["coverage_matrix"]["limits"]}


def run():
    """Bind sources and return the complete comparative fixture receipt."""
    return {
        "baseline": BASE, "profile": VERSION, "python": platform.python_version(),
        "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "sources_sha256": {path.relative_to(ROOT).as_posix(): pinned_hash(path) for path in CORPUS.values()},
        "families": {name: compare_family(name) for name in CONTRACTS},
        "proof_obligation_smoke": benchmark(),
    }


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, sort_keys=True))

"""Enumerate mutations over the full finite contract presentation grammar."""

from argparse import ArgumentParser
from collections import Counter
from dataclasses import asdict, replace
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import subprocess

BASELINE = "0495df9f8a7b089585c3812fde46622930645503"
CORE = "research/formal-verification/CONTRACT-CNL-01/run.py"
MATRIX = "research/formal-verification/CONTRACT-CNL-MUTATION-MATRIX-01/run.py"
MODES = ("sentences", "hybrid")
FORMS = {
    "indexed-result": ("pre", "post"),
    "preserve-array": ("-",),
    "release-once": ("-",),
    "service-opportunity": ("1", "2", "3"),
    "service-completion": ("1", "2", "3"),
}
SCOPES = (("assume", "every"), ("ensure", "every"), ("ensure", "some"))
POLARITIES = ("affirm", "negate")
ATOMS = tuple((name, arg) for name, args in FORMS.items() for arg in args)
FAMILIES = {
    "lookup": ATOMS[:3],
    "cleanup": ATOMS[3:4],
    "progress": ATOMS[4:],
}


def digest(data):
    """Identify exact rendering or pinned source bytes."""
    return sha256(data).hexdigest()


def atom(name, argument, row):
    """Independently derive one atomic observation from source values and events."""
    if name == "indexed-result":
        return dict(enumerate(row[argument])).get(row["index"]) == row["result"]
    if name == "preserve-array":
        return list(row["pre"]) == list(row["post"])
    if name == "release-once":
        acquired = [(resource, time) for time, (action, resource) in enumerate(row["trace"])
                    if action == "acquire"]
        released = [(resource, time) for time, (action, resource) in enumerate(row["trace"])
                    if action == "release"]
        return (len({resource for resource, _ in acquired}) == len(acquired)
                and Counter(resource for resource, _ in acquired) == Counter(resource for resource, _ in released)
                and all(acquire < release for item, acquire in acquired
                        for resource, release in released if resource == item))
    if name == "service-opportunity":
        return any(active and i <= int(argument) for i, active in enumerate(row["opportunities"], 1))
    return row["tick"] in range(1, int(argument) + 1)


def cohort(api):
    """Keep one earlier observation per realizable atomic truth vector."""
    representatives = []
    for family, relevant in FAMILIES.items():
        distinct = {}
        for row in api["subjects"](family):
            flags = tuple(atom(name, arg, row) for name, arg in relevant)
            distinct.setdefault(flags, {key: value for key, value in row.items() if key != "variant"})
        representatives.append(list(distinct.values()))
    return tuple(left | middle | right for left, middle, right in product(*representatives)), [
        len(rows) for rows in representatives
    ]


def oracle(clauses, rows):
    """Compute premise scope and existential witnesses using independent truth masks."""
    universe = set(range(len(rows)))
    admitted = universe.copy()
    guarantees = []
    for clause in clauses:
        mask = {index for index, row in enumerate(rows)
                if atom(clause.predicate, clause.argument, row) == (clause.polarity == "affirm")}
        if clause.role == "assume":
            admitted &= mask
        else:
            guarantees.append((mask, clause.quantifier))
    accepted = admitted.copy()
    for mask, quant in guarantees:
        if quant == "every":
            accepted &= mask
        elif not (admitted & mask):
            accepted.clear()
    return [index in accepted if index in admitted else None for index in range(len(rows))]


def mutants(original, forms, anchor):
    """Generate one-field edits, all insertions and both omission contexts."""
    singleton = (original,)
    for other in forms:
        yield "insertion", singleton, (original, replace(other, id="B1")), None
    yield "omission-empty", singleton, (), "empty"
    yield "omission-nonempty", (original, anchor), (anchor,), None
    opposite = "ensure" if original.role == "assume" else "assume"
    yield "role", singleton, (replace(original, role=opposite),), (
        "role" if original.quantifier == "some" else None)
    opposite = "some" if original.quantifier == "every" else "every"
    yield "quantifier", singleton, (replace(original, quantifier=opposite),), (
        "quantifier" if original.role == "assume" else None)
    opposite = "negate" if original.polarity == "affirm" else "affirm"
    yield "polarity", singleton, (replace(original, polarity=opposite),), None
    for value in FORMS[original.predicate]:
        if value != original.argument:
            axis = "state" if original.predicate == "indexed-result" else "time"
            yield axis, singleton, (replace(original, argument=value),), None
    for left, right in (("preserve-array", "release-once"), ("release-once", "preserve-array")):
        if original.predicate == left:
            yield "effect", singleton, (replace(original, predicate=right),), None


def invalid_text(api, original, mode, invalid):
    """Express one refused public shape directly for the reader test."""
    if invalid == "empty":
        return f"Profile {api['VERSION']}\n"
    text = api["render"](original, mode)
    if invalid == "role":
        changed = text.replace("A1 ensure for", "A1 assume for").replace("| A1 | ensure |", "| A1 | assume |")
    else:
        changed = text.replace("A1 assume for every", "A1 assume for some").replace(
            "| A1 | assume | every |", "| A1 | assume | some |")
    assert changed != text
    return changed


def refusal(action):
    """Require the exact shape gate to give an inspectable diagnostic."""
    try:
        action()
    except ValueError as error:
        return str(error)
    raise AssertionError("a malformed or ill-typed packet was accepted")


def compare(api, forms, rows):
    """Adjudicate every generated mutation separately at each review gate."""
    Clause = api["Clause"]
    anchor = Clause("B1", "ensure", "every", "affirm", "preserve-array", "-")
    totals = Counter()
    records = []
    for original in forms:
        actual_axes = set()
        for axis, baseline, candidate, invalid in mutants(original, forms, anchor):
            actual_axes.add(axis)
            source = oracle(baseline, rows)
            assert api["assess"](baseline, rows) == source
            for mode in MODES:
                approved = api["render"](baseline, mode)
                assert api["read_contract"](approved, mode) == baseline
                totals[f"{axis}/trials"] += 1
                result = {"original": asdict(original), "axis": axis, "mode": mode,
                          "candidate": [asdict(clause) for clause in candidate],
                          "approved_sha256": digest(approved.encode())}
                if invalid is not None:
                    rejected = invalid_text(api, baseline, mode, invalid)
                    result["render_refusal"] = refusal(lambda: api["render"](candidate, mode))
                    result["parse_refusal"] = refusal(lambda: api["read_contract"](rejected, mode))
                    totals[f"{axis}/parse_refused"] += 1
                    records.append(result)
                    continue
                rendered = api["render"](candidate, mode)
                parsed = api["read_contract"](rendered, mode)
                assert parsed == tuple(sorted(candidate, key=lambda clause: clause.id))
                assert parsed != baseline and digest(rendered.encode()) != result["approved_sha256"]
                expected = oracle(candidate, rows)
                observed = api["assess"](parsed, rows)
                assert observed == expected, (axis, mode, original, candidate)
                changed = [i for i, pair in enumerate(zip(source, observed, strict=True)) if pair[0] != pair[1]]
                admitted_refuted = sum(old is False and new is True for old, new in zip(source, observed, strict=True))
                result.update(round_trip=True, exact_roster_refused=True, packet_sha256=digest(rendered.encode()),
                              changed_observations=len(changed), refuted_observations_admitted=admitted_refuted,
                              first_observation=changed[0] if changed else None)
                totals[f"{axis}/exact_refused"] += 1
                totals[f"{axis}/semantic_disagreements"] += bool(changed)
                totals[f"{axis}/admitted_refuted"] += bool(admitted_refuted)
                records.append(result)
        for axis in ("state", "time", "effect"):
            totals[f"{axis}/forms_inapplicable"] += axis not in actual_axes
    assert len(records) == len({json.dumps(row, sort_keys=True) for row in records})
    return totals, records


def original_requirements(api, matrix):
    """Replay the earlier actual source verdicts and record malformed presentation checks."""
    results = {}
    for family, exact in api["CONTRACTS"].items():
        rows = tuple(api["subjects"](family))
        expected = [api["expected"](family, row) for row in rows]
        assert api["assess"](exact, rows) == oracle(exact, rows) == expected
        outcomes, _ = matrix["compare"](family, False, 0)
        for mode in MODES:
            packet = api["render"](exact, mode)
            changes = {
                "changed-version": packet.replace(api["VERSION"], "unknown-version", 1),
                "omitted-physical-detail": "\n".join(packet.splitlines()[:-1]) + "\n",
            }
            gate = {}
            for name, changed in changes.items():
                try:
                    actual = api["read_contract"](changed, mode)
                except ValueError as error:
                    gate[name] = {"parse_refused": str(error)}
                else:
                    assert actual != exact
                    gate[name] = {"exact_roster_refused": True,
                                  "scenario_disagreements": sum(a != b for a, b in
                                      zip(api["assess"](actual, rows), expected, strict=True))}
            outcomes[f"damaged_{mode}"] = gate
        results[family] = outcomes
    return results


def main():
    """Load only the anchored fixtures and record exact three-gate dispositions."""
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    source_ids = {}
    for name in (CORE, MATRIX):
        material = subprocess.check_output(["git", "-C", args.checkout, "show", f"{BASELINE}:{name}"])
        assert material == (args.checkout / name).read_bytes()
        source_ids[name] = digest(material)
    api = runpy.run_path(args.checkout / CORE)
    matrix = runpy.run_path(args.checkout / MATRIX)
    forms = [api["Clause"]("A1", role, quant, polarity, name, arg)
             for (name, arg), (role, quant), polarity in product(ATOMS, SCOPES, POLARITIES)]
    assert len(set(forms)) == 60
    rows, its = cohort(api)
    counts, records = compare(api, forms, rows)
    print(json.dumps({"baseline": BASELINE, "python": platform.python_version(), "source_sha256": source_ids,
                      "domain_counts": its, "domain": rows, "totals": counts, "records": records,
                      "original_requirements": original_requirements(api, matrix)},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

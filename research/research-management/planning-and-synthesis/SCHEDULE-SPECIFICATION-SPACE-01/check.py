"""Enumerate declared schedule scopes independently of language-wide composition."""

from collections import Counter
from dataclasses import asdict
from hashlib import sha256
from math import comb
import json
from pathlib import Path
import platform
import runpy
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PARSED = "research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01"
FIXED_PROFILES = ("pure", "linear_owner", "handler")


def checked(path, pins):
    """Verify that a current input has exact bytes from the named revision."""
    raw = subprocess.check_output(["git", "-C", ROOT, "show", f"{PROTOCOL['baseline']}:{path}"])
    assert raw == (ROOT / path).read_bytes()
    pins[path] = sha256(raw).hexdigest()
    return raw


def packet_order(declared, supplied):
    """Compare two nonempty labelled scopes, preserving empty evidence separately."""
    if not supplied:
        return "empty"
    if supplied == declared:
        return "exact"
    if supplied < declared:
        return "proper_subset"
    if supplied > declared:
        return "proper_superset"
    return "incomparable"


def coverage(scopes, all_packets):
    """Check exact exhaustive scope counts against an independent size formula."""
    result = Counter(packet_order(scope, packet) for scope in scopes for packet in all_packets)
    width = len(all_packets).bit_length() - 1
    formula = Counter()
    for scope in scopes:
        size = len(scope)
        formula["empty"] += 1
        formula["exact"] += 1
        below = 2 ** size - 2
        above = 2 ** (width - size) - 1
        formula["proper_subset"] += below
        formula["proper_superset"] += above
        formula["incomparable"] += len(all_packets) - 2 - below - above
    assert result == formula
    return result


def demands(observations, scopes):
    """Derive each outcome demand from exact full and scalar equivalence classes."""
    full_groups = Counter(outcome[0] for outcome in observations)
    scalar_groups = Counter(outcome[1] for outcome in observations)
    rows = Counter()
    witnesses = {}
    for scope in scopes:
        full = {observations[i][0] for i in scope}
        scalar = {observations[i][1] for i in scope}
        key = len(scope), len(full), len(scalar)
        rows[key] += 1
        if len(full) > len(scalar) == 1 and len(scope) not in witnesses:
            witnesses[len(scope)] = {"orders": sorted(scope), "balance": next(iter(scalar))}
    width = len(observations)
    for k in range(1, width + 1):
        subsets = sum(v for (n, _, _), v in rows.items() if n == k)
        full_uniform = sum(v for (n, f, _), v in rows.items() if n == k and f == 1)
        scalar_uniform = sum(v for (n, _, s), v in rows.items() if n == k and s == 1)
        hidden_distinction = sum(v for (n, f, s), v in rows.items() if n == k and s == 1 < f)
        assert subsets == comb(width, k)
        assert full_uniform == sum(comb(n, k) for n in full_groups.values())
        assert scalar_uniform == sum(comb(n, k) for n in scalar_groups.values())
        assert hidden_distinction == scalar_uniform - full_uniform
    return rows, witnesses


def main():
    """Check the original observations, then enumerate every narrower scope."""
    pins = {}
    previous = f"{PARSED}/evidence.json"
    corpus = json.loads(checked(previous, pins))
    for path, expected in corpus["source_sha256"].items():
        checked(path, pins)
        assert pins[path] == expected
    publication = json.loads(checked(
        "research/research-management/planning-and-synthesis/PARSED-PUBLICATION-01/evidence.json", pins))
    sys.path.insert(0, str(ROOT / PARSED))
    resource = runpy.run_path(str(ROOT / PARSED / "run.py"))
    ref = resource["REF"]
    program, static = resource["read"](checked(f"{PARSED}/workload.py", pins).decode())
    assert resource["digest"](static) == resource["digest"](corpus["static"])
    orders = corpus["orders"]
    fixed = orders.index(list(ref["ORDERED"]))
    packets = [frozenset(i for i in range(len(orders)) if mask & (1 << i))
               for mask in range(1 << len(orders))]
    actor_scopes = packets[1:]
    fixed_scopes = [frozenset({fixed})]
    profiles = {"actor": coverage(actor_scopes, packets),
                **{name: coverage(fixed_scopes, packets) for name in FIXED_PROFILES}}
    outcomes = Counter()
    witnesses = {}
    actor_shape = Counter()
    observations_checked = 0
    for index, row in enumerate(corpus["records"]):
        case = ref["Input"](row["balance"], tuple(ref["Job"](*job) for job in row["jobs"]),
                            row["target"], frozenset(row["grants"]))
        observations = []
        for ordinal, (raw_order, expected) in enumerate(zip(orders, row["ordered_trace_digests"], strict=True)):
            order = tuple(raw_order)
            modes = ("actor", *FIXED_PROFILES) if ordinal == fixed else ("actor",)
            full = set()
            for mode in modes:
                result, journal, pending, settlements = resource["enact"](
                    program, case, order, row["depths"], mode)
                assert pending == ([3, 2, 1, 0] if mode == "actor" else [])
                resource["reference_control"](case, order, result, journal, static["branches"],
                                              row["depths"], settlements)
                view = ref["encode_result"](result)
                assert resource["digest"]([view, journal]) == expected
                full.add((resource["digest"]([view, journal, [asdict(item) for item in settlements]]), view[0]))
                observations_checked += 1
            single, = full
            observations.append(single)
        actor_shape[(len({f for f, _ in observations}), len({s for _, s in observations}))] += 1
        counts, local_witnesses = demands(observations, actor_scopes)
        outcomes.update(counts)
        for size, witness in local_witnesses.items():
            if size not in witnesses:
                witnesses[size] = {"case": index, **witness}
    assert {f"{f}/{s}": n for (f, s), n in actor_shape.items()} == publication["actor_full_and_scalar_distinctness"]
    print(json.dumps({"baseline": PROTOCOL["baseline"], "input_sha256": pins,
                      "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
                      "python": platform.python_version(), "orders": orders, "fixed_index": fixed,
                      "coverage": profiles, "observations_checked": observations_checked,
                      "actor_shape": {f"{f}/{s}": n for (f, s), n in sorted(actor_shape.items())},
                      "demands": [{"scope_size": n, "full_outcomes": f, "scalar_outcomes": s, "cases": count}
                                  for (n, f, s), count in sorted(outcomes.items())],
                      "witnesses": witnesses, "case_count": len(corpus["records"])}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

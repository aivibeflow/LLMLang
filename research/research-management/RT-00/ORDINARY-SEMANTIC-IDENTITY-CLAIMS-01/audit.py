"""Independently audit four preregistered semantic projections and scoped attribution."""

import argparse
from collections import Counter
from itertools import combinations, permutations, product
import json
from pathlib import Path
import subprocess


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "preregister.json").read_text())
ROOT = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def pinned(entry):
    path = entry["path"]
    address = f"{PROTOCOL['baseline']}:{path}"
    blob = subprocess.check_output(["git", "rev-parse", address], cwd=ROOT, text=True).strip()
    require(blob == entry["blob"], f"wrong source object: {path}")
    data = subprocess.check_output(["git", "show", address], cwd=ROOT)
    require((ROOT / path).read_bytes() == data, f"changed checkout input: {path}")
    return data


def record_trace(order, operands, mask, fields):
    events = []
    for name in order:
        slot = fields.index(name)
        if operands[name] == "trace":
            events.append(slot + 1)
        if operands[name] == "maybe":
            events.append(slot + 4)
            if mask >> slot & 1:
                return [None, slot + 1, events]
    return [[11, 22, 33], None, events]


def partition_relation(rows, signature, label):
    forward, reverse = {}, {}
    for row in rows:
        value, token = signature(row), label(row)
        require(forward.setdefault(value, token) == token, "equivalent projection split")
        require(reverse.setdefault(token, value) == value, "different projections share a class")
    return len(forward)


def named_records(d):
    fields = ("alpha", "beta", "gamma")
    expected = list(product(permutations(fields), product(("literal", "trace", "maybe"), repeat=3)))
    rows = d["observations"]
    require(len(rows) == len(expected), "record count")
    for index, (row, (order, choices)) in enumerate(zip(rows, expected, strict=True)):
        operands = dict(zip(fields, choices, strict=True))
        require((row["case"], tuple(row["order"]), row["operands"]) == (index, order, operands),
                "record coordinate")
        predicted = [record_trace(order, operands, mask, fields) for mask in range(8)]
        require(predicted == row["native_and_oracle"], "record result or ordered prefix")
    result = {}
    for mode in ("surface_order", "ordered_effects", "field_map"):
        def order_for(row):
            if mode == "surface_order":
                return row["order"]
            if mode == "ordered_effects":
                return [f for f in row["order"] if row["operands"][f] != "literal"]
            return fields

        def shape(row):
            return tuple(row["operands"][f] for f in fields), tuple(order_for(row)) if mode != "field_map" else ()

        classes = partition_relation(rows, shape, lambda row: row["spg"][mode])
        pairs = Counter(left["native_and_oracle"] == right["native_and_oracle"]
                        for left, right in combinations(rows, 2) if shape(left) == shape(right))
        mismatches = sum(record_trace(order_for(row), row["operands"], mask, fields) != trace
                         for row in rows for mask, trace in enumerate(row["native_and_oracle"]))
        result[mode] = dict(classes=classes, same_behavior_pairs=pairs[True],
                            distinct_behavior_pairs=pairs[False], observation_mismatches=mismatches)
    require(result == d["policies"], "record projection summary")
    require(sum(a["native_and_oracle"] == b["native_and_oracle"] for a, b in combinations(rows, 2))
            == d["observationally_equivalent_case_pairs"], "record equivalence count")
    require(d["input_masks"] == list(range(8)) and set(d["native_observations"].values()) == {1296},
            "record native denominator")
    require(rows[4]["spg"]["ordered_effects"] == rows[58]["spg"]["ordered_effects"], "literal order witness")
    require([rows[i]["native_and_oracle"][7] for i in (8, 35)] == [[None, 2, [5]], [None, 3, [6]]],
            "first-failure witness")
    return {"cases": len(rows), "semantic_vectors": 8 * len(rows), "policies": result}


def instruction_outcome(profile, policy, number, guards):
    reached = [i for i, enabled in enumerate(guards) if enabled]
    requested = [0] if policy == "eager" else reached[:1] if policy == "lazy" else reached
    slots = [None, None]
    if profile == "pure_partial" and number < 0 and requested:
        return {"status": "error", "slots": slots, "trace": []}
    for index in reached:
        if profile == "read_across_write":
            slots[index] = number + (index if policy == "none" else requested[0])
        else:
            slots[index] = 2 * number
    events = [number] * len(requested) if profile == "observable_emit" else []
    return {"status": "return", "slots": slots, "trace": events}


def instruction_sharing(d):
    summary = {}
    require(set(d["execution"]) == {"pure_total", "pure_partial", "observable_emit", "read_across_write"},
            "instruction profile roster")
    for profile, outcomes in d["execution"].items():
        summary[profile] = {}
        for policy in ("lazy", "eager"):
            mismatches = []
            for number, *guards in product(range(-2, 3), (False, True), (False, True)):
                source = instruction_outcome(profile, "none", number, guards)
                target = instruction_outcome(profile, policy, number, guards)
                if source != target:
                    mismatches.append({"input": [number, *guards], "source": source, "lowered": target})
            require(outcomes[policy] == {"inputs": 20, "mismatches": len(mismatches),
                                         "first_mismatch": next(iter(mismatches), None)}, "instruction trace")
            summary[profile][policy] = len(mismatches)
    mapping = d["mapping"]
    versions = mapping["version_maps"]
    require(len(versions) == 3 and len(set(mapping["source_texts"])) == 3, "source revision roster")
    for source, version in zip(mapping["source_texts"], versions, strict=True):
        expected = []
        offset = 0
        for line in source.splitlines(keepends=True):
            if line.strip():
                slot, tail = line.split("=")
                start = offset + line.index("twice(")
                end = offset + line.index(")") + 1
                require(source[start:end].replace(" ", "") == "twice(x)", "source expression")
                expected.append({"slot": slot.strip(), "guard": tail.rsplit(maxsplit=1)[-1],
                                 "span": [start, end], "target_instruction": 0})
            offset += len(line)
        require(expected == version["links"], "source occurrence label or span")
    require(len({v["source"] for v in versions}) == 3 and
            len({(v["graph"], v["target"]) for v in versions}) == 1, "opaque source/version relation")
    return {"comparisons": 160, "mismatches": summary, "source_occurrence_links": 6}


def observe_graph(graph, recipe, separate_roots=False):
    # Cell locations are table coordinates. Root-local restoration adds a root namespace.
    values = {node: value for node, value, _ in graph["cells"]}
    edges = {node: target for node, _, target in graph["cells"]}
    namespaces = range(3) if separate_roots else (0,)
    live = {(ns, node): value for ns in namespaces for node, value in values.items()}
    next_at = {(ns, node): None if target is None else (ns, target)
               for ns in namespaces for node, target in edges.items()}

    def locate(path):
        root, steps = path
        coordinate = (root if separate_roots else 0, graph["roots"][root])
        for _ in range(steps):
            coordinate = next_at.get(coordinate)
        return coordinate

    out = []
    for opcode, path, *arguments in recipe:
        place = locate(path)
        if opcode == "same":
            out.append(place is not None and place == locate(arguments[0]))
        elif place is None:
            out.append(None)
        elif opcode == "link":
            reference = locate(arguments[0])
            next_at[place] = reference
            out.append(reference is not None)
        else:
            if opcode == "add":
                live[place] += arguments[0]
            out.append(live[place])
    return out


def graph_relation(graph, root_local=False):
    # At most three cells. A path of length three exposes the stop or cycle.
    edges = {node: next_node for node, _, next_node in graph["cells"]}
    paths = []
    for root in graph["roots"]:
        path = [root]
        for _ in range(3):
            path.append(edges.get(path[-1]))
        paths.append(path)
    if root_local:
        return tuple(tuple(None if node is None else path.index(node) for node in path)
                     for path in paths)
    flattened = sum(paths, [])
    return tuple(None if node is None else flattened.index(node) for node in flattened)


def mutable_references(d):
    rows = d["observations"]
    require(len(rows) == len({graph_relation(row["graph"]) for row in rows}) == 184, "graph class roster")
    # Admission of the finite input roster uses explicit reachability only.
    admitted = []
    for size in range(1, 4):
        nodes = range(size)
        for tail in product(nodes, repeat=2):
            roots = (0, *tail)
            for successors in product((None, *nodes), repeat=size):
                graph = {"roots": roots, "cells": [[node, 10, successors[node]] for node in nodes]}
                relation = graph_relation(graph)
                if len(set(relation) - {None}) == size:
                    admitted.append(relation)
    require(len(admitted) == d["generated_graphs"] and set(admitted) == {
        graph_relation(row["graph"]) for row in rows}, "finite graph membership")
    policies = ("physical_ids", "root_local", "shared_graph")
    metrics = {mode: Counter(dict(trace_drift=0, changed_key=0, false_identity_pairs=0,
                                  false_identity_observation_pairs=0)) for mode in policies}
    variants = 0
    physical_rows = []
    for row in rows:
        original = row["graph"]
        baseline = [observe_graph(original, recipe) for recipe in d["recipes"]]
        require(baseline == row["trace"], "raw graph trace")
        size = len(original["cells"])
        expected = []
        for labels, reverse in product(permutations((17, 31, 43)[:size]), (False, True)):
            renamed = dict(zip(sorted(cell[0] for cell in original["cells"]), labels, strict=True))
            ordered = [[renamed[node], value, renamed.get(target)] for node, value, target in original["cells"]]
            ordered.sort(reverse=reverse)
            expected.append({"roots": [renamed[node] for node in original["roots"]], "cells": ordered})
        for variant, wire in zip(row["variants"], expected, strict=True):
            require(variant["wire"] == wire, "graph variant roster")
            require([observe_graph(wire, recipe) for recipe in d["recipes"]] == baseline, "alias after transport")
            variants += 1
            for mode in policies:
                projection = variant["projections"][mode]
                traces = [observe_graph(wire, recipe, mode == "root_local") for recipe in d["recipes"]]
                differences = [[i, trace] for i, trace in enumerate(traces) if trace != baseline[i]]
                require(differences == projection["trace_differences"], "projected graph trace")
                metrics[mode]["trace_drift"] += len(differences)
                if mode == "physical_ids":
                    physical_rows.append((wire, projection["key"]))
                    original_labels = {cell[0] for cell in original["cells"]}
                    transport_labels = {cell[0] for cell in wire["cells"]}
                    metrics[mode]["changed_key"] += original_labels != transport_labels
                else:
                    require(projection["key"] == row["keys"][mode], "portable projection split")
    for mode in policies:
        if mode == "root_local":
            partition_relation(rows, lambda r: graph_relation(r["graph"], True), lambda r: r["keys"][mode])
        else:
            require(len({r["keys"][mode] for r in rows}) == 184, "distinct graph classes collapsed")
        for a, b in combinations(rows, 2):
            if a["keys"][mode] == b["keys"][mode]:
                metrics[mode]["false_identity_pairs"] += 1
                metrics[mode]["false_identity_observation_pairs"] += a["trace"] != b["trace"]
    partition_relation(physical_rows,
                       lambda row: (tuple(row[0]["roots"]), tuple(sorted(map(tuple, row[0]["cells"])))),
                       lambda row: row[1])
    require(metrics == d["metrics"] and variants * 4 * len(d["recipes"]) == d["native_recipe_vectors_per_runtime"],
            "graph aggregate or denominator")
    require(rows[0]["trace"][0] == [10, 11, 11, 11, True], "shared-cell witness")
    return {"admitted_inputs": len(admitted), "classes": len(rows), "variants": variants, "metrics": metrics}


def observe_method(context, recipe):
    shared, first, second, left, right = context
    location = (0, 0 if shared else 1)
    values = {0: first, 1: second}
    trace = []
    for opcode, receiver, argument in recipe:
        cell = location[receiver]
        before = values[cell]
        if opcode == 1:
            values[cell] += (left, right)[receiver] + argument
        if opcode == 2:
            values[cell] = argument
        trace.extend([before, values[cell]])
    return trace


def bound_methods(d):
    values, biases = (-3, 0, 4), (-2, 0, 3)
    expected = [(False, *c) for c in product(values, values, biases, biases)]
    expected += [(True, n, n, a, b) for n, a, b in product(values, biases, biases)]
    rows = d["observations"]
    require([tuple(row["context"]) for row in rows] == expected, "binding roster")
    recipes = d["recipes"]
    policies = {
        "code_only": lambda _: (False, 0, 0, 0, 0),
        "values_only": lambda c: (False, *c[1:]),
        "exact": tuple,
    }
    metrics = {}
    for mode, restore in policies.items():
        partition_relation(rows, lambda row: restore(row["context"]), lambda row: row["choices"][mode]["key"])
        changed = 0
        for row in rows:
            actual = [observe_method(row["context"], recipe) for recipe in recipes]
            require(actual == row["reference"], "method reference trace")
            expected_trace = [observe_method(restore(row["context"]), recipe) for recipe in recipes]
            differences = [[i, trace] for i, trace in enumerate(expected_trace) if trace != actual[i]]
            require(differences == row["choices"][mode]["differences"], "method projection trace")
            changed += len(differences)
        pairs = Counter(a["reference"] == b["reference"] for a, b in combinations(rows, 2)
                        if restore(a["context"]) == restore(b["context"]))
        metrics[mode] = dict(changed_recipe_vectors=changed, colliding_context_pairs=sum(pairs.values()),
                             colliding_pairs_with_different_traces=pairs[False])
    require(metrics == d["metrics"] and len(rows) * len(recipes) * 4 * len(d["profiles"]) ==
            d["total_native_recipe_vectors"] == d["equal_code_or_type_witnesses"], "method aggregate")
    return {"contexts": len(rows), "profiles": d["profiles"], "metrics": metrics}


CHECKS = {
    "named-record": named_records,
    "shared-instruction": instruction_sharing,
    "mutable-reference": mutable_references,
    "bound-method": bound_methods,
}


def check_predecessors(reports):
    existing = {}
    matches = {}
    for entry in PROTOCOL["deduplication_inputs"]:
        data = pinned(entry)
        path = entry["path"]
        if "/partition-" in path:
            book = json.loads(data)
            for row in (book["rows"] if isinstance(book, dict) else book):
                if row[0] not in reports:
                    continue
                require(row[0] not in existing, "duplicate coordinated source path")
                require(row[1] == reports[row[0]] and not row[4], "existing exact claim span or changed blob")
                existing[row[0]] = row[2]
        else:
            targets = [name for name in reports if Path(name).name.encode() in data]
            if targets:
                matches[path] = targets
    require(set(existing) == set(reports), "coordinated Markdown path missing")
    require(not matches, f"inspect potential predecessor overlap: {matches}")
    return {"exact_path_and_blob": existing, "sources_checked": len(PROTOCOL["deduplication_inputs"]),
            "overlapping_claim_spans": 0}


def ledger(reports, claims, reproduction):
    seen = set()
    covered = set()
    results = []
    for claim, subject, first, last, evidence_class, statement, limits, falsifier, decisions in claims:
        entry = PROTOCOL["reports"][subject]
        path = entry["report"]["path"]
        lines = reports[path].decode().splitlines()
        require(claim not in seen and 1 <= first <= last <= len(lines), "bad claim locator")
        require(all((evidence_class, statement, limits, falsifier, decisions)), "unfilled claim row")
        seen.add(claim)
        covered.add(subject)
        results.append({
            "id": claim, "report": entry["report"], "lines": [first, last],
            "anchor": lines[first - 1][:140],
            "evidence": entry["fixture"], "class": evidence_class, "claim": statement,
            "reproduction": reproduction[subject], "limits": limits,
            "falsifier": falsifier, "affected_decisions": decisions.split(", "),
        })
    require(covered == set(CHECKS), "omitted report from claim register")
    return results


def controls(named, shared):
    outcomes = {}
    for label, case, check in (
        ("omitted-record", {**named, "observations": named["observations"][:-1]}, named_records),
        ("duplicate-record", {**named, "observations": [named["observations"][1], *named["observations"][1:]]}, named_records),
    ):
        try:
            check(case)
        except ValueError as error:
            outcomes[label] = str(error)
        else:
            raise ValueError(f"missed {label}")

    modified = json.loads(json.dumps(named))
    trace = modified["observations"][8]["native_and_oracle"][0][-1]
    require(trace != trace[::-1], "ineffective order control")
    trace.reverse()
    mutated = json.loads(json.dumps(shared))
    mutated["mapping"]["version_maps"][0]["links"].pop()
    for label, case, check in (
        ("wrong-order-same-terminal", modified, named_records),
        ("missing-shared-occurrence", mutated, instruction_sharing),
        ("wrong-source-object", {**PROTOCOL["registry"], "blob": "0" * 40}, pinned),
    ):
        try:
            check(case)
        except ValueError as error:
            outcomes[label] = str(error)
        else:
            raise ValueError(f"missed {label}")
    return outcomes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replays", type=Path, help="directory containing the eight fresh native/model receipts")
    args = parser.parse_args()
    registry = json.loads(pinned(PROTOCOL["registry"]))
    study = next(s for s in registry["studies"] if s["id"] == "corpus-claim-evidence")
    for c in study["criteria"]:
        if c["id"] in PROTOCOL["criteria"]:
            require(c["test"] == PROTOCOL["criteria"][c["id"]] and c["status"] == "open", "registry drift")
    for entry in PROTOCOL["accepted_sources"]:
        require("**Status** — Accepted" in pinned(entry).decode(), f"ADR status: {entry['path']}")
    reports, computed, reproduction, archived = {}, {}, {}, {}
    for subject, entry in PROTOCOL["reports"].items():
        reports[entry["report"]["path"]] = pinned(entry["report"])
        for f in entry["fixture"]:
            data = pinned(f)
            if not f["path"].endswith("/evidence.json"):
                continue
            name = Path(f["path"]).parent.name
            for seed in (37, 91):
                require((args.replays / f"{name}-{seed}.json").read_bytes() == data,
                        f"fresh receipt mismatch: {name} seed {seed}")
            archived[subject] = json.loads(data)
            computed[subject] = CHECKS[subject](archived[subject])
            reproduction[subject] = {
                "seed_replays": [37, 91], "matches": "byte-identical to pinned fixture evidence",
                "independent_check": f"audit.py:{CHECKS[subject].__name__}", "result": "passed",
            }
    prior = check_predecessors({value["report"]["path"]: value["report"]["blob"]
                                for value in PROTOCOL["reports"].values()})
    claims = ledger(reports, json.loads((HERE / "claims.json").read_text()), reproduction)
    print(json.dumps({"baseline": PROTOCOL["baseline"], "coordinated_comparison": prior,
                      "claims": claims, "independent_recomputation": computed,
                      "controls": controls(archived["named-record"], archived["shared-instruction"])},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

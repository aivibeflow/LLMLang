"""Finite set, graph and handoff calculations independent of archived study code."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from operator import and_, or_
from functools import reduce


def choose(values, mask):
    return [value for i, value in enumerate(values) if mask >> i & 1]


def freeze(item):
    return tuple(map(freeze, item)) if isinstance(item, list) else item


def graph_outcomes(edges, start):
    """Enumerate simple prefixes. Their first repetition witnesses a possible infinite path."""
    reached = set()
    pending = [(start, ())]
    while pending:
        node, prefix = pending.pop()
        if node in {"return", "error"}:
            reached.add(node)
        elif node in prefix:
            reached.add("diverge")
        elif not edges[node]:
            reached.add("deadlock")
        else:
            pending.extend((child, (*prefix, node)) for child in edges[node])
    return frozenset(reached)


def nondeterminism(data):
    atoms = ("entry", "step", "return", "error")
    edge_order = tuple(product(atoms[:2], atoms))
    assert freeze(data["edge_order"]) == edge_order
    actual = []
    for mask in range(256):
        successors = {node: tuple(end for start, end in choose(edge_order, mask) if start == node)
                      for node in atoms[:2]}
        for start in atoms[:2]:
            actual.append((mask, start, graph_outcomes(successors, start)))
    assert [(mask, node, sorted(tags)) for mask, node, tags in actual] == [
        tuple(row) for row in data["finite_outcomes"]]
    counts = Counter()
    terminal = frozenset(atoms[2:])
    for (_, _, old), (_, _, new) in product(actual, repeat=2):
        full = new <= old
        projected = new & terminal <= old & terminal
        counts["explicit_refinement"] += full
        counts["terminal_refinement"] += projected
        counts["unsound_projected_admission"] += projected and not full
        counts["of_which_no_terminal_replacement"] += projected and not full and not (new & terminal)
    lookup = {(mask, node): tags for mask, node, tags in actual}
    for tag, witness in data["witnesses"].items():
        old, new = (witness[key] for key in ("original", "replacement"))
        assert lookup[old[0], old[1]] == frozenset(old[2]) == {"return"}
        assert lookup[new[0], new[1]] == frozenset(new[2]) == {tag}
    assert counts == data["counts"]
    assert len(actual) == data["initial_states"] and len(actual) ** 2 == data["ordered_comparisons"]
    return {"initial_cases": len(actual), "ordered_pairs": len(actual) ** 2,
            "counts": counts, "terminal_projection_witnesses": data["witnesses"]}


def observations(data):
    atoms = tuple(product(("return", "error"), ((), ("read",), ("read", "write"), ("write", "read"))))
    assert freeze(data["outcome_order"]) == atoms
    population = range(2 ** len(atoms))
    observations = [frozenset(choose(atoms, mask)) for mask in population]
    component = [(frozenset(a for a, _ in group), frozenset(b for _, b in group)) for group in observations]
    universe = (1 << len(population)) - 1
    truth_by_atom = {item: sum(1 << context for context in population if context >> i & 1)
                     for i, item in enumerate(atoms)}
    may_pos = [reduce(or_, map(truth_by_atom.__getitem__, values), 0) for values in observations]
    all_pos = [reduce(and_, map(truth_by_atom.__getitem__, values), universe) for values in observations]
    available = {"tag": 0, "trace": 0, "marginals": 0}
    counts = Counter()
    transcript = sha256()
    for candidate, reference in product(population, repeat=2):
        a, b = observations[candidate], observations[reference]
        x, y = component[candidate]
        u, v = component[reference]
        joint, tags, trace = a <= b, x <= u, y <= v
        differs = ((may_pos[candidate] & ~may_pos[reference]) | (~all_pos[candidate] & all_pos[reference]))
        assert (not differs) == joint
        counts["ordered_set_pairs"] += 1
        counts["joint_refinements"] += joint
        counts["joint_equalities"] += a == b
        counts["marginal_equalities"] += (x, y) == (u, v)
        counts["false_marginal_refinements"] += tags and trace and not joint
        for profile, accepted in zip(available, (tags, trace, tags and trace), strict=True):
            if accepted:
                available[profile] |= differs
        transcript.update(bytes((joint, tags, trace)) + differs.to_bytes(32, "little"))
    witness = data["witnesses"]["equal_marginals_with_context_mismatch"]
    a, b, context = (set(freeze(witness[key])) for key in ("candidate", "reference", "context_true_on"))
    assert [{row[i] for row in a} for i in (0, 1)] == [{row[i] for row in b} for i in (0, 1)]
    assert {row in context for row in a} - {row in context for row in b} == {True}
    assert data["counts"] == counts
    contexts = {key: len(population) - value.bit_count() for key, value in available.items()}
    assert data["preserved_contexts"] == contexts
    assert data["ordered_checks_sha256"] == transcript.hexdigest()
    return {"counts": counts, "preserved_contexts": contexts, "reconstructed_ordered_sha256": transcript.hexdigest(),
            "correlation_witness": witness}


def sequence(data):
    selected = freeze(data["first_outcome_order"])
    continuation = {int(key): freeze(value) for key, value in data["second_outcome_order_by_state"].items()}
    assert selected == tuple((tag, k, (f"prefix-write-{k}",) + (("raise",) if tag == "error" else ()))
                             for tag, k in product(("success", "error"), (0, 1)))
    gates = {key: Counter() for key in data["gates"]}
    total, outputs = 0, 0
    assert len(data["cases"]) == 60
    for (mask, pre), row in zip(product(range(1, 16), range(4)), data["cases"], strict=True):
        choices = choose(selected, mask)
        ready = set(choose((0, 1), pre))
        issues = [atom for atom in choices if atom[0] == "success" and atom[1] not in ready]
        actual = not issues
        decisions = {"all_successful": actual,
                     "some_successful": bool({atom[1] for atom in choices if atom[0] == "success"} & ready),
                     "all_final_states": {atom[1] for atom in choices} <= ready,
                     "unchecked": True}
        assert (mask, pre) == (row["first_mask"], row["second_precondition_mask"])
        assert tuple(choices) == freeze(row["declared_outcomes"])
        assert tuple(issues) == freeze(row["unmet_outcomes"]) and decisions == row["dispositions"]
        for gate, accepted in decisions.items():
            gates[gate]["admitted"] += accepted
            gates[gate]["false_admission"] += accepted and not actual
            gates[gate]["false_refusal"] += actual and not accepted
        if actual:
            paths = {atom: ((atom,) if atom[0] == "error" else tuple(
                (tag, value, (*atom[2], *trace)) for tag, value, trace in continuation[atom[1]]))
                     for atom in choices}
            allowed = set().union(*map(set, paths.values()))
            for first, a, b in product(range(1, 1 << len(choices)), range(1, 4), range(1, 4)):
                second = {0: a, 1: b}
                possible = set().union(*(set(paths[atom] if atom[0] == "error"
                                            else choose(paths[atom], second[atom[1]]))
                                         for atom in choose(choices, first)))
                assert possible <= allowed
                total += 1
                outputs += len(possible)
    assert gates == data["gates"]
    assert total == data["concrete_refinement_checks"] and outputs == data["concrete_outcomes_checked"]
    return {"contract_pairs": len(data["cases"]), "gates": gates, "concrete_cases": total, "observations": outputs}


CODES = ("retry", "fatal")


def primary(initial):
    return [(tag, state, code, (f"primary-{initial}:{code or tag}-{state}",))
            for tag, code in (("done", None), ("error", "retry"), ("error", "fatal"), ("cancelled", None))
            for state in (0, 1)] + [("diverged", None, None, (f"primary-{initial}:diverged",))]


def resume(code, state, prefix, wide=True):
    actions = [("done", state, None)]
    if wide:
        actions.append(("error", 0, "fatal") if state else ("diverged", None, None))
    return {(tag, value, err, (*prefix, f"handler:{code}-{state}:{tag}")) for tag, value, err in actions}


def exact_path(atom, handlers, initial, mode=None, wide=True):
    kind, state, code, prefix = atom
    if kind == "cancelled" and mode == "cancel_is_retry" and "retry" in handlers:
        return resume("retry", state, prefix, wide)
    if kind != "error" or code not in handlers:
        return {atom}
    return resume(code, initial if mode == "rollback_state" else state,
                  () if mode == "erase_prefix" else prefix, wide)


def rendered(value):
    outcome, state, code, trace = value
    return json.dumps({"outcome": outcome, "state": state, "code": code, "trace": trace},
                      sort_keys=True, separators=(",", ":"))


def recovery(data):
    counts = Counter()
    differences = Counter()
    transcript = sha256()
    refinements = range(512)
    for initial, bits in product((0, 1), range(4)):
        handlers = set(choose(CODES, bits))
        atoms = primary(initial)
        masks = [choose(atoms, mask) for mask in refinements]
        outcomes = [set().union(*(exact_path(atom, handlers, initial) for atom in branch)) for branch in masks]
        narrow = [set().union(*(exact_path(atom, handlers, initial, wide=False) for atom in branch)) for branch in masks]
        for mask, branch in enumerate(masks):
            chosen = {(code, state) for tag, state, code, _ in branch if tag == "error" and code in handlers}
            for pre in range(16):
                allowed = set(choose(tuple(product(CODES, (0, 1))), pre))
                counts["admission_profiles"] += 1
                counts["exists_false_admission"] += bool(chosen & allowed) and bool(chosen - allowed)
            counts["composition_profiles"] += 1
            for mode in ("rollback_state", "cancel_is_retry", "erase_prefix"):
                mutated = set().union(*(exact_path(atom, handlers, initial, mode=mode) for atom in branch))
                differences[mode] += mutated != outcomes[mask]
                counts["mutation_comparisons"] += 1
                witness = data["witnesses"][mode]
                if (initial, bits, mask) == (witness["initial"], sum(1 << CODES.index(x) for x in witness["handlers"]),
                                            witness["primary_mask"]):
                    assert witness["exact_only"] in {rendered(row) for row in outcomes[mask] - mutated}
                    assert witness["mutation_only"] in {rendered(row) for row in mutated - outcomes[mask]}
            report = (initial, bits, mask, sorted(map(rendered, outcomes[mask])))
            transcript.update(json.dumps(report, separators=(",", ":")).encode("ascii") + b"\n")
            for subset in refinements:
                if subset & mask == subset:
                    assert narrow[subset] <= outcomes[mask]
                    counts["refinement_comparisons"] += 1
    assert counts == data["counts"] and differences == data["disagreements"]
    assert transcript.hexdigest() == data["composition_rows_sha256"]
    return {"counts": counts, "mutations": differences, "reconstructed_ordered_sha256": transcript.hexdigest()}


def declared(data):
    n = 7
    counts = {"profiles": 6 ** n, "matches": 4 ** n, "different": 6 ** n - 5 ** n,
              "incomplete": 5 ** n - 4 ** n, "shared_only_false_admissions": 5 ** n - 4 ** n,
              "terminal_only_misses_definite_full_profile_difference": 3 ** (n - 2) - 2 ** (n - 2)}
    assert counts == data["counts"]
    return {"counts": counts, "independent_calculation": "Per-field disjoint combinatorial product"}


def finite_control(data):
    source = tuple(data["successor_order"])
    internal = source[:3]
    assert set(source[3:]) == {"return", "error"}
    observations = tuple(data["observation_order"])
    terminal = tuple(item for item in observations if item != "diverge")
    allowed = [frozenset(choose(terminal, mask)) for mask in range(8)]
    counters = Counter()
    for choices in product(range(32), repeat=3):
        counters["graphs"] += 1
        edges = {here: choose(source, mask) for here, mask in zip(internal, choices, strict=True)}
        for entry in internal:
            found = graph_outcomes(edges, entry)
            finite = found - {"diverge"}
            counters["outcome_comparisons"] += 1
            counters["divergent_starts"] += "diverge" in found
            counters["deadlocking_starts"] += "deadlock" in found
            for context in allowed:
                total, liberal = found <= context, finite <= context
                counters["postconditions_per_mode"] += 1
                counters["total_holds"] += total
                counters["liberal_holds"] += liberal
                counters["liberal_only_accepts_with_divergence"] += liberal and not total
                counters["deadlock_hidden_by_return_error_only"] += not liberal and finite - {"deadlock"} <= context
    assert counters == data["counts"], (counters, data["counts"])
    return counters

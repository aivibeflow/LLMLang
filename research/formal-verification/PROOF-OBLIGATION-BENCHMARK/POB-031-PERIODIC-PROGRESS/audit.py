"""Audit submitted bodies and prove the recurrence check over measured finite transitions."""

import argparse
from collections import Counter
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy


BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
NAMES = ("step", "ignore", "stall", "locate")
FIELDS = ("n", "a", "b", "c", "phase", "pending")
BITS = (0, 1)
DOMAIN = {(n, *bits, phase, pending) for n in range(1, 4) for bits in product(BITS, repeat=3)
          for phase in range(n) for pending in BITS}
GLOBALS = {"__builtins__": {}}


def logical(values):
    """Read the actual logical period from padded carrier inputs."""
    return tuple(values[1:values[0] + 1])


def code_fields(code):
    """Decode the phase, handled and retained pending fields."""
    phase, flags = divmod(code, 4)
    handled, pending = divmod(flags, 2)
    return phase, handled, pending


def locate(word):
    """Derive the independently expected first service time from enabled positions."""
    return min((index for index, action in enumerate(word, 1) if action), default=0)


def transition(values, variant):
    """Compute independent transition fields or the closed first-service index."""
    n, *_, phase, pending = values
    word = logical(values)
    if variant == "locate":
        return locate(word)
    next_phase = 0 if phase == n - 1 else phase + 1
    enabled = pending == 1 and word[phase] == 1
    handled = int(enabled and variant != "ignore")
    return (phase if variant == "stall" else next_phase, handled, int(pending and not handled))


def decoded(value, variant):
    """Keep closed record and transition results distinguishable."""
    return value if variant == "locate" else code_fields(value)


def wire(archive, name):
    """Check exact content-addressed backend bytes before interpretation."""
    member = archive / name
    data = member.read_bytes() if member.exists() else decompress(member.with_name(name + ".gz").read_bytes())
    assert sha256(data).hexdigest() == member.stem
    return data


def procedure(source, name):
    """Locate the exact selected procedure and its original conditions."""
    header, body = source.split("procedure " + name + "(", 1)[1].split("\n{\n", 1)
    return header, body.split("\n}\n", 1)[0]


def clauses(header, kind):
    """Extract all clauses of a known type from the exact emitted header."""
    prefix = kind + " "
    return [line[len(prefix):-1] for item in header.splitlines() if (line := item.strip()).startswith(prefix)]


def check_proof(row, name, archive, helpers):
    """Review outcome, exact selected roles, emitted condition and finite emitted outcomes."""
    subject = row["subject"]
    proof = row["report"]["result"]["report"]
    positive = name in ("step", "locate")
    expectation = "VERIFIED" if positive else "REJECTED"
    assert proof["status"] == expectation and (row["snapshot"] is not None) == positive
    assert row["gate"] == ("published" if positive else "VerificationFailed")
    roles = {item["obligation"]["kind"]: item["status"] for item in row["report"]["runs"]}
    assert roles == {"body_conformance": expectation, "public_refinement": "VERIFIED"}
    check, = proof["checks"]
    identities = proof["identities"][check["function"]]
    assert identities["implementation_hash"] == subject["implementation"]
    assert identities["provided_contract_hash"] == identities["required_or_public_contract_hash"] == subject["contract"]
    material = wire(archive, proof["boogie_source_sha256"] + ".bpl").decode()
    header, body = procedure(material, check["body_procedure"])
    public_header, public_body = procedure(material, check["refinement_procedure"])
    requires = clauses(header, "requires")
    assert requires == clauses(public_header, "requires")
    guarantee, = [clause for clause in clauses(header, "ensures") if "result_error == 0" in clause]
    assert public_body.count(guarantee) == 2
    parse, execute = helpers
    guards = [parse["formula"](guard) for guard in requires]
    goal = parse["formula"](guarantee)
    program = parse["statements"](body)
    effects = {}
    model = "locate" if name == "locate" else "step"
    for values in product(range(5), range(-1, 3), range(-1, 3), range(-1, 3), range(-1, 4), range(-1, 3)):
        args = {f"arg_{index}": value for index, value in enumerate(values)}
        admitted = all(eval(guard, GLOBALS, args) for guard in guards)
        assert admitted == (values in DOMAIN)
        if admitted:
            output, error = execute(program, values)
            assert error == 0
            wanted, = [candidate for candidate in range(-1, 13)
                       if eval(goal, GLOBALS, dict(args, result_error=0, result_value=candidate))]
            assert decoded(wanted, name) == transition(values, model)
            actual = decoded(output, name)
            assert actual == transition(values, name)
            assert eval(goal, GLOBALS, dict(args, result_error=error, result_value=output)) == (
                actual == transition(values, model))
            effects[values] = actual
    assert effects.keys() == DOMAIN
    witness = None
    if not positive:
        failure, = row["report"]["failures"]
        evidence = failure["evidence"]
        assert evidence["status"] == "confirmed-source"
        operands = tuple(evidence["arguments"][key] for key in FIELDS)
        assert operands in DOMAIN and evidence["observed_outcome"]["error"] is None
        actual = decoded(evidence["observed_outcome"]["value"], name)
        expected = transition(operands, model)
        assert actual == transition(operands, name) and actual != expected
        witness = {"carrier": operands, "actual": actual, "required": expected}
    return witness, effects


def lasso(carrier, edges):
    """Traverse until the identical finite state repeats, with no arbitrary cutoff."""
    state = (0, 1)
    visited = {}
    observed = []
    services = []
    while state not in visited:
        visited[state] = len(observed)
        old_phase, pending = state
        next_phase, handled, retained = edges[(*carrier, *state)]
        assert 0 <= next_phase < carrier[0] and retained in BITS
        observed.append((old_phase, pending, handled))
        state = (next_phase, retained)
        if handled:
            services.append(len(observed))
    assert len(services) <= 1
    return {"prefix": observed[:visited[state]], "cycle": observed[visited[state]:],
            "first_service": next(iter(services), 0), "pending_on_cycle": state[1]}


def count_transitions(edges):
    """Measure which properties fail independently on the complete carrier domain."""
    fields = ("phase", "handled", "pending")
    counts = Counter(dict.fromkeys(fields, 0))
    for inputs, actual in edges.items():
        required = transition(inputs, "step")
        counts.update([name for name, left, right in zip(fields, actual, required) if left != right])
    return dict(counts)


def audit(args):
    """Use ordinary artifacts and exact solver inputs to adjudicate every finite lasso."""
    encoded = args.receipt.read_bytes()
    data = json.loads(decompress(encoded) if args.receipt.suffix == ".gz" else encoded)
    for name in data["wire"]:
        wire(args.archive, name)
    helper_paths = ("POB015-DEFINED-DIVISION-01/check.py", "POB-037-COMMIT-MARKER/audit.py", "composed_oracles.py")
    helpers = []
    for relative in helper_paths:
        path = f"{BENCH}/{relative}"
        full = args.checkout / path
        assert sha256(full.read_bytes()).hexdigest() == data["sources"][path]
        helpers.append(runpy.run_path(str(full)))
    parse, executor, historical = helpers
    ordinary = {name: check_proof(data["claims"][name], name, args.archive, (parse, executor["execute"])) for name in NAMES}
    assert data["native"]["plain_fault_report"]["report"]["status"] == "NO_OBLIGATIONS"
    for name in ("ignore", "stall"):
        plain = data["native"]["plain_fault_subjects"][name]
        strong = data["claims"][name]["subject"]
        assert plain["body"] == strong["body"] and plain["implementation"] != strong["implementation"]
    modes = {}
    for mode, variants in data["native"]["modes"].items():
        edges = {}
        for name, row in variants.items():
            assert row["verification_status"] == "unchecked"
            assert (row["snapshot"] == data["claims"][name]["snapshot"]) == (name in ("step", "locate"))
            effects = {tuple(values): decoded(output, name) for *values, output in row["rows"]}
            assert len(effects) == len(row["rows"]) == len(DOMAIN)
            assert effects == ordinary[name][1]
            edges[name] = effects
        carrier_words = sorted({values[:4] for values in DOMAIN})
        observed = {}
        for carrier in carrier_words:
            word = logical(carrier)
            service = locate(word)
            direct = edges["locate"][(*carrier, 0, 1)]
            assert direct == service
            transitions = {name: lasso(carrier, edges[name]) for name in ("step", "ignore", "stall")}
            assert transitions["step"]["first_service"] == service
            assert transitions["ignore"]["first_service"] == 0
            assert transitions["stall"]["first_service"] == int(bool(word[0]))
            assert all(row["pending_on_cycle"] == int(row["first_service"] == 0) for row in transitions.values())
            result = {"admitted": bool(service), "direct_first_service": direct, **transitions}
            if word in observed:
                assert result == observed[word]
            observed[word] = result
        proved = historical["fair_lasso"]
        for variant, selected in (("reference", "step"), ("alternative", None), ("mutation", "ignore")):
            for period, admitted, o1, o2 in proved(variant):
                cell = observed[tuple(period)]
                eventual = bool(cell[selected]["first_service"] if selected else cell["direct_first_service"])
                assert (admitted, o1, o2) == (cell["admitted"], not cell["admitted"] or eventual, eventual)
        modes[mode] = {
            "carrier_states_per_variant": len(DOMAIN),
            "logical_state_count": len({(logical(values), values[-2], values[-1]) for values in DOMAIN}),
            "carrier_periods": len(carrier_words),
            "logical_periods": len(observed),
            "admitted_periods": sum(row["admitted"] for row in observed.values()),
            "transition_mismatches": {name: count_transitions(edges[name]) for name in ("step", "ignore", "stall")},
            "completed_admitted": {name: sum(row["admitted"] and bool(row[name]["first_service"])
                                             for row in observed.values()) for name in ("step", "ignore", "stall")},
            "periods": [{"period": period, **result} for period, result in sorted(observed.items(), key=lambda item: (len(item[0]), item[0]))],
        }
    assert modes["O0"] == modes["O3"]
    return {"ordinary_witnesses": {name: result[0] for name, result in ordinary.items()},
            "shared_modes": modes["O0"], "native_rows_across_both_modes": sum(
                len(row["rows"]) for variants in data["native"]["modes"].values() for row in variants.values())}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "receipt", "archive"):
        parser.add_argument(name, type=Path)
    print(json.dumps(audit(parser.parse_args()), indent=2, sort_keys=True))

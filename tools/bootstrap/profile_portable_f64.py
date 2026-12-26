"""Measure one cold current libm closure. Pending evidence is reported and fails the run."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
from time import monotonic_ns

from check_portable_float_calls import GROUPS, apply, scope, session, stage


def counterexamples(c):
    from unified_size_spelling_e2e import create
    ws = create(c, "libm")
    inputs = [0, 1, 1 << 63, 0x7ff0000000000000, 0x7ff8000000000001]
    ops = []
    for i, bits in enumerate(inputs):
        key = f"rule{i}"
        ops.append(dict(op="put_contract", id=key, rules=[
            dict(kind="requires", predicate=f"bits(value) == {bits:#x}"),
            dict(kind="ensures", predicate="bits(result) == (bits(value) ^ 0x8000000000000000)"),
        ]))
        for label, expr in [("good", "-value"), ("bad", "value")]:
            ops.append(dict(op="put_function", id=f"{label}{i}", provided_contract={"local": key},
                            signature="(value: F64, spare: F64) -> F64", canonical_body="{ " + expr + " }"))
    ops.extend([
        dict(op="put_interface", id="api", name="libm.toggle", signature=ops[1]["signature"],
             public_contract={"local": "rule0"}),
        dict(op="bind", interface={"local": "api"}, implementation={"local": "good0"},
             expected_implementation=None),
    ])
    edited = apply(c, ws, "models", ops)
    result = c.call("verify_workspace", scope(edited))["report"]
    assert not result["ok"] and result["report"]["status"] == "REJECTED"
    bodies = {r["implementation_hash"]: r for r in result["report"]["floating_checks"]
              if r["kind"] == "body_conformance"}
    assert len(bodies) == 2 * len(inputs)
    for i, bits in enumerate(inputs):
        assert bodies[edited["identities"][f"good{i}"]]["status"] == "VERIFIED"
        bad = bodies[edited["identities"][f"bad{i}"]]
        assert bad["status"] == "REJECTED" and bad["failed"] == "body-postcondition"
        model = bad["counterexample"]
        assert model["value"] == model["result"] == dict(type="F64", bits=f"0x{bits:016x}")
        assert model["spare"]["type"] == "F64" and 0 <= int(model["spare"]["bits"], 16) < 2**64
    error = c.call("commit_workspace", scope(edited), succeeds=False)
    assert error["code"] == "VerificationFailed", error
    print("checked", len(inputs), "exact models and", len(inputs), "valid controls")


def rounding_counterexamples(c):
    """Check a genuine bad summary consumer using an integer-only rounding oracle."""
    from check_portable_float_calls import PINS
    ws, _, pins = stage(c, ["trunc_f64"])
    provider = PINS["trunc_f64"][0]
    assert provider in pins.values()
    contract = "9bd0c82be7f1aaa5bfe9665ed2942ea440cbd2127f404ce23816b4e76ed385f2"
    ops = []
    for op in ("floor", "ceil"):
        ops += [
            dict(op="put_contract", id=op + "claim", rules=[
                dict(kind="ensures", predicate=f"bits(result) == bits({op}(value))")
            ]),
            dict(op="put_function", id=op + "mutant", provided_contract={"local": op + "claim"},
                 signature="(value: F64) -> F64",
                 canonical_body=f'{{ call("{provider}", "{contract}", value) }}'),
        ]
    edited = apply(c, ws, "badround", ops)
    result = c.call("verify_workspace", scope(edited))["report"]
    checks = result["report"]["floating_checks"]
    assert not result["ok"] and result["report"]["status"] == "REJECTED", checks
    assert all(r["status"] == "VERIFIED" for r in checks
               if r.get("implementation_hash") in pins.values())
    for op in ("floor", "ceil"):
        row, = [r for r in checks if r["kind"] == "body_conformance"
                and r["implementation_hash"] == edited["identities"][op + "mutant"]]
        assert row["status"] == "REJECTED" and row["failed"] == "body-postcondition", row
        model = row["counterexample"]
        raw = int(model["value"]["bits"], 16)
        actual = int(model["result"]["bits"], 16)
        # A discrepancy requires a fraction and the sign that rounds away
        # from zero. Reconstruct truncation by clearing fraction bits.
        sign = raw >> 63
        exponent = ((raw >> 52) & 2047) - 1023
        assert sign == int(op == "floor") and exponent < 52
        expected = sign << 63 if exponent < 0 else raw & ~((1 << (52 - exponent)) - 1)
        assert raw != expected and actual == expected, model
        print(op, hex(raw), hex(actual), flush=True)
    assert c.call("commit_workspace", scope(edited), succeeds=False)["code"] == "VerificationFailed"


def sqrt_masks():
    """Check the actual maintained guards independently of the solver."""
    import re
    from check_portable_float_calls import lib
    ops, _, _, _, _, functions, providers, _ = lib.active.numerical_plan()
    key = functions[providers["sqrt_f64"]]["provided_contract"]["local"]
    rules = next(op["rules"] for op in ops if op.get("id") == key)
    pairs = re.compile(r"\(bits\(value\) & (0x[\da-f]+)\) == (0x[\da-f]+)")
    masks = []
    for rule in rules:
        text = rule["predicate"]
        if "canonical_bits(sqrt(" in text and "exact(result, sqrt(value))" in text:
            (mask, value), = pairs.findall(text)
            masks.append((int(mask, 16), int(value, 16)))
    assert len(rules) == 88 and len(masks) == 83
    coverage, = [r["predicate"] for r in rules if r["predicate"].startswith("not (0 < bits(value)")]
    assert set(masks) == {(int(m, 16), int(v, 16)) for m, v in pairs.findall(coverage)}
    total = 0
    for i, (mask, value) in enumerate(masks):
        assert 0 <= mask < 1 << 64 and value & mask == value
        assert 0 < value <= (value | ((1 << 64) - 1 - mask)) < 0x7ff0000000000000
        assert all((value ^ other) & mask & common for common, other in masks[:i])
        total += 1 << (64 - mask.bit_count())
    assert total == 0x7ff0000000000000 - 1
    print("disjoint positive finite guards", len(masks), hex(total), flush=True)


def sqrt_evidence(checks, observed):
    from check_portable_float_calls import PINS
    provider, public = PINS["sqrt_f64"]
    bodies = {r["implementation_hash"]: r for r in checks if r["kind"] == "body_conformance"}
    caller = bodies[observed["sqrt_f64"]]
    direct = bodies[provider]
    contract = direct["provided_contract_hash"]
    assert caller["provided_contract_hash"] == contract and public != contract
    assert len(direct["direct_summaries"]) == 4 and not direct.get("bound_premises")
    for pin, provided in direct["direct_summaries"].items():
        assert bodies[pin]["provided_contract_hash"] == provided
    assert caller["bound_premises"] == [[provider, contract, public]]
    assert not caller.get("direct_summaries")


def sqrt_counterexamples(c):
    """A true canonical root conjunct cannot establish a false exact result."""
    from check_portable_float_calls import PINS
    ws, _, pins = stage(c, ["trunc_f64"])
    provider = PINS["trunc_f64"][0]
    assert provider in pins.values()
    contract = "9bd0c82be7f1aaa5bfe9665ed2942ea440cbd2127f404ce23816b4e76ed385f2"
    # All expected bits are exact powers of two or special encodings.
    sign, one, inf, nan = 1 << 63, 1023 << 52, 2047 << 52, 0x7ff8000000000000
    cases = [
        # input, canonical sqrt, trunc result, exact finite match
        (0, 0, 0, True), (sign, sign, sign, True), (one, one, one, True),
        (1025 << 52, 1024 << 52, 1025 << 52, False),
        (1, (1023 - 537) << 52, 0, False), (one | sign, nan, one | sign, False),
        (inf, inf, inf, False), (inf | sign, nan, inf | sign, False),
        (nan | 42, nan, nan | 42, False), (inf | 1, nan, inf | 1, False),
    ]
    # Exercise the dense path with 63 further genuine guarded guarantees on
    # integral inputs. Neither the failing input nor an unguarded claim is assumed.
    common = [dict(kind="ensures", predicate=(
        f"not (bits(value) == {e << 52:#x}) or (bits(result) == bits(value))"
    )) for e in range(1026, 1089)]
    ops = []
    for i, (bits, root, _, _) in enumerate(cases):
        predicate = (f"not (bits(value) == {bits:#x}) or "
                     f"((canonical_bits(sqrt(value)) == {root:#x}) and (exact(result, sqrt(value))))")
        ops.extend([
            dict(op="put_contract", id=f"claim{i}", rules=common + [dict(kind="ensures", predicate=predicate)]),
            dict(op="put_function", id=f"root{i}", provided_contract={"local": f"claim{i}"},
                 signature="(value: F64) -> F64",
                 canonical_body=f'{{ call("{provider}", "{contract}", value) }}'),
        ])
    edited = apply(c, ws, "badroot", ops)
    result = c.call("verify_workspace", scope(edited))["report"]
    assert not result["ok"] and result["report"]["status"] == "REJECTED"
    bodies = {r["implementation_hash"]: r for r in result["report"]["floating_checks"]
              if r["kind"] == "body_conformance"}
    assert all(bodies[pin]["status"] == "VERIFIED" for pin in pins.values())
    for i, (bits, _, actual, valid) in enumerate(cases):
        row = bodies[edited["identities"][f"root{i}"]]
        if valid:
            assert row["status"] == "VERIFIED", row
            continue
        assert row["status"] == "REJECTED" and row["failed"] == "body-postcondition", row
        model = row["counterexample"]
        assert int(model["value"]["bits"], 16) == bits and int(model["result"]["bits"], 16) == actual
        print(hex(bits), hex(actual), flush=True)
    assert c.call("commit_workspace", scope(edited), succeeds=False)["code"] == "VerificationFailed"


def measure(binary, root, store, group):
    root.mkdir(parents=True)
    journal = root / "journal"
    journal.touch()
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    with session(binary, root / "state", store) as (c, cpu):
        if group == "sqrtmodels":
            return sqrt_counterexamples(c)
        if group == "badround":
            return rounding_counterexamples(c)
        if group == "models":
            return counterexamples(c)
        if group == "sqrt64":
            sqrt_masks()
        names = GROUPS["round64"] + GROUPS["sqrt64"] if group == "combined" else GROUPS[group]
        ws, ops, pins = stage(c, names)
        edited = apply(c, ws, "named", ops)
        journal.write_text("")
        start = monotonic_ns()
        cpu_start = cpu()
        reply = c.call("verify_workspace", scope(edited))
        wall, server = monotonic_ns() - start, cpu() - cpu_start
        report = reply["report"]["report"]
        checks = report["floating_checks"]
        events = [json.loads(line) for line in journal.read_text().splitlines()]
        solver = [e for e in events if e["category"] == "solver" and e["step"] == "Z3"]
        observed = {n: edited["identities"]["observe_" + n] for n in names}
        shared = sum(e["step"] == "identical F64 query UNSAT" for e in events)
        assert len(solver) == reply["cache_stats"]["direct_z3_checks_started"]
        row = dict(image=sha256(binary.read_bytes()).hexdigest(), store=store, group=group,
                   providers=sorted(pins.values()), callers=observed, status=report["status"],
                   counts=Counter(r["status"] for r in checks), cache=reply["cache_stats"],
                   wall_ns=wall, server_cpu_ns=server, solver_commands=len(solver), shared=shared,
                   solver_ns=sum(e["elapsed_ns"] for e in solver))
        (root / "checks.json").write_text(json.dumps(checks, sort_keys=True, indent=2))
        (root / "metrics.json").write_text(json.dumps(row, sort_keys=True, indent=2))
        print(row["status"], row["counts"], wall / 1e9, len(solver), shared, row["solver_ns"] / 1e9, flush=True)
        assert reply["report"]["ok"] and row["status"] == "VERIFIED" and not report["primitive_boundaries"]
        bodies = {r["implementation_hash"] for r in checks if r["kind"] == "body_conformance"}
        assert bodies == set(pins.values()) | set(observed.values())
        assert all(r["status"] == "VERIFIED" for r in checks)
        if group == "sqrt64":
            sqrt_evidence(checks, observed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("group", choices=("round64", "round_basic64", "round_ties64", "sqrt64", "combined", "models", "badround", "sqrtmodels"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    measure(args.binary.resolve(), args.root.resolve(), args.store, args.group)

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


def measure(binary, root, store, group):
    root.mkdir(parents=True)
    journal = root / "journal"
    journal.touch()
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    with session(binary, root / "state", store) as (c, cpu):
        if group == "badround":
            return rounding_counterexamples(c)
        if group == "models":
            return counterexamples(c)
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("group", choices=("round64", "round_basic64", "round_ties64", "sqrt64", "combined", "models", "badround"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    measure(args.binary.resolve(), args.root.resolve(), args.store, args.group)

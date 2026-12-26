"""Cold and cached isolated forwarding obligations on the portable libm pins."""
import argparse
import json
import os
from pathlib import Path

from check_modular_sqrt import request
from check_portable_float_calls import GROUPS, PINS, stage, apply, scope, session, lib

ARMS = {
    "sqrt16": ["sqrt_f16"],
    "sqrtalias16": ["sqrtf16"],
    "sqrt32": ["sqrt_f32"],
    "sqrtalias": ["sqrtf"],
    "convert": ["from_f64_f16", "to_f64_f16"],
    "empty": ["from_f32_f16", "to_f32_f16"],
    "words": GROUPS["words"],
}


def audit(cold, callers):
    rows = cold["checks"]
    assert cold["status"] == "VERIFIED" and all(r["status"] == "VERIFIED" for r in rows)
    for name, caller in callers.items():
        provider, public = PINS[name]
        edge, = [r for r in rows if r["kind"] == "call_refinement" and r["caller_impl_hash"] == caller]
        assert (edge["implementation_hash"], edge["contract_hash"]) == (provider, public)
        strong = edge["provided_contract_hash"]
        for impl, required in [(provider, public), (caller, strong)]:
            assert any(r["kind"] == "public_refinement" and r["implementation_hash"] == impl
                       and r["contract_hash"] == required and r["provided_contract_hash"] == strong
                       for r in rows)
            body, = [r for r in rows if r["kind"] == "body_conformance" and r["implementation_hash"] == impl]
            assert body["provided_contract_hash"] == strong
        if name in ARMS["empty"] + ARMS["sqrt16"] + ARMS["sqrtalias16"]:
            assert not body.get("bound_premises")
        else:
            assert body["bound_premises"] == [[provider, strong, public]]
            assert body["summarized_bodies"] == {provider: strong}


def controls(c, ws, root, arm, callers):
    tables = lib.package_tables(c, "libm")
    for name, caller in callers.items():
        provider, public = PINS[name]
        api, = [key for key, row in tables["interfaces"].items() if row["name"] == "libm." + name]
        stale = apply(c, ws, "stale_" + name, [
            dict(op="bind", interface=api, implementation=provider, expected_implementation=caller),
        ], succeeds=False)
        assert stale["code"] == "Conflict" and provider in stale["message"] and caller in stale["message"]
        assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    if arm == "sqrt32":
        fn = dict(op="put_function", id="change", signature="(value: F32) -> F32",
                  canonical_body="{ value }", provided_contract=public)
        invalid = {
            "replacement": [fn, dict(op="bind", interface=api, implementation={"local": "change"},
                                     expected_implementation=provider)],
            "mismatch": [dict(fn, canonical_body=f'{{ call("{provider}", "{public}", value) }}')],
        }
        for tag, ops in invalid.items():
            error = apply(c, ws, tag, ops, succeeds=False)
            assert error["code"] == "ValidationFailed"
            reason = "wrong portable float binding" if tag == "replacement" else "unresolved exact float call"
            assert reason in error["message"]
            assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
        # Exercise grouped implication failure, then check precise per-rule models.
        cases = [
            ("falseclaim", "sqrt_f32", "value", "F32", "F32", 0x40800000, 0x40800000, 0x40000000),
            ("operand", "sqrt_f32", "-value", "F32", "F32", 0x40800000, 0x40000000, 0xffc00000),
        ]
    elif arm == "convert":
        # First midpoint above one, then its immediate binary64 successor.
        # Smallest binary16 subnormal widens to 2**-24.
        cases = [
            ("tie", "from_f64_f16", "value", "F64", "F16", 0x3ff0020000000000, 0x3c01, 0x3c00),
            ("above", "from_f64_f16", "value", "F64", "F16", 0x3ff0020000000001, 0x3c00, 0x3c01),
            ("tiny", "to_f64_f16", "-value", "F16", "F64", 1, 0x3e70000000000000, 0xbe70000000000000),
        ]
    else:
        return
    ops = []
    for tag, name, arg, src, dst, raw, claim, _ in cases:
        rules = [dict(kind="ensures", predicate=f"not (bits(value) == {raw:#x}) or (bits(result) == {claim:#x})")]
        if arm == "sqrt32":
            rules.insert(0, dict(kind="ensures", predicate=(
                "not (bits(value) == 0x40800000) or (canonical_bits(sqrt(value)) == 0x40000000)")))
        ops.extend([dict(op="put_contract", id=tag + "rules", rules=rules),
                    dict(op="put_function", id=tag, signature=f"(value: {src}) -> {dst}",
                         canonical_body=f"{{ libm::{name}({arg}) }}", provided_contract={"local": tag + "rules"})])
    bad = apply(c, ws, "counterexamples", ops)
    rejected = request(c, root, "negative", bad)
    assert rejected["status"] == "REJECTED"
    for tag, name, _, _, _, raw, _, expected in cases:
        row, = [r for r in rejected["checks"] if r["kind"] == "body_conformance"
                and r["implementation_hash"] == bad["identities"][tag]]
        assert row["status"] == "REJECTED" and row["failed"] == "body-postcondition", row
        assert row["summary_attempt"]["status"] == "REJECTED"
        assert PINS[name][0] in row["summary_attempt"]["summarized_bodies"]
        model = row["counterexample"]
        assert int(model["value"]["bits"], 16) == raw and int(model["result"]["bits"], 16) == expected, model
    assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"


def exercise(binary, root, store, arm, baseline):
    root.mkdir(parents=True)
    journal = root / "journal"
    journal.touch()
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    names = ARMS[arm]
    with session(binary, root / "state", store) as (c, _):
        ws, ops, _ = stage(c, names)
        edited = apply(c, ws, "named", ops)
        callers = {n: edited["identities"]["observe_" + n] for n in names}
        (root / "pins.json").write_text(json.dumps(callers))
        cold = request(c, root, "cold", edited)
        warm = request(c, root, "warm", edited)
        events = (root / "cold.journal").read_text().splitlines()
        grouped = sum(json.loads(line)["step"] == "public F32 root group UNSAT" for line in events)
        assert grouped == int(not baseline and arm in ("sqrt32", "sqrtalias")), grouped
        audit(cold, callers)
        audit(warm, callers)
        assert warm["z3"] == 0
        pub = request(c, root, "commit", edited, "commit_workspace")
        assert pub["version"] and pub["z3"] == 0
        t = lib.package_tables(c, "libm")
        for n, impl in callers.items():
            edge, = [e for e in t["verification_obligations"].values()
                     if e["kind"] == "call_compatibility" and e["callerImplHash"] == impl]
            assert [edge["calleeImplHash"], edge["callerRequiredContractHash"]] == PINS[n]
        (root / "obligations.json").write_text(json.dumps(t["verification_obligations"], sort_keys=True))
    with session(binary, root / "state", store) as (c, _):
        ws = c.call("open_workspace", dict(package_name="libm"))
        restart = request(c, root, "restart", ws)
        audit(restart, callers)
        assert restart["z3"] == 0
        controls(c, ws, root, arm, callers)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("arm", choices=ARMS)
    parser.add_argument("--baseline", action="store_true", help="expect no grouped proof on f856bab4")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    exercise(args.binary.resolve(), args.root.resolve(), args.store, args.arm, args.baseline)

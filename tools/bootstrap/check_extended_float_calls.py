"""Current FP8 and F80 provider selection and named callers, through ordinary MCP."""
import argparse
import json
import os
from pathlib import Path

from check_modular_sqrt import request
from check_portable_float_calls import PINS as PORTABLE, apply, lib, scope, session, stage

WIDEN = json.loads((lib.io.ROOT / "draft/src/server/f80_widening_pins.json").read_bytes())
EXACT = "76ba9d7f8fcc983d2a8cd4123bcc9c97376ac48f6c4edcaab5a26cf1c0b73279"
PINS = PORTABLE | {n: [h, EXACT] for n, h in WIDEN.items()}

FAMILIES = {
    "root": ("sqrt",),
    "words": ("from_bits", "to_bits", "abs", "copysign"),
    "convert": ("to_f64", "from_f64", "from_f32", "to_f32"),
    "round": ("ceil", "floor", "trunc"),
    "ceil": ("ceil",),
    "floor": ("floor",),
    "trunc": ("trunc",),
    "ties": ("round_ties_even",),
}
FORMATS = ("e4m3fn", "e5m2")
GROUPS = {family: [op + "_" + fmt for op in ops for fmt in FORMATS]
          for family, ops in FAMILIES.items()}
GROUPS.update(
    integers=sorted(WIDEN),
    widen=["from_" + fmt + "_f80" for fmt in (*FORMATS, "f16", "f32", "f64")],
    narrow=["to_" + fmt + "_f80" for fmt in (*FORMATS, "f16", "f32", "f64")],
    extended=["abs_f80", "copysign_f80", "ceil_f80", "floor_f80", "round_ties_even_f80"],
    aliases=["fabsl", "copysignl", "ceill", "floorl", "roundevenl"],
)


def controls(c, ws, root, family, callers):
    tables = lib.package_tables(c, "libm")
    for name, caller in callers.items():
        provider, public = PINS[name]
        api, = [k for k, row in tables["interfaces"].items() if row["name"] == "libm." + name]
        bind = dict(op="bind", interface=api, implementation=provider, expected_implementation=caller)
        stale = apply(c, ws, "stale_" + name, [bind], succeeds=False)
        assert stale["code"] == "Conflict" and caller in stale["message"] and provider in stale["message"]
        assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    if family == "integers":
        name = "from_u64_f80"
        provider, public = PINS[name]
        api, = [k for k, row in tables["interfaces"].items() if row["name"] == "libm." + name]
        fn = dict(op="put_function", id="wrong", provided_contract=public,
                  signature="(value: U64) -> F80", canonical_body="{ libm::from_i64_f80(value) }")
        for tag, ops in {
            "signed": [fn],
            "wrong_width": [dict(fn, canonical_body="{ libm::from_u32_f80(value) }")],
            "override": [dict(op="bind", interface=api, implementation=provider,
                              expected_implementation=None, arch="x86_64", os="linux")],
        }.items():
            error = apply(c, ws, tag, ops, succeeds=False)
            assert error["code"] == "ValidationFailed", error
            assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
        # The full 64-bit significand retains the low bit of U64::MAX.
        bad = apply(c, ws, "wrong_lsb", [
            dict(op="put_contract", id="incorrect", rules=[dict(kind="ensures", predicate=(
                "not (value == 0xffffffffffffffff) or (significand(result) == 0xfffffffffffffffe)"
            ))]),
            dict(fn, provided_contract={"local": "incorrect"}, canonical_body="{ libm::from_u64_f80(value) }"),
        ])
        result = request(c, root, "negative", bad)
        assert result["status"] == "REJECTED"
        row, = [r for r in result["checks"] if r["kind"] == "body_conformance"
                and r["implementation_hash"] == bad["identities"]["wrong"]]
        assert row["status"] == "REJECTED" and row["failed"] == "body-postcondition", row
        assert row["counterexample"]["value"]["bits"] == "0xffffffffffffffff"
        assert row["counterexample"]["result"]["bits"] == "0x403effffffffffffffff"
        assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"
        return
    if family not in ("root", "widen"):
        return
    if family == "root":
        # Negative zero is preserved. Negative nonzero roots and NaNs have
        # the canonical encodings specified by each exact public relation.
        cases = [
            ("zero", "sqrt_e4m3fn", "F8E4M3FN", "F8E4M3FN", "value", 0x80, 0, 0x80),
            ("nan", "sqrt_e5m2", "F8E5M2", "F8E5M2", "value", 0xff, 0xff, 0x7e),
            ("operand", "sqrt_e4m3fn", "F8E4M3FN", "F8E4M3FN", "-value", 0x38, 0x38, 0x7f),
        ]
    else:
        cases = [
            ("operand", "from_f64_f80", "F64", "F80", "-value", 0x3ff0000000000000,
             0x3fff, 0xbfff8000000000000000),
        ]
    name = "sqrt_e5m2" if family == "root" else "from_f64_f80"
    provider, public = PINS[name]
    api, = [k for k, row in tables["interfaces"].items() if row["name"] == "libm." + name]
    bind = dict(op="bind", interface=api, implementation=provider)
    other = PINS[next(n for n in callers if n != name)][1]
    fn = dict(op="put_function", id="different", provided_contract=public,
              signature="(value: F8E5M2) -> F8E5M2" if family == "root" else "(value: F64) -> F80",
              canonical_body="{ value }" if family == "root" else "{ libm::from_f64_f80(-value) }")
    for tag, ops in {
        "changed": [fn, dict(bind, implementation={"local": "different"}, expected_implementation=provider)],
        "override": [dict(bind, expected_implementation=None, arch="x86_64", os="linux")],
        "contract": [dict(fn, canonical_body=f'{{ call("{provider}", "{other}", value) }}')],
        "arity": [dict(fn, canonical_body=f"{{ libm::{name}() }}")],
    }.items():
        error = apply(c, ws, tag, ops, succeeds=False)
        assert error["code"] == "ValidationFailed", error
        if tag in ("changed", "override"):
            assert "wrong portable float binding" in error["message"], error
        if tag == "contract":
            assert "unresolved exact float call" in error["message"], error
        assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    changes = []
    for tag, n, src, dst, arg, raw, claim, _ in cases:
        field = "sign_exponent" if dst == "F80" else "bits"
        predicate = f"not (bits(value) == {raw:#x}) or ({field}(result) == {claim:#x})"
        changes.extend([
            dict(op="put_contract", id=tag + "rule", rules=[dict(kind="ensures", predicate=predicate)]),
            dict(op="put_function", id=tag, signature=f"(value: {src}) -> {dst}",
                 canonical_body=f"{{ libm::{n}({arg}) }}", provided_contract={"local": tag + "rule"}),
        ])
    bad = apply(c, ws, "badclaims", changes)
    result = request(c, root, "negative", bad)
    assert result["status"] == "REJECTED"
    for tag, n, _, dst, _, raw, _, expected in cases:
        row, = [r for r in result["checks"] if r["kind"] == "body_conformance"
                and r["implementation_hash"] == bad["identities"][tag]]
        assert row["status"] == "REJECTED" and row["failed"] == "body-postcondition", row
        assert PINS[n][0] in row["summary_attempt"]["summarized_bodies"]
        model = row["counterexample"]
        assert int(model["value"]["bits"], 16) == raw
        assert model["result"]["type"] == dst
        assert int(model["result"]["bits"], 16) == expected, model
    assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"


def exercise(binary, root, store, family):
    root.mkdir(parents=True)
    journal = root / "journal"
    journal.touch()
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    names = GROUPS[family]
    with session(binary, root / "state", store) as (c, _):
        ws, ops, providers = stage(c, names, PINS)
        edited = apply(c, ws, "named", ops)
        callers = {n: edited["identities"]["observe_" + n] for n in names}
        (root / "pins.json").write_text(json.dumps(callers))
        cold = request(c, root, "cold", edited)
        assert cold["status"] == "VERIFIED"
        bodies = {r["implementation_hash"]: r for r in cold["checks"] if r["kind"] == "body_conformance"}
        assert bodies.keys() == set(providers.values()) | set(callers.values())
        assert all(r["status"] == "VERIFIED" for r in cold["checks"])
        for name, caller in callers.items():
            provider, public = PINS[name]
            strong = bodies[provider]["provided_contract_hash"]
            assert bodies[caller]["provided_contract_hash"] == strong
            edge, = [r for r in cold["checks"] if r["kind"] == "call_refinement"
                     and r["caller_impl_hash"] == caller]
            assert (edge["implementation_hash"], edge["contract_hash"], edge["provided_contract_hash"]) == (
                provider, public, strong)
            for impl, contract in [(provider, public), (caller, strong)]:
                assert any(r["kind"] == "public_refinement" and r["implementation_hash"] == impl
                           and r["contract_hash"] == contract and r["provided_contract_hash"] == strong
                           for r in cold["checks"])
            if public == strong:
                assert bodies[caller]["bound_premises"] == [[provider, strong, public]]
            else:
                assert not bodies[caller].get("bound_premises")
        pub = request(c, root, "commit", edited, "commit_workspace")
        assert pub["version"] and pub["z3"] == 0
        tables = lib.package_tables(c, "libm")
        obligations = tables["verification_obligations"]
        for name, caller in callers.items():
            edge, = [r for r in obligations.values() if r["kind"] == "call_compatibility"
                     and r["callerImplHash"] == caller]
            assert [edge["calleeImplHash"], edge["callerRequiredContractHash"]] == PINS[name]
            if name in WIDEN:
                ast = tables["functions"][caller]["semanticBody"]
                assert ast["body"]["statements"][0]["value"] == {
                    "kind": "f80_from_integer", "ty": name.split("_")[1],
                    "operand": {"kind": "binding", "id": 0},
                }
        (root / "obligations.json").write_text(json.dumps(obligations, sort_keys=True))
        built = c.call("build_package", dict(package_name="libm", target="linux-x86_64"))
        assert built["verification_status"] == "unchecked"
    with session(binary, root / "state", store) as (c, _):
        ws = c.call("open_workspace", dict(package_name="libm"))
        reopened = request(c, root, "restart", ws)
        assert reopened["status"] == "VERIFIED" and reopened["z3"] == 0
        controls(c, ws, root, family, callers)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("family", choices=GROUPS)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    exercise(args.binary.resolve(), args.root.resolve(), args.store, args.family)

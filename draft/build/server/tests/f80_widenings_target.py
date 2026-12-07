"""Prove direct F80 widening and the refusal to publish inexact bodies."""

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


SOURCE = DRAFT / "src/server/upgrade/f64_to_f80.llm"


def widening_postcondition(infinity=None, negative_infinity=None):
    cases = ["(is_finite(value) and exact(value, result))"]
    if infinity is not None:
        cases.extend((
            f"(bits(value) == {infinity:#x} and sign_exponent(result) == 0x7fff"
            " and significand(result) == 0x8000000000000000)",
            f"(bits(value) == {negative_infinity:#x} and sign_exponent(result) == 0xffff"
            " and significand(result) == 0x8000000000000000)",
        ))
    cases.append("(is_nan(value) and sign_exponent(result) == 0x7fff"
                 " and significand(result) == 0xc000000000000000)")
    return " or ".join(cases)


F64_POSTCONDITION = widening_postcondition(0x7ff0000000000000, 0xfff0000000000000)


def check_f80_widenings(client):
    workspace = client.call("create_package", {"name": "f80_widenings", "language_version": "2.5.8.1.1"})
    version = {"op": "set_version", "version": "1", "expected_version": None}
    body = SOURCE.read_text(encoding="utf-8").strip()
    signature = "(value: F64) -> F80"
    rules = [{"kind": "ensures", "predicate": F64_POSTCONDITION}]
    client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    math = client.call("import_package", {"path": str(DRAFT / "packages/libm")})
    operations = [
        version,
        {"op": "pin_dependency", "name": "libm", "version": math["version"], "expected_version": None},
        *declare("from_f64", signature, body, rules),
    ]
    smaller = (
        ("f32", "F32", "value as F64", 0x7f800000, 0xff800000, 0x3f800000),
        ("f16", "F16", "libm::to_f64_f16(value)", 0x7c00, 0xfc00, 0x3c00),
        ("e4m3fn", "F8E4M3FN", "libm::to_f64_e4m3fn(value)", None, None, 0x38),
        ("e5m2", "F8E5M2", "libm::to_f64_e5m2(value)", 0x7c, 0xfc, 0x3c),
    )
    for suffix, kind, widened, infinity, negative_infinity, _ in smaller:
        operations.extend(declare(
            f"from_{suffix}", f"(value: {kind}) -> F80", f"{{ f80_widenings::from_f64({widened}) }}",
            [{"kind": "ensures", "predicate": widening_postcondition(infinity, negative_infinity)}],
        ))
    authored = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "F80-widenings", operations,
    ))
    report = client.call("verify_workspace", scope(authored))["report"]
    assert report["ok"], report
    checked = {(row["implementation_hash"], row["kind"])
               for row in report["report"]["floating_checks"]
               if row["status"] == "VERIFIED" and not row.get("primitive_assumptions")}
    names = ("from_f64", *(f"from_{suffix}" for suffix, *_ in smaller))
    assert {(authored["identities"][name], kind) for name in names
            for kind in ("body_conformance", "public_refinement")} <= checked, report
    committed = client.call("commit_workspace", scope(authored))

    mutations = (
        ("wrong_nan_sign", "from_words(0x7fffu16,", "from_words(sign | 0x7fffu16,", 0xfff0000000000001),
        ("wrong_infinity_sign", "sign | 0x7fffu16,", "0x7fffu16,", 0xfff0000000000000),
        ("wrong_zero_sign", "from_words(sign, 0u64)", "from_words(0u16, 0u64)", 0x8000000000000000),
        ("wrong_exponent", "absolute < 0x4000", "absolute <= 0x4000", 0x4000000000000000),
        ("wrong_fraction", "<< 11u32", "<< 10u32", 0x3ff8000000000000),
        ("wrong_subnormal", "absolute << 12u32", "absolute << 13u32", 1),
    )
    invalid = client.call("create_package", {"name": "f80_widenings_invalid", "language_version": "2.5.8.1.1"})
    operations = [
        version,
        {"op": "pin_dependency", "name": "libm", "version": math["version"], "expected_version": None},
        {"op": "pin_dependency", "name": "f80_widenings", "version": committed["version"], "expected_version": None},
    ]
    expected_inputs = {name: ("F64", encoding) for name, _, _, encoding in mutations}
    for suffix, kind, widened, infinity, negative_infinity, encoding in smaller:
        name = f"wrong_{suffix}_sign"
        wrong_sign = widened.replace("value", "-value")
        operations.extend(declare(name, f"(value: {kind}) -> F80",
                                  f"{{ f80_widenings::from_f64({wrong_sign}) }}", [
            {"kind": "requires", "predicate": f"bits(value) == {encoding:#x}"},
            {"kind": "ensures", "predicate": widening_postcondition(infinity, negative_infinity)},
        ]))
        expected_inputs[name] = (kind, encoding)
    for name, old, new, encoding in mutations:
        assert body.count(old) == 1, old
        mutated = body.replace(old, new)
        operations.extend(declare(name, signature, mutated,
                                  [{"kind": "requires", "predicate": f"bits(value) == {encoding:#x}"}, *rules]))
    edited = client.call("apply_change_set", apply_request(
        invalid["workspace_id"], 0, "F80-widening-negative-controls", operations,
    ))
    refusal = client.call("commit_workspace", scope(edited), succeeds=False)
    assert refusal["code"] == "VerificationFailed", refusal
    failed = {row["function"]["impl_hash"]: row for row in refusal["verification"]["failures"]
              if row["kind"] == "body-postcondition"}
    assert set(failed) == {edited["identities"][name] for name in expected_inputs}, refusal
    for name, (kind, encoding) in expected_inputs.items():
        witness = failed[edited["identities"][name]]["evidence"]["counterexample"]["value"]
        assert witness["type"] == kind and int(witness["bits"], 16) == encoding, witness

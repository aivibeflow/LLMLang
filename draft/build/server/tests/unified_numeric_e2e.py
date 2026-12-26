"""Focused ordinary MCP coverage for the current libm numerical operations."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_duplicates_e2e import create, session
from unified_cycle_e2e import publish, scope
from unified_size_spelling_e2e import apply, public_function, digest

DRAFT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(DRAFT.parent / "tools/bootstrap"))
from active_size_closure import numerical_plan, floating


def providers(client):
    ops, ids, _, _, _, functions, names, _ = numerical_plan()
    pins = json.loads((DRAFT/"src/server/f80_conversion_pins.json").read_text())
    keep = {names[n] for n in pins}
    assert len(keep) == 17
    exports = [o for o in ops if o.get("name", "").split(".")[-1] in pins]
    bindings = [o for o in ops if o["op"] == "bind" and ids[o["implementation"]["local"]] in keep]
    contracts = {functions[k]["provided_contract"]["local"] for k in keep}
    selected = [o for o in ops if o.get("id") in contracts] + exports + bindings
    plan = selected, ids, keep, keep, set(), {k:functions[k] for k in keep}, names, set()
    ws, current = floating.stage(client, create(client, "libm"), plan)
    assert {n:current[names[n]] for n in pins} == pins
    return ws


def exercise(client, root):
    ws = providers(client)
    ops = [{"op":"put_contract","id":"plain","rules":[]}]
    for ty, width in [("F8E4M3FN",8),("F8E5M2",8),("F16",16),("F32",32),("F64",64),("F80",80)]:
        rule = ("sign_exponent(result) == (sign_exponent(value) ^ 0x8000) and significand(result) == significand(value)"
                if width == 80 else f"bits(result) == (bits(value) ^ {1 << (width-1):#x})")
        key = "neg_" + ty.lower()
        ops.append({"op":"put_contract","id":key+"_rule","rules":[{"kind":"ensures","predicate":rule}]})
        f, api, b = public_function("libm", key, f"(value: {ty}) -> {ty}", "{ -value }")
        ops.extend([{**f,"provided_contract":{"local":key+"_rule"}},
                    {**api,"public_contract":{"local":key+"_rule"}}, b])
    # Split at the same exponent boundaries as the exact truncation
    # contract. Together the four disjoint guards cover every input.
    head = "(sign_exponent(value) & 0x7fff)"
    guards = [f"{head} < 0x3fff", f"{head} >= 0x3fff and {head} < 0x401e",
              f"{head} >= 0x401e and {head} < 0x403e", f"{head} >= 0x403e"]
    for ty in ("i8","i16","i32","i64","u8","u16","u32","u64"):
        for checked in (True,False):
            name = ("try_" if checked else "") + "to_" + ty + "_f80"
            result = f"Option<{ty.upper()}>" if checked else ty.upper()
            rules = ([{"kind":"ensures","predicate":
                       f"not ({guard}) or checked_integral_conversion(trunc(value), result)"}
                      for guard in guards]
                     if checked else [{"kind":"requires","predicate":f"fits_{ty}(trunc(value))"},
                                      {"kind":"ensures","predicate":"exact(trunc(value), result)"}])
            key = "convert_" + name
            if not checked or ty == "i8":
                ops.append({"op":"put_contract","id":key+"_rule","rules":rules})
            contract = {"local":("convert_try_to_i8_f80" if checked else key)+"_rule"}
            trunc = "truncl" if checked else "trunc_f80"
            f, api, b = public_function("libm", key, f"(value: F80) -> {result}",
                                        f"{{ libm::{name}(libm::{trunc}(value)) }}")
            ops.extend([{**f,"provided_contract":contract},{**api,"public_contract":contract},b])
    sample = next(o for o in ops if o.get("id")=="convert_try_to_i8_f80")
    for key, bad in [("raw","libm::try_to_i8_f80(value)"),
                     ("wronground","libm::try_to_i8_f80(libm::floor_f80(value))"),
                     ("wrongwidth","libm::try_to_i16_f80(libm::trunc_f80(value))"),
                     ("wrongmode","libm::to_i8_f80(libm::trunc_f80(value))"),
                     ("retired","libm::try_to_u128_f80(libm::trunc_f80(value))"),
                     ("wrongcase","libm::try_to_I8_f80(libm::trunc_f80(value))")]:
        apply(client,ws,key,[ops[0],{**sample,"canonical_body":"{ "+bad+" }",
                                    "provided_contract":{"local":"plain"}}],succeeds=False)
    edited = apply(client,ws,"numeric",ops)
    previous = -1
    while True:
        v = client.call("verify_workspace",scope(edited))["report"]
        checks = v["report"]["floating_checks"]
        pending = [c for c in checks if c["status"]!="VERIFIED"]
        count = len(checks)-len(pending)
        print(v["report"]["status"],count,len(checks),str(pending[:1])[:640])
        if not pending:
            break
        assert count > previous and all(c["status"] == "UNKNOWN" and any(
            t in c.get("diagnostic","") for t in ("time limit","deadline")) for c in pending)
        previous = count
    assert v["ok"] and v["report"]["status"] == "VERIFIED"
    assert not v["report"]["primitive_boundaries"]
    assert {c["implementation_hash"] for c in checks if c["kind"]=="body_conformance"} == (
        set(json.loads((DRAFT/"src/server/f80_conversion_pins.json").read_text()).values())
        | {edited["identities"][o["id"]] for o in ops if o["op"]=="put_function"})
    publish(client,edited)
    tables = client.call("inspect_spg",{"package_name":"libm","mode":"raw"})["tables"]
    pins = json.loads((DRAFT/"src/server/f80_conversion_pins.json").read_text())
    for op in ops:
        if op["op"] != "put_function":
            continue
        name = op["id"]
        pin = edited["identities"][name]
        row = tables["functions"][pin]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
        value = row["semanticBody"]["body"]["statements"][0]["value"]
        if name.startswith("neg_"):
            assert value == {"kind":"float_negate","operand":{"kind":"binding","id":0}}
            continue
        symbol = name.removeprefix("convert_")
        assert value == {"kind":"f80_to_integer","ty":symbol.split("_")[-2],
                         "mode":"checked" if symbol.startswith("try_") else "proof",
                         "operand":{"kind":"binding","id":0}},value
        edges = [e for e in tables["verification_obligations"].values()
                 if e["kind"]=="call_compatibility" and e["callerImplHash"]==pin]
        assert {e["calleeImplHash"] for e in edges} == {pins[symbol],pins["trunc_f80"]}
        for e in edges:
            assert e["callerRequiredContractHash"] == tables["functions"][e["calleeImplHash"]]["providedContractHash"]
    build = client.call("build_package",{"package_name":"libm","target":"linux-x86_64"})
    from numeric_native_oracle import floats
    floats(build, root)
    stale = dict(build["build_inputs"], generated_source_sha256="0"*64)
    error = client.call("build_package", {"package_name":"libm","target":"linux-x86_64",
                                          "expected_build_inputs":stale}, succeeds=False)
    assert error["code"] == "MissingDependency"
    # No precondition on this wrapper. Verification must reject its call.
    fresh = client.call("open_workspace",{"package_name":"libm"})
    api, = [i for i,row in tables["interfaces"].items() if row["name"]=="libm.trunc_f80"]
    override = {"op":"bind","interface":api,"implementation":pins["trunc_f80"],
                "arch":"x86_64","os":"linux","expected_implementation":None}
    error = apply(client,fresh,"override",[override],succeeds=False)
    assert "wrong portable F80 binding" in error["message"], error
    f = next(o for o in ops if o.get("id")=="convert_to_i8_f80")
    bad = apply(client,fresh,"unsafe_conversion",[{**f,"provided_contract":edited["identities"]["plain"]}])
    response = client.call("verify_workspace",scope(bad))["report"]
    assert not response["ok"] and any(c["status"]=="REJECTED" and c["kind"]=="callee_precondition"
                                      for c in response["report"]["floating_checks"])
    client.call("commit_workspace",scope(bad),succeeds=False)


if __name__ == "__main__":
    with TemporaryDirectory() as temp, session(Path(sys.argv[1]).resolve(), Path(temp)) as client:
        exercise(client,Path(temp))

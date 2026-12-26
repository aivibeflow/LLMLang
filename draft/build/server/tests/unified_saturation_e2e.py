"""Exercise both ADR-049 saturation nodes with the pending builtin providers."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_duplicates_e2e import create, session
from unified_cycle_e2e import publish, scope
from unified_size_spelling_e2e import apply, public_function, digest
from unified_guarded_float_e2e import rows, prepared_plan
from builtin_instruction_e2e import route_providers
from libm_instruction_review import check_path

TARGET = {"arch":"x86_64","os":"linux"}
SHAPES = {"u8x16":"Vector<U8,16>","i16x8":"Vector<I16,8>"}


def check(client, ws):
    response = client.call("verify_workspace", scope(ws))["report"]
    report = response["report"]
    print(report["status"], len(report["primitive_boundaries"]))
    assert response["ok"]
    assert len(report["primitive_boundaries"]) == 2
    for row in report["primitive_boundaries"]:
        review = row["primitive_contract"]["instruction_review"]
        assert row["status"] == "ASSUMED" and review["approval"] == "PENDING"
        assert review["outcome_selected"] is False and review["linked_receipt"] is None
    return publish(client, ws)["version_hash"]


def exercise(client, root):
    names = {i["interfaceHash"]:i["name"] for i in rows("interfaces")}
    keys = {b["implHash"] for b in rows("bindings") if "simd_add_sat" in names[b["interfaceHash"]]}
    ops, ids, *_ = prepared_plan(False, keys, False, True)
    route_providers(ops)
    providers = [o for o in ops if ids.get(o.get("id")) in keys and o["op"] == "put_function"]
    bindings = [o for o in ops if o["op"] == "bind" and ids[o["implementation"]["local"]] in keys]
    apis = [{**o, "signature":next(f["signature"] for f in providers
                                  if f["id"] == b["implementation"]["local"])}
            for b in bindings for o in ops if o.get("id") == b["interface"]["local"]]
    plain, = [o for o in ops if o.get("id") == providers[0]["provided_contract"]["local"]]
    assert not plain["rules"] and len(providers) == len(bindings) == len(apis) == 2
    ws = apply(client, create(client,"builtin"), "providers", [plain,*providers,*apis,*bindings])
    version = check(client, ws)
    stored = client.call("inspect_spg", {"package_name":"builtin","mode":"raw"})["tables"]
    for b in stored["bindings"].values():
        name = stored["interfaces"][b["interfaceHash"]]["name"].removeprefix("builtin.simd_")
        body = stored["functions"][b["implHash"]]["semanticBody"]["body"]
        proofs = check_path(body, name, True)["proofs"]
        assert [p["negation"] for p in proofs] == ["sat","sat","unsat"], proofs
    ws = apply(client,create(client,"libm"),"require",[
        {"op":"put_import","library":"builtin","type":"native_package","version":version},
        plain,*apis])
    contract = ws["identities"][plain["id"]]
    def public(name, ty, module, symbol):
        f, api, b = public_function("libm", name, f"(a: {ty}, b: {ty}) -> {ty}",
                                    f"{{ {module}::{symbol}(a, b) }}")
        return [{**f,**TARGET,"provided_contract":contract},
                {**api,"public_contract":contract},{**b,**TARGET}]
    routes, wrappers = [], []
    for suffix, ty in SHAPES.items():
        symbol = "simd_add_sat_" + suffix
        routes.extend(public(symbol, ty, "builtin", symbol))
        wrappers.extend(public("sat_"+suffix, ty, "libm", symbol))
    sample = wrappers[0]
    for key, change in [("wrongarch",{"arch":"aarch64"}),("wrongos",{"os":"macos"}),
                        ("lane",{"canonical_body":wrappers[3]["canonical_body"]}),
                        ("operand",{"canonical_body":sample["canonical_body"].replace("a, b","b, a")})]:
        apply(client, ws, key, [{**sample,**change}], succeeds=False)
    missing = apply(client,ws,"missing",[sample],succeeds=False)
    assert "missing" in missing["message"], missing
    ws = apply(client,ws,"routes",routes)
    edited = apply(client,ws,"wrappers",wrappers)
    check(client, edited)
    tables = client.call("inspect_spg",{"package_name":"libm","mode":"raw"})["tables"]
    for suffix in SHAPES:
        pin = edited["identities"]["sat_"+suffix]
        row = tables["functions"][pin]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
        body = row["semanticBody"]["body"]
        value = body["statements"][0]["value"]
        assert value == {"kind":"simd_add_sat","ty":body["result"],
                         "left":{"kind":"binding","id":0},"right":{"kind":"binding","id":1}}
        assert body["parameters"] == [body["result"]]*2
        edge, = [e for e in tables["verification_obligations"].values()
                 if e["kind"]=="call_compatibility" and e["callerImplHash"]==pin]
        assert edge["calleeImplHash"] == ws["identities"]["simd_add_sat_"+suffix]
    build = client.call("build_package",{"package_name":"libm","target":"linux-x86_64"})
    from numeric_native_oracle import saturation
    saturation(build, root)


if __name__ == "__main__":
    with TemporaryDirectory() as temp, session(Path(sys.argv[1]).resolve(),Path(temp)) as client:
        exercise(client,Path(temp))

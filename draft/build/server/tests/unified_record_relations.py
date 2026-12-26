"""An exact public field mapping must survive argument permutations and selection."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_invariant_constructor import (
    TARGET, apply, create, declarations, digest, public_function, run_native_witness, scope, session,
)
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_cycle_e2e import publish
from unified_parameter_discovery import exact, query

CLAIM = "record_result(low = x + (y / 0), high = x, tag = t)"
UPDATE = "{ p.low = y; p.low = x; p.high = x; p.tag = t; return p; }"
CALL = "{ return points::update(x, p, t, y); }"


def rows(name):
    defs = declarations(name)
    shape = [("low", "U64"), ("high", "U64"), ("tag", "U8")]
    defs[1]["rules"] = defs[1]["rules"][:1]
    defs[1]["state_signature"]["roles"][0]["shape"]["fields"] = [
        dict(path=[key], type=kind) for key, kind in shape]
    defs[2]["fields"] = [dict(name=key, type=kind) for key, kind in shape]
    defs[2]["copy_policy"] = "copyable"
    return defs + [dict(op="put_contract", id="mapping", rules=[dict(kind="ensures", predicate=CLAIM)])]


def function(ids, owner, name, source):
    ty = '{"struct_impl_hash":"' + ids["range"] + '"}'
    args = dict(update=f"x: U64, p: {ty}, t: U8, y: U64", make="x: U64, t: U8")
    signature = f'({args.get(name, f"p: {ty}, y: U64, x: U64, t: U8")}) -> {ty}'
    ops = public_function(owner, name, signature, source.replace("PIN", ids["range"]))
    key = "plain" if name == "make" else "mapping"
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids[key]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def verify(client, ws, caller, provider, ids, failure=None):
    outcome = client.call("verify_workspace", scope(ws))
    report = outcome["report"]["report"]
    assert outcome["report"]["ok"] == (failure is None), str(report)[:2000]
    checks = report["record_result_checks"]
    assert all(r["status"] == "VERIFIED" for r in report["state_mutation_checks"])
    assert {c["kind"] for c in checks if c["implementation_hash"] == caller} == {"body_conformance", "public_refinement"}
    assert {"body_conformance", "call_refinement"} <= {c["kind"] for c in checks if c["implementation_hash"] == provider}
    if failure:
        for c in checks:
            if c["implementation_hash"] == failure:
                assert c["arguments"]["x"] != c["arguments"]["y"]
                assert c["result"]["low"] != c["expected"]["low"]
    for impl in (caller, provider):
        rows = [c for c in checks if c["implementation_hash"] == impl]
        assert rows and all(c["contract_hash"] == ids["mapping"] for c in rows)
        for c in rows:
            assert c["status"] == ("REJECTED" if impl == failure else "VERIFIED"), c
            if impl == caller:
                ref = c["public_result_call"]
                assert ref["callee_impl_hash"] == provider and ref["argument_slots"] == ([1,0,3,2] if failure == caller else [2,0,3,1])
                assert ref["required_contract_hash"] == ids["mapping"]
                assert ref["type_hash"] == ids["type"] and ref["layout_hash"] == ids["layout"]
    return checks


def author(client):
    defs = rows("points")
    base = apply(client, create(client, "points"), "layout", defs)
    ids = base["identities"]
    binding = dict(op="bind_structure", name="points.Range", structure=ids["range"],
                   expected_structure=None, **TARGET)
    provider = function(ids, "points", "update", UPDATE)
    make = "{ Record_PIN { low: x, high: x, tag: t } }"
    ws = apply(client, base, "functions", [binding] + provider + function(ids, "points", "make", make))
    target = ws["identities"]["update"]
    ws = apply(client, ws, "caller", function(ids, "points", "direct", CALL))
    direct = ws["identities"]["direct"]
    verify(client, ws, direct, target, ids)
    first = publish(client, ws)
    pin = dict(op="put_import", type="native_package", library="points", version=first["version_hash"])
    required = dict(provider[1], public_contract=local("mapping"))
    consumer = create(client, "consumer")
    apply(client, consumer, "stale", defs + [dict(pin, version="f"*64), required], succeeds=False)
    apply(client, consumer, "weaker", defs + [pin, dict(required, public_contract=local("plain"))], succeeds=False)
    apply(client, consumer, "layout", defs[:4] + defs[5:] + [pin, required], succeeds=False)
    base = apply(client, consumer, "retain", defs + [pin, required])
    ws = apply(client, base, "wrap", function(ids, "consumer", "wrap", CALL) +
               function(ids, "consumer", "make", make))
    caller = ws["identities"]["wrap"]
    verify(client, ws, caller, target, ids)
    gate = client.call("verify_workspace", scope(ws))["dependency_upgrade"]["checks"]
    assert any(c.get("refinement_proof") == "identical_record_result_contract"
               and c["obligation"] == "dependency_compatibility" for c in gate), gate
    second = publish(client, ws)
    return [(first,"direct",direct),(second,"wrap",caller)], target, ids


def eligible(client, ws, ids):
    params = [exact({"struct_impl_hash":ids["range"]}), exact("U64"), exact("U8"), exact("U64")]
    matches = query(client, scope(ws), params, runtime_profile="auto")["matches"]
    return {r["impl_hash"] for r in matches}


def reject(client, name, body, call, provider_fails):
    base = apply(client, create(client, name), "layout", rows(name))
    ids = base["identities"]
    ws = apply(client, base, "provider", function(ids, name, "update", body))
    target = ws["identities"]["update"]
    ws = apply(client, ws, "caller", function(ids, name, "direct", call.replace("points", name)))
    caller = ws["identities"]["direct"]
    verify(client, ws, caller, target, ids, target if provider_fails else caller)
    assert caller not in eligible(client, ws, ids)
    client.call("commit_workspace", scope(ws), succeeds=False)


def controls(client):
    for name in ("linear", "overflow", "malformed", "nested", "requiresclause"):
        defs = rows(name)
        if name == "linear":
            defs[2]["copy_policy"] = "forbidden"
        if name == "overflow":
            defs[-1]["rules"][0]["predicate"] = CLAIM.replace("x + (y / 0)", "x + (x / 18446744073709551615)")
        if name == "malformed":
            defs[-1]["rules"][0]["predicate"] = "record_result(a = x)" + CLAIM.removeprefix("record_result")
        if name == "nested":
            defs[-1]["rules"][0]["predicate"] = CLAIM.replace("low =", "left.low =")
        if name == "requiresclause":
            defs[-1]["rules"].append(dict(kind="requires", predicate="x == y"))
        base = apply(client, create(client, name), "layout", defs)
        ids = base["identities"]
        if name == "requiresclause":
            error = apply(client, base, "update", function(ids, name, "update", UPDATE), succeeds=False)
            assert "record_result" in error["message"], error
            continue
        ws = apply(client, base, "update", function(ids, name, "update", UPDATE))
        if name == "linear":
            failure = apply(client, ws, "copy", function(ids, name, "direct", CALL.replace("points",name)), succeeds=False)
            assert "copyable" in failure["message"], failure
            continue
        if name == "overflow":
            outcome = client.call("verify_workspace", scope(ws))
            assert not outcome["report"]["ok"]
            checks = outcome["report"]["report"]["record_result_checks"]
            assert checks and all(r["status"] == "REJECTED" and r["arguments"]["x"] == 2**64 - 1
                                  and r["expected"]["low"] == str(2**64) for r in checks)
        else:
            error = client.call("verify_workspace", scope(ws), succeeds=False)
            assert "record_result" in error["message"], error
        client.call("commit_workspace", scope(ws), succeeds=False)


def replay(client, work, packages, target, ids):
    controls(client)
    reject(client, "broken", UPDATE.replace("low = x", "low = y").replace("high = x", "high = y"), CALL, True)
    reject(client, "swapped", UPDATE, CALL.replace("x, p, t, y", "y, p, t, x"), False)
    for pub, name, caller in packages:
        owner = pub["package_name"]
        restored = client.call("import_package", dict(path=str(work / owner / "checkout" / owner)))
        assert restored["version_hash"] == pub["version_hash"]
        raw = client.call("inspect_spg", dict(package_name=owner, mode="raw", include_record_graph=True))
        ws = client.call("open_workspace", dict(package_name=owner))
        checks = verify(client, ws, caller, target, ids)
        assert checks == verify(client, ws, caller, target, ids)
        assert caller in eligible(client, ws, ids), owner
        row = raw["tables"]["functions"][caller]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert caller == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"], provided_contract_hash=ids["mapping"], **TARGET))
        edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
                 if e["source"]["key"] == caller}
        assert {("ProvidedContract", ids["mapping"]), ("RequiredContract", ids["mapping"]),
                ("StructureType", ids["type"]), ("Structure",ids["range"])} <= edges
        assert (("Callee", target) if owner == "points" else ("Import","points:native_package")) in edges
        assert "x" in row["canonicalBody"] and "p" in row["canonicalBody"]
        print(owner, pub["version_hash"], caller, row["bodyHash"], ids["mapping"], flush=True)
        ws = apply(client, ws, "again", function(ids, owner, name, row["canonicalBody"])[:1])
        assert ws["identities"][name] == caller
        for key, source in [("width", CALL.replace("x, p, t", "t, p, x")),
                            ("alias", CALL.replace("t, y", "t, x")),
                            ("loan", CALL.replace(", p,", ", &p,"))]:
            apply(client, ws, key, function(ids, owner, key, source), succeeds=False)
        for level in (0, 3):
            built = client.call("build_package", dict(package_name=owner, target="linux-x86_64", optimize=bool(level)))
            make, call = (built["exports"][owner+"."+key] for key in ["make",name])
            run_native_witness(work, built, level, owner, f"""
fn main() {{
    for x in [0, 1, 127, 1u64 << 63, u64::MAX] {{
        for t in [0, 17, u8::MAX] {{
            let p = llmlang_native::{make}(42, 9);
            let q = llmlang_native::{call}(p, !x, x, t);
            assert_eq!((q.low, q.high, q.tag), (x, x, t));
            assert_eq!((p.low, p.high, p.tag), (42, 42, 9));
        }}
    }}
}}""")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        server = Path(sys.argv[1]).resolve()
        with session(server, work / "author") as client:
            packages, target, ids = author(client)
            for package, *_ in packages:
                clean_git_package(work / package["package_name"], package)
        for store in ("file", "sqlite"):
            with session(server, work / store, store) as client:
                replay(client, work, packages, target, ids)

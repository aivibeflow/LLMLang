"""Closed lane contracts use the ordinary sequence verifier, without ISA premises."""
from pathlib import Path
from tempfile import TemporaryDirectory
from libm_guarded_float_e2e import operations, rows
from unified_cycle_e2e import publish, scope
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply


def lane_ops():
    forms = {"store": "destination, value", "load": "source", "splat": "value",
             "shuffle": "value, control", "shufps": "a, b, control"}
    names = {i["interfaceHash"]: i["name"] for i in rows("interfaces")}
    selected = {b["implHash"]: names[b["interfaceHash"]].split("_")[1]
                for b in rows("bindings") if names[b["interfaceHash"]].startswith("libm.simd_")
                and names[b["interfaceHash"]].split("_")[1] in forms}
    assert len(selected) == 11
    ops, _, _ = operations(set(selected))
    by_id = {o["id"]: o for o in ops if "id" in o}
    from unified_guarded_float_e2e import active_lane_casts
    functions_by_id = {op["id"]: op for op in ops if op["op"] == "put_function"}
    active_lane_casts({key: functions_by_id["f" + key[:16]] for key in selected})
    contracts = [{"op": "put_contract", "id": op, "rules": [
        {"kind": "ensures", "predicate": f"simd_{op}_lanes({args})"}]} for op, args in forms.items()]
    chosen = []
    for key, op in selected.items():
        fid = "f" + key[:16]
        function = {**by_id[fid], "provided_contract": {"local": op}}
        binding, = [o for o in ops if o["op"] == "bind" and o["implementation"]["local"] == fid]
        interface = {**by_id[binding["interface"]["local"]], "signature": function["signature"],
                     "public_contract": {"local": op}}
        chosen.extend([function, interface, binding])
    return contracts, chosen


def check_lanes(report):
    checks = report["sequence_checks"]
    assert all(c["status"] == "VERIFIED" for c in checks)
    assert len({c["implementation_hash"] for c in checks if c["kind"] == "body_conformance"}) == 11
    print(report["status"], len(checks), "lane checks")


def exercise(binary):
    contracts, chosen = lane_ops()
    with TemporaryDirectory() as temp, session(Path(binary).resolve(), Path(temp)) as client:
        ws = create(client, "libm")
        store = next(o for o in chosen if o.get("provided_contract") == {"local": "store"})
        bad = {"op": "put_contract", "id": "store", "rules": [
            {"kind": "ensures", "predicate": "simd_store_lanes(value, destination)"}]}
        failure = apply(client, ws, "wrongorder", [bad, store], succeeds=False)
        assert "store lane contract" in failure["message"], failure
        apply(client, ws, "wrongproperty", [*contracts, {**store,"provided_contract":{"local":"load"}}], succeeds=False)
        apply(client, ws, "wrongdestination", [*contracts, {**store,"canonical_body":
              "{ *value = vector_to_array(destination); }"}], succeeds=False)
        edited = apply(client, ws, "lanes", contracts + chosen)
        result = client.call("verify_workspace", scope(edited))["report"]
        report = result["report"]
        check_lanes(report)
        assert result["ok"] and report["status"] == "VERIFIED"
        assert not report["primitive_boundaries"] and not report["no_behavioral_obligations"]
        print("SIMD lanes", publish(client, edited)["version_hash"])
        client.call("build_package", {"package_name": "libm", "target": "linux-x86_64"})


if __name__ == "__main__":
    import sys
    exercise(sys.argv[1])

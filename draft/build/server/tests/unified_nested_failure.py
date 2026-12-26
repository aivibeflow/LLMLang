"""Observe nested Result propagation across two distinct initialization prefixes."""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_nested_cleanup import (TARGET, apply, capture_compiler, create, declaration, field,
                                    public_function, reset, run_native_witness, scope, session, traced)


def function(ids, name, parameters, result, source):
    signature = '(' + parameters + ') -> {"result":[{"struct_impl_hash":"' + ids[result] + '"},"I32"]}'
    ops = public_function("nested", name, signature, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def exercise(server, work):
    values = {"part": 1, "branch": 2, "prior": 3, "whole": 4}
    order = ["whole", "prior", "branch", "part"]
    declarations = [{"op": "put_contract", "id": "plain", "rules": []}]
    for key, parents in [("part", []), ("branch", [("first", "part")]),
                         ("prior", []), ("whole", [("before", "prior"), ("base", "branch")])]:
        rows = declaration("nested", key, field(key), parents)
        rows[0]["rules"][0]["predicate"]["operator"] = "gt"
        rows[1]["cleanup"] = "release"
        declarations.extend(rows)
    with session(server, work / "author") as client:
        base = apply(client, create(client, "nested"), "classes", declarations)
        ids = base["identities"]
        drops = apply(client, base, "release", [op for k, v in values.items()
                                               for op in reset(k, ids, v + 10)])
        providers = {key: drops["identities"][key + "release"] for key in order}
        inner = f"""{{
            let early = Record_{ids['part']} {{ part_value: 1i64 }};
            if fail {{ return Err(17i32); }}
            Ok(Record_{ids['branch']} {{ first: early, branch_value: 2i64 }})
        }}"""
        ready = apply(client, drops, "factory", function(ids, "start", "fail: Bool", "branch", inner))
        factory_pin = ready["identities"]["start"]
        outer = f"""{{
            let prior = Record_{ids['prior']} {{ prior_value: 3i64 }};
            let second = nested::start(inner)?;
            if fail {{ return Err(11i32); }}
            Ok(Record_{ids['whole']} {{ before: prior, base: second, whole_value: 4i64 }})
        }}"""

        def make(body):
            return function(ids, "make", "inner: Bool, fail: Bool", "whole", body)

        for i, bad in enumerate(["nested::start(fail)?", "nested::start(inner)", "nested::start()?",
                                 "nested::start(inner, fail)?", "nested::missing(inner)?"]):
            apply(client, ready, "invalid" + str(i), make(outer.replace("nested::start(inner)?", bad)), succeeds=False)
        apply(client, ready, "order", make(outer.replace("before: prior, base: second",
                                                        "before: second, base: prior")), succeeds=False)
        draft = apply(client, ready, "checked", make(outer))
        report = client.call("verify_workspace", scope(draft))["report"]
        assert report["ok"], report
        rows = [r for r in report["report"]["state_construction_checks"]
                if r["implementation_hash"] == draft["identities"]["make"]]
        assert len(rows) == 4
        for row in rows:
            failure = row["partial_initialization"]
            assert [s["callee_impl_hash"] for s in failure["cleanup_sequence"]] == [
                providers[k] for k in ["branch", "part", "prior"]]
            nested = failure["nested_failure"]
            assert nested["error"] == 17 and nested["initialized"] == ["before"]
            assert nested["inner_initialized"] == ["first"]
            assert [s["component_path"] for s in nested["cleanup_sequence"]] == [["base", "first"], ["before"]]
            assert row["initializer_call"]["callee_impl_hash"] == factory_pin
        package = client.call("commit_workspace", scope(draft))
        edited = client.call("open_workspace", {"package_name": "nested"})
        changed = function(ids, "start", "fail: Bool", "branch", inner.replace("17i32", "18i32"))
        changed[2]["expected_implementation"] = factory_pin
        apply(client, edited, "stale", changed, succeeds=False)

    rustc = os.environ.get("RUSTC", "rustc")
    with patch.dict(os.environ, {"RUSTC": capture_compiler(work, rustc)}), session(server, work / "cold", "sqlite") as client:
        assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
        for level in [0, 3]:
            built = client.call("build_package", {"package_name": "nested", "target": "linux-x86_64", "optimize": bool(level)})
            for instrument in [False, True]:
                def check(keys):
                    items = ",".join('("start",0,0)' if k == "start" else f'("{k}",{values[k]},{values[k]+10})'
                                     for k in keys)
                    return f"assert_eq!(llmlang_native::events(),vec![{items}]);" if instrument else ""
                make = "llmlang_native::" + built["exports"]["nested.make"]
                program = f"""fn main() {{
                    for outer in [false,true] {{
                        assert!(matches!({make}(true,outer),Err(17)));
                        {check(["start","part","prior"])}
                    }}
                    assert!(matches!({make}(false,true),Err(11)));
                    {check(["start","branch","part","prior"])}
                    let obj = {make}(false,false).unwrap();
                    assert_eq!((obj.before.prior_value,obj.base.first.part_value,obj.base.branch_value,obj.whole_value),(3,1,2,4));
                    {check(["start"])}
                    drop(obj);
                    {check(order)}
                }}"""
                artifact = traced(work, level, rustc, providers, factory_pin) if instrument else built
                run_native_witness(work, artifact, level, "prefix" + str(instrument), program)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))

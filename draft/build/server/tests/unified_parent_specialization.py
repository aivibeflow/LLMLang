"""An abstract move and two explicit, separately proved nominal instantiations."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_parameter_discovery import exact, query
from unified_size_spelling_e2e import digest
from unified_nested_failure import function
from unified_nested_cleanup import (TARGET, apply, create, declaration, field, public_function,
                                    run_native_witness, scope, session)


def provider(ids, signature="<T>(item: T) -> T", source="{ item }"):
    ops = public_function("nested", "forward", signature, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def caller(ids, root, arg, expr, types=None):
    tag = "Record_" + ids[arg]
    arguments = "::<" + tag + ">" if types is None else types
    body = f"""{{
        let base = nested::forward{arguments}({expr});
        if fail {{ return Err(1i32); }}
        Ok(Record_{ids[root]} {{ parent: base, {field(root)}: 3i64 }})
    }}"""
    return function(ids, "make" + root, "fail: Bool", root, body)


def discover(client, selection, ids, functions):
    # These two explicit type arguments are proof contexts for forward.
    # Only the two concrete callers have independently callable signatures.
    for arg in ("part", "branch"):
        assert query(client, selection, [exact({"struct_impl_hash": ids[arg]})]) == {"matches": []}
    rows = query(client, selection, [exact("Bool", "value")])["matches"]
    assert len(rows) == 4
    assert {row["impl_hash"] for row in rows} == {functions["makebranch"], functions["makewhole"]}
    for row in rows:
        key = "makebranch" if row["impl_hash"] == functions["makebranch"] else "makewhole"
        assert row["contract_hash"] == ids["plain"]
        assert row["function_signature_content"].startswith("(fail: Bool) ->")
        if "interface_name" in row:
            assert row["interface_name"] == "nested." + key
            assert row["interface_hash"] == functions[key + "_api"]
    return rows


def exercise(server, work):
    with session(server, work / "author") as client:
        initial = create(client, "nested")
        classes = [{"op": "put_contract", "id": "plain", "rules": []}]
        for key, parent in [("part", None), ("branch", "part"), ("whole", "branch")]:
            classes.extend(declaration("nested", key, field(key), [("parent", parent)] if parent else []))
        apply(client, initial, "template", [classes[0], classes[1], dict(classes[2], type_parameters=["T"])], succeeds=False)
        base = apply(client, initial, "classes", classes)
        ids = base["identities"]
        for n, signature in enumerate(["<T, U>(item: T) -> U", "<T>(item: T) -> I64", "<T>(item: U) -> T"]):
            apply(client, base, "wrong" + str(n), provider(ids, signature), succeeds=False)
        apply(client, base, "add", provider(ids, source="{ item + item }"), succeeds=False)
        stronger = provider(ids)
        stronger[0]["provided_contract"] = local("strict")
        strict = {"op": "put_contract", "id": "strict", "rules": [{"kind": "ensures", "predicate": "result == 0"}]}
        refusal = apply(client, base, "refinement", [strict, *stronger], succeeds=False)
        assert "empty contract" in refusal["message"], refusal
        ready = apply(client, base, "provider", provider(ids))
        pin = ready["identities"]["forward"]
        part = f"Record_{ids['part']} {{ part_value: 1i64 }}"
        branch = f"Record_{ids['branch']} {{ parent: {part}, branch_value: 2i64 }}"
        for n, args in enumerate(["", "::<_>", "::<>", "::<T>", "::<I64>", "::<Record_" + ids["branch"] + ">",
                                  f"::<Record_{ids['part']},Record_{ids['part']}>", "::<Record_" + "0"*64 + ">"]):
            apply(client, ready, "bad" + str(n), caller(ids, "branch", "part", part, args), succeeds=False)
        apply(client, ready, "wrongparent", caller(ids, "whole", "part", part), succeeds=False)
        draft = apply(client, ready, "typed", caller(ids, "branch", "part", part)
                      + caller(ids, "whole", "branch", branch))
        verified = client.call("verify_workspace", scope(draft))
        assert verified["report"]["ok"], verified
        tables = client.call("inspect_spg", {"workspace_id": draft["workspace_id"]})["tables"]
        abstract = tables["functions"][pin]
        expected = {"encoding_version": 1, "body": {"kind": "parametric_move",
                                                      "type_parameter": 0, "moved_value": 0}}
        assert abstract["semanticBody"] == expected
        assert abstract["bodyHash"] == digest("llmlang-semantic-ast/v1", expected)
        edges = [row for row in tables["verification_obligations"].values() if row.get("calleeImplHash") == pin]
        assert len(edges) == 2 and len({e["verificationContextHash"] for e in edges}) == 2, edges
        checks = verified["report"]["report"]["state_construction_checks"]
        for root, arg, count in [("branch", "part", 2), ("whole", "branch", 3)]:
            fn = tables["functions"][draft["identities"]["make" + root]]
            assert f"nested::forward::<Record_{ids[arg]}>" in fn["canonicalBody"]
            assert fn["bodyHash"] == digest("llmlang-semantic-ast/v1", fn["semanticBody"])
            init = fn["semanticBody"]["body"]["initializer"]["fallible"]["complete"]
            call = init["record"]["members"][0][1]["factory"]
            assert call["reference"] == {"impl_hash": pin, "required_contract_hash": ids["plain"]}
            assert call["type_hash"] == ids[arg + "type"]
            assert call["moved_argument"]["record"]["struct_impl_hash"] == ids[arg]
            rows = [r for r in checks if r["implementation_hash"] == draft["identities"]["make" + root]]
            assert len(rows) == count
            assert all(r["initializer_call"]["type_arguments"] == [ids[arg + "type"]] for r in rows)
        discover(client, scope(draft), ids, draft["identities"])
        assert client.call("inspect_spg", {"workspace_id": draft["workspace_id"]})["tables"] == tables
        package = client.call("commit_workspace", scope(draft))
        expected = discover(client, {"package_name": "nested"}, ids, draft["identities"])
        edited = client.call("open_workspace", {"package_name": "nested"})
        bad = caller(ids, "whole", "branch", branch.replace("1i64", "-1i64"))
        bad[2]["expected_implementation"] = draft["identities"]["makewhole"]
        broken = apply(client, edited, "invariant", bad)
        report = client.call("verify_workspace", scope(broken))["report"]
        assert not report["ok"] and any(r["status"] == "REJECTED" and r["component_path"] == ["parent", "parent"]
                                       for r in report["report"]["state_construction_checks"]), report
        client.call("commit_workspace", scope(broken), succeeds=False)
    for store in ("file", "sqlite"):
        with session(server, work / store, store) as client:
            assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
            assert discover(client, {"package_name": "nested"}, ids, draft["identities"]) == expected
            for level in [0, 3]:
                built = client.call("build_package", {"package_name": "nested", "target": "linux-x86_64", "optimize": bool(level)})
                assert "nested.forward" not in built["exports"], built["exports"]
                make = "llmlang_native::" + built["exports"]["nested.makewhole"]
                short = "llmlang_native::" + built["exports"]["nested.makebranch"]
                program = f"""fn main() {{
                    assert!(matches!({make}(true),Err(1)));
                    assert!(matches!({short}(true),Err(1)));
                    let value = {make}(false).unwrap();
                    assert_eq!((value.parent.parent.part_value,value.parent.branch_value,value.whole_value),(1,2,3));
                    assert_eq!({short}(false).unwrap().parent.part_value,1);
                }}"""
                run_native_witness(work, built, level, store + "_generic", program)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))

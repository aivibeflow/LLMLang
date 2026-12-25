"""Check unified declaration selection, parent paths, and ordinary mutation calls."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_invariant_constructor import (
    ABI, TARGET, apply, create, public_function, run_native_witness, session,
)
from state_composition_target import invariant


def declaration(owner, key, member, parents=()):
    name = owner + "." + key.title()
    return [
        invariant(key + "rules", [member], "ge"),
        {"op": "put_structure", "id": key, "name": name,
         "parents": [{"name": alias, "struct_impl_hash": local(parent)} for alias, parent in parents],
         "fields": [{"name": member, "type": "I64"}], "copy_policy": "forbidden",
         "contract_hash": local(key + "rules")},
        {"op": "put_structure_layout", "id": key + "layout", "target_abi_profile": ABI,
         "structure": local(key), "fields": [
             {"name": alias, "options": [{"layout_hash": local(parent + "layout")}]}
             for alias, parent in parents]},
        {"op": "put_structure_type", "id": key + "type", "layout": local(key + "layout")},
        {"op": "bind_structure", "name": name, "structure": local(key), "expected_structure": None, **TARGET},
    ]


def setup(client, name):
    return apply(client, create(client, name), "select", [
        {"op": "put_contract", "id": "plain", "rules": []},
        *declaration(name, "part", "amount"),
        *declaration(name, "pair", "total", [("left", "part"), ("right", "part")]),
    ])


def factory(name, ids, left=2, right=3, total=5, reverse=False):
    fields = [f"{side}: Record_{ids['part']} {{ amount: {value}i64 }}"
              for side, value in [("left", left), ("right", right)]]
    if reverse:
        fields.reverse()
    fields.append(f"total: {total}i64")
    source = "{ Record_" + ids["pair"] + " { " + ", ".join(fields) + " } }"
    ops = public_function(name, "make", f"() -> Structure<{name}.Pair>", source)
    ops[1]["signature"] = '() -> {"struct_impl_hash":"' + ids["pair"] + '"}'
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def parent_updates(client, work):
    for name, value, failure_path in [("update", 4, None), ("rootfail", 9, []), ("partfail", -1, ["left"])]:
        parent = declaration(name, "part", "amount")
        child = declaration(name, "pair", "total", [("left", "part"), ("right", "part")])
        for definition in (parent, child):
            definition[1]["copy_policy"] = "copyable"
        root = invariant("pairrules", ["left", "amount"], "le")
        root["rules"][0]["predicate"]["right"]["value"] = 5
        child[0] = root
        base = apply(client, create(client, name), "base", [
            {"op": "put_contract", "id": "plain", "rules": []}, *parent, *child])
        ids = base["identities"]
        borrow = '{"borrow":"exclusive","type":{"struct_impl_hash":"' + ids["pair"] + '"}}'
        signature = f'(p: {borrow}) -> Unit'

        def update(path):
            ops = public_function(name, "set", signature, f"{{ p.{path} = {value}i64; }}")
            ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
            ops[0].update(TARGET)
            ops[2].update(TARGET)
            return ops

        for bad in ["amount", "other.amount", "left.total"]:
            apply(client, base, "missing" + bad, update(bad), succeeds=False)
        draft = apply(client, base, "write", factory(name, ids) + update("left.amount"))
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"] == (failure_path is None), report
        checks = report["report"]["report"]["state_mutation_checks"]
        assert len(checks) == 2 and {tuple(c["component_path"]) for c in checks} == {(), ("left",)}, checks
        assert all(c["root_type_hash"] == ids["pairtype"] and c["write"] == ["left", "amount"] for c in checks)
        if failure_path is not None:
            assert [c["component_path"] for c in checks if c["status"] == "REJECTED"] == [failure_path], checks
            assert client.call("commit_workspace", scope(draft), succeeds=False)["code"] == "VerificationFailed"
            continue
        client.call("commit_workspace", scope(draft))
        for level in [0, 3]:
            built = client.call("build_package", {"package_name": name, "target": "linux-x86_64", "optimize": bool(level)})
            make, setter = (built["exports"][name + "." + n] for n in ("make", "set"))
            run_native_witness(work, built, level, "changed", f"""
fn main() {{
    let mut p = llmlang_native::{make}();
    llmlang_native::{setter}(&mut p);
    assert_eq!((p.left.amount, p.right.amount, p.total), (4, 3, 5));
}}""")


def exercise(server, work):
    with session(server, work / "author") as client:
        base = setup(client, "pairs")
        ids = base["identities"]
        unbind = {"op": "unbind_structure", "name": "pairs.Pair", "expected_structure": "f"*64, **TARGET}
        stale = apply(client, base, "stale", [unbind], succeeds=False)
        assert stale["code"] == "Conflict" and ids["pair"] in stale["message"], stale
        cleared = apply(client, base, "clear", [dict(unbind, expected_structure=ids["pair"])])
        apply(client, cleared, "no-pair", factory("pairs", ids), succeeds=False)
        restored = apply(client, cleared, "reselect", [
            {"op": "bind_structure", "structure": ids["pair"], "name": "pairs.Pair",
             "expected_structure": None, **TARGET}])
        wrong = apply(client, restored, "reverse", factory("pairs", ids, reverse=True), succeeds=False)
        assert "declaration order" in wrong["message"], wrong
        draft = apply(client, restored, "construct", factory("pairs", ids))
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"], report
        checks = report["report"]["report"]["state_construction_checks"]
        assert {tuple(c["component_path"]) for c in checks} == {(), ("left",), ("right",)}, checks
        for c in checks:
            key = "part" if c["component_path"] else "pair"
            assert c["type_hash"] == ids[key + "type"] and c["layout_hash"] == ids[key + "layout"]
            assert c["root_type_hash"] == ids["pairtype"] and c["status"] == "VERIFIED"
        package = client.call("commit_workspace", scope(draft))
        for member, path in [("left", ["left"]), ("right", ["right"]), ("total", [])]:
            name = "bad" + member
            base = setup(client, name)
            bad = apply(client, base, "invalid", factory(name, base["identities"], **{member: -1}))
            rejected = client.call("verify_workspace", scope(bad))
            assert not rejected["report"]["ok"], rejected
            failures = [c for c in rejected["report"]["report"]["state_construction_checks"] if c["status"] != "VERIFIED"]
            assert len(failures) == 1 and failures[0]["component_path"] == path, failures
            assert client.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"
        edited = client.call("open_workspace", {"package_name": "pairs"})
        alternate = declaration("pairs", "part", "amount")
        alternate[1]["copy_policy"] = "copyable"
        alternate[-1]["expected_structure"] = ids["part"]
        blocked = apply(client, edited, "stale-parent", alternate, succeeds=False)
        assert "stale parent declaration or layout" in blocked["message"], blocked
        missing = declaration("missing", "part", "amount")
        failure = apply(client, create(client, "missing"), "no-type", missing[:3] + missing[4:], succeeds=False)
        assert "one exact registered layout" in failure["message"], failure
        ambiguous = declaration("ambiguous", "part", "amount")
        ambiguous[1].pop("contract_hash")
        ambiguous[1]["fields"][0]["type"] = "U16"
        other = dict(ambiguous[2], id="otherlayout",
                     fields=[{"name": "amount", "options": [{"byte_order": "be"}]}])
        failure = apply(client, create(client, "ambiguous"), "two-types", [
            *ambiguous[:4], other, dict(ambiguous[3], id="other", layout=local("otherlayout")),
            ambiguous[-1],
        ], succeeds=False)
        assert "one exact registered layout" in failure["message"], failure
        parent_updates(client, work)
    for backend in ["file", "sqlite"]:
        with session(server, work / backend, backend) as client:
            assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
            tables = client.call("inspect_spg", {"package_name": "pairs", "mode": "raw"})["tables"]
            assert {row["typeHash"] for row in tables["structure_bindings"].values()} == {ids["pairtype"], ids["parttype"]}
            for level in [0, 3]:
                built = client.call("build_package", {"package_name": "pairs", "target": "linux-x86_64", "optimize": bool(level)})
                make = built["exports"]["pairs.make"]
                run_native_witness(work, built, level, "pairs", f"""
fn main() {{
    let p = llmlang_native::{make}();
    assert_eq!((p.left.amount, p.right.amount, p.total), (2, 3, 5));
    assert_eq!(std::mem::size_of_val(&p), 24);
    assert_eq!(&p.right as *const _ as usize - &p.left as *const _ as usize, 8);
    assert_eq!(&p.total as *const _ as usize - &p.left as *const _ as usize, 16);
}}""")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))

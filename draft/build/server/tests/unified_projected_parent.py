"""Prove projected loans over repeated, separately initialized parent occurrences."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_parent_record import (TARGET, apply, create, declaration, factory, invariant,
                                   public_function, run_native_witness, scope, session)


def pair(name, conflict=False):
    part = declaration(name, "part", "amount")
    root = declaration(name, "pair", "total", [("left", "part"), ("right", "part")])
    part[1]["copy_policy"] = root[1]["copy_policy"] = "copyable"
    rule = invariant("pairrules", ["left", "amount"], "lt" if conflict else "le")
    field = {"op": "field", "role": "self", "path": ["right", "amount"], "state": "current"}
    rule["state_signature"]["roles"][0]["shape"]["fields"].append({"path": field["path"], "type": "I64"})
    pred = rule["rules"][0]["predicate"]
    if conflict:
        pred["left"] = {"op": "binary", "operator": "add", "left": pred["left"], "right": field}
    else:
        pred["right"] = field
    root[0] = rule
    return [{"op": "put_contract", "id": "plain", "rules": []}, *part, *root]


def update(name, ids, method, body, leaf=False):
    def ref(k):
        return '{"borrow":"exclusive","type":{"struct_impl_hash":"' + ids[k] + '"}}'
    signature = f'(a: {ref("part")}, b: {ref("part")}) -> Unit' if leaf else f'(p: {ref("pair")}) -> Unit'
    ops = public_function(name, method, signature, body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def package_parent(client):
    rows = pair("owners")
    base = apply(client, create(client, "owners"), "owner", rows)
    ids = base["identities"]
    setter = update("owners", ids, "set", "{ p.left.amount = 7i64; p.right.amount = 9i64; }")
    provider = apply(client, base, "set", factory("owners", ids) + setter)
    publication = client.call("commit_workspace", scope(provider))
    slot = {"op": "put_import", "type": "native_package", "library": "owners",
            "version": publication["version_hash"]}
    declarations = [op for op in rows if op["op"] != "bind_structure"]
    consumer = create(client, "relay")
    require = dict(setter[1], public_contract=local("plain"))
    wrong = [dict(op, copy_policy="forbidden") if op.get("id") == "part" else op for op in declarations]
    apply(client, consumer, "wrongparent", wrong + [slot, require], succeeds=False)
    retained = apply(client, consumer, "require", declarations + [slot, require])
    make = factory("relay", ids)
    make[0]["signature"] = make[1]["signature"]
    caller = update("relay", ids, "forward", "{ owners::set(&mut *p) }")
    draft = apply(client, retained, "call", make + caller)
    report = client.call("verify_workspace", scope(draft))
    assert report["report"]["ok"], report
    checks = report["report"]["report"]["state_mutation_checks"]
    selected = [c for c in checks if c["implementation_hash"] == draft["identities"]["forward"]]
    assert {tuple(c["component_path"]) for c in selected} == {(), ("left",), ("right",)}
    assert all(c["callee_impl_hash"] == provider["identities"]["set"] and
               c["root_type_hash"] == ids["pairtype"] for c in selected)
    return publication, client.call("commit_workspace", scope(draft))


def exercise(server, work):
    with session(server, work / "author") as client:
        base = apply(client, create(client, "pairs"), "base", pair("pairs"))
        ids = base["identities"]
        leaf = update("pairs", ids, "set", "{ a.amount = 7i64; b.amount = 9i64; }", True)
        provider = apply(client, base, "provider", factory("pairs", ids) + leaf)
        def call(a, b):
            return update("pairs", ids, "relay", f"{{ return pairs::set(&mut {a}, &mut {b}); }}")
        for i, (a, b) in enumerate([("p.left", "p.left"), ("*p", "p.left"), ("p.left", "p.left.amount"), ("p.other", "p.right")]):
            failed = apply(client, provider, "alias" + str(i), call(a, b), succeeds=False)
            assert ("overlapping" if i < 3 else "unknown explicit") in failed["message"], failed
        draft = apply(client, provider, "valid", call("p.left", "p.right"))
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"], report
        checks = report["report"]["report"]["state_mutation_checks"]
        rows = [r for r in checks if r["implementation_hash"] == draft["identities"]["relay"]]
        assert len(rows) == 3 and all(r["argument_paths"] == [["left"], ["right"]] for r in rows), rows
        published = client.call("commit_workspace", scope(draft))
        changed = client.call("open_workspace", {"package_name": "pairs"})
        ops = call("p.right", "p.left")
        ops[2]["expected_implementation"] = draft["identities"]["relay"]
        bad = apply(client, changed, "reverse", ops)
        report = client.call("verify_workspace", scope(bad))
        assert not report["report"]["ok"], report
        rejected = [r for r in report["report"]["report"]["state_mutation_checks"] if r["status"] == "REJECTED"]
        assert len(rejected) == 1 and rejected[0]["component_path"] == [], rejected
        assert client.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"
        impossible = apply(client, create(client, "conflict"), "base", pair("conflict", True))
        impossible = apply(client, impossible, "make", factory("conflict", impossible["identities"]))
        report = client.call("verify_workspace", scope(impossible))
        assert not report["report"]["ok"], report
        [conflict] = report["report"]["report"]["state_composition_checks"]
        assert conflict["status"] == "REJECTED"
        assert {tuple(c["component_path"]) for c in conflict["conflicts"]} == {(), ("left",), ("right",)}
        assert client.call("commit_workspace", scope(impossible), succeeds=False)["code"] == "VerificationFailed"
        external = package_parent(client)
    with session(server, work / "cold", "file") as client:
        client.call("import_package", {"path": published["package_path"]})
        for package in external:
            assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
        for owner, method in [("pairs", "relay"), ("relay", "forward")]:
            for level in [0, 3]:
                built = client.call("build_package", {"package_name": owner, "target": "linux-x86_64", "optimize": bool(level)})
                make, relay = (built["exports"][owner + "." + n] for n in ("make", method))
                run_native_witness(work, built, level, "project", f"""
fn main() {{
    let mut p = llmlang_native::{make}();
    llmlang_native::{relay}(&mut p);
    assert_eq!((p.left.amount,p.right.amount,p.total),(7,9,5));
}}""")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))

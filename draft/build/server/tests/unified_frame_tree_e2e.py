"""One complete hosted capture, with a repeated leaf in different subtrees."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, read_object
import unified_frame_owner_e2e as flat

ORDER = [("part", []), ("branch", ["base"]), ("leaf", ["base", "first"]),
         ("leaf", ["left"]), ("leaf", ["right"])]


def adapt(release, key):
    if key != "part":
        release[0]["canonical_body"] = release[0]["canonical_body"].replace("self.amount", f"self.{key}_amount")


def controls(c, w, ids, sig):
    for name, expr in (("partial", "owner.left"), ("alias", "&owner"), ("sibling", "owner.right")):
        bad = flat.definition(flat.NAME, name, sig, flat.RUN.replace("hold(owner)", f"hold({expr})"))[0]
        error = flat.apply(c, w, name, [dict(bad, provided_contract=ids["out"])], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error


def declarations():
    result = []
    for key, parents in (("leaf", []), ("branch", [("first", "leaf")]), ("part", [("base", "branch")])):
        items = flat.declaration(flat.NAME, key, "amount" if key == "part" else key+"_amount", parents)
        items[1]["cleanup"] = "release"
        if key == "part":
            for sibling in ("left", "right"):
                items[1]["fields"].append({"name": sibling, "type": {"struct_impl_hash": local("leaf")}})
                items[2]["fields"].append({"name": sibling, "options": [{"layout_hash": local("leaflayout")}]})
        result.extend(items)
    return result


def literal(i):
    return (f"Part {{ amount:{i}, base: Branch {{ branch_amount:{i*10+1}, first: Leaf {{ leaf_amount:{i*10+2} }} }}, "
            f"left: Leaf {{ leaf_amount:{i*10+3} }}, right: Leaf {{ leaf_amount:{i*10+4} }} }}")


def trace():
    events = []
    for i, case in enumerate(flat.CASES, 1):
        if case in ("run", "park"):
            events.append(f'("hold",{i})')
        for offset, (name, _) in enumerate(ORDER):
            events.append(f'("{name}release",{10*i+offset if offset else i})')
    return "assert_eq!(llmlang_native::events(), vec![" + ",".join(events) + "]);"


def check_edge(root, ids):
    for op, (key, path) in zip([root, *root["components"]], ORDER, strict=True):
        assert op["component_path"] == path
        assert op["struct_impl_hash"] == ids[key] and op["layout_hash"] == ids[key+"layout"]
        assert op["type_hash"] == ids[key+"type"] and op["invariant_contract"] == ids[key+"rules"]
        assert op["callee_impl_hash"] == ids[key+"release"] and op["interface_hash"] == ids[key+"release_api"]
        assert op["required_contract_hash"] == ids["public"] and op["provided_contract_hash"] == ids["strict"]


def repin(c, pub, ids, expected):
    old = ids["previous"] = ids["leafrelease"]
    ws = c.call("open_workspace", {"package_name": flat.NAME})
    uri = f"llmlang://workspace/{ws['workspace_id']}/object/functions/{old}"
    hashed = read_object(c, uri)["content_hash"]
    replacement, _, bind = flat.cleanup(flat.NAME, "leaf", ids, 42)
    adapt([replacement], "leaf")
    edit = flat.apply(c, ws, "replace", [
        dict(replacement, provided_contract=ids["strict"]),
        dict(bind, interface=ids["leafrelease_api"], expected_implementation=old),
        dict(op="remove_object", table="functions", identity=old, expected_hash=hashed)])
    ids["leafrelease"] = edit["identities"]["leafrelease"]
    assert ids["leafrelease"] != old
    updated = flat.verify(c, edit)["report"]["report"]
    checks = flat.evidence(updated, ids, sys.modules[__name__])
    assert checks != expected
    new = flat.publish(c, edit)
    assert new["version_hash"] != pub["version_hash"]
    rows = c.call("inspect_spg", {"package_name": flat.NAME, "mode": "raw"})["tables"]["functions"]
    assert ids["leafrelease"] in rows and old not in rows
    return new, checks


if __name__ == "__main__":
    with TemporaryDirectory() as path:
        results = [flat.exercise(Path(sys.argv[1]).resolve(), Path(path)/store, store, tree=sys.modules[__name__])
                   for store in ("file", "sqlite")]
        assert results[0] == results[1]

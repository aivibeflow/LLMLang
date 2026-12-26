"""Check a refined package callback whose two bindings import disjoint leaves."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys

from unified_callback_repin_e2e import (
    MAC, LINUX, PLAIN, POSITIVE, api, apply, bind, build, consumer, create, fn,
    inputs, local, opened, pin, publish, scope, session, verify,
)

from unified_parent_cleanup import cleanup, declaration

STRONG = dict(POSITIVE, rules=[dict(kind="ensures", predicate="result >= 2")])
SIG = api("vendor", "number")["signature"]


def leaf(c, slot, t, n):
    spec = dict(api("vendor", "number"), id=slot, name=slot + ".number")
    w = apply(c, create(c, slot), "leaf", STRONG, spec,
              fn("body", SIG, f"{{ return {n}i32; }}", local("positive"), **t),
              bind("", slot, "body", t))
    return publish(c, w), w["identities"]


def replace(c, slot, t, ids, n):
    w = apply(c, opened(c, slot), "replacement",
              fn("body", SIG, f"{{ return {n}i32; }}", ids["positive"], **t),
              dict(bind("", slot, "body", t), interface=ids[slot], expected_implementation=ids["body"]))
    return publish(c, w), w["identities"]["body"]


def vendor(c, lx, mac):
    parts = declaration("vendor", "part", "amount")
    parts[1]["cleanup"] = "release"
    parts[0]["rules"][0]["predicate"]["operator"] = "gt"
    specs = [PLAIN, STRONG, *parts, api("vendor", "number"), api("vendor", "pick")]
    for p in (lx, mac):
        slot = p["package_name"]
        specs.extend([pin(p), dict(api("vendor", "number"), id=slot, name=slot + ".number")])
    setup = apply(c, create(c, "vendor"), "providers", *specs)
    ids = setup["identities"]
    ops = [*cleanup("vendor", "part", ids, 4),
           fn("pick", api("vendor", "pick")["signature"], "{ return value; }", ids["plain"])]
    for t, p in ((LINUX, lx), (MAC, mac)):
        slot = p["package_name"]
        ops += [fn(t["os"], SIG, "{ return " + slot + "::number(value); }", ids["positive"], **t),
                dict(bind("vendor", "number", t["os"], t), interface=ids["vendornumber"]),
                dict(bind("vendor", "pick", "pick", t), interface=ids["vendorpick"])]
    w = apply(c, setup, "two", *ops)
    targets = verify(c, w)["publication_projection"]["build_closures"]["targets"]
    linux = targets["x86_64-linux"]
    assert linux["lifecycle_feature_requirements"] == ["lang.cleanup"]
    selected = linux["semantic_rows"]["vendor[candidate]"]
    for table, key in (("structures", "part"), ("structure_layouts", "partlayout"),
                       ("structure_types", "parttype"), ("contracts", "partrules")):
        assert ids[key] in selected[table]
    assert w["identities"]["partrelease"] in selected["functions"]
    apple = targets["aarch64-macos"]
    assert "structure_layouts" not in apple["semantic_rows"]["vendor[candidate]"]
    assert not apple.get("lifecycle_feature_requirements")
    return publish(c, w), w["identities"]


def check(report, vendor_pub, ids, linux, apple):
    manifest = report["publication_projection"]
    projection = manifest["projection"]
    assert len(projection["bindings"]) == 4 and len(projection["contract_requests"]) == 2
    assert projection["imports"] == [dict(library="vendor", type="native_package")]
    targets = manifest["build_closures"]["targets"]
    assert targets["portable"]["implementations"] == {}
    checks = report["dependency_upgrade"]["checks"]
    rows = {(r["qualified_interface"], r["target"]["os"]): r for r in checks}
    assert len(rows) == len(checks) == 6 and all(r["status"] == "VERIFIED" for r in checks)
    client, relay = "client[candidate]", "vendor[unified:vendor]"
    for key, t, (leaf_pub, body) in (("x86_64-linux", LINUX, linux), ("aarch64-macos", MAC, apple)):
        slot = leaf_pub["package_name"]
        label = f"{slot}[unified:{slot}]"
        view = targets[key]
        assert view["lifecycle_feature_requirements"] == ["lang.indirect_call"]
        assert view["package_pins"] == {
            client: {"vendor": vendor_pub["version_hash"]}, relay: {slot: leaf_pub["version_hash"]}}
        semantic = view["semantic_rows"]
        assert set(semantic) == {client, relay, label}
        assert semantic[relay]["imports"] == [slot + ":native_package"]
        assert "structure_layouts" not in semantic[relay]
        assert semantic[label]["functions"] == [body]
        assert rows[slot + ".number", t["os"]]["impl_hash"] == body
        callers = set()
        for name in ("number", "pick"):
            row = rows["vendor." + name, t["os"]]
            shape = row["retained_callback"]["inputs"]
            callers.update([shape["caller"], shape["consumer"]["impl_hash"]])
            assert row["target"] == t and row["assumptions"] == []
            assert row["required_contract_hash"] in semantic[client]["contracts"]
            assert row["provided_contract_hash"] in semantic[relay]["contracts"]
            if name == "number":
                assert row["required_contract_hash"] != row["provided_contract_hash"]
                assert row["refinement_proof"]["backend"] == row["implementation_proof"]["backend"] == "Boogie"
                assert row["source_effects"]["publication_inputs"] == {
                    slot: inputs(leaf_pub), "vendor": inputs(vendor_pub)}
            else:
                assert shape["kind"] == "unsafe_pointer_identity"
        assert len(callers) == 4 and sorted(callers) == projection["implementations"]
        assert view["implementations"] == {
            client: sorted(callers), label: [body], relay: sorted([ids["pick"], ids[t["os"]]])}
    (proof,) = report["report"]["report"]["checks"]
    assert proof["body"] == proof["refinement"] == "verified"
    return proof["modular_query_hash"], rows


def refuse_dynamic_entry(c, rows):
    # The exact consumer is valid inside the two applications only.
    shape = rows["vendor.number", "linux"]["retained_callback"]["inputs"]
    error = c.call("apply_change_set", dict(
        **scope(opened(c, "client")), idempotency_key="dynamic",
        operations=[dict(op="set_entry_point", implementation=shape["consumer"]["impl_hash"],
                         expected_implementation=None)]), succeeds=False)
    assert error["code"] == "ValidationFailed" and "unbounded callback entry point" in error["message"], error


def exercise(binary, work, store):
    with session(binary, work / "author", store) as c:
        x, xi = leaf(c, "lx", LINUX, 7)
        y, yi = leaf(c, "apple", MAC, 11)
        v, ids = vendor(c, x, y)
        w = consumer(c, v)
        report = verify(c, w)
        query, before = check(report, v, ids, (x, xi["body"]), (y, yi["body"]))
        client = publish(c, w)
        refuse_dynamic_entry(c, before)
        old = build(c, work, 7)

        ny, nyd = replace(c, "apple", MAC, yi, 13)
        missing = c.call("verify_workspace", scope(opened(c, "client")), succeeds=False)
        assert missing["code"] == "MissingDependency" and y["version_hash"] in missing["message"], missing
        assert build(c, work, 7) == old
        mid = publish(c, apply(c, opened(c, "vendor"), "apple", pin(ny)))
        second = verify(c, opened(c, "client"))
        q2, middle = check(second, mid, ids, (x, xi["body"]), (ny, nyd))

        nx, nxd = replace(c, "lx", LINUX, xi, 9)
        request = dict(package_name="client", target="linux-x86_64")
        stale = c.call("build_package", request, succeeds=False)
        assert stale["code"] == "ValidationFailed" and "stale or missing callback package pin lx" in stale["message"]
        current = publish(c, apply(c, opened(c, "vendor"), "linux", pin(nx)))
        last = verify(c, opened(c, "client"))
        q3, after = check(last, current, ids, (nx, nxd), (ny, nyd))
        assert query == q2 == q3
        assert v["version_hash"] == mid["version_hash"] == current["version_hash"]
        assert v["imports"] != mid["imports"] != current["imports"]
        for key, row in before.items():
            if key[0].startswith("vendor."):
                revisions = [row, middle[key], after[key]]
                assert all(r["retained_callback"] == row["retained_callback"] for r in revisions)
                assert len({r["verification_context_hash"] for r in revisions}) == 3
        new = build(c, work, 9)
        assert old["imports"] == new["imports"] and old["version_hash"] == new["version_hash"]
        assert old["refinement_contexts"] != new["refinement_contexts"]
        forged = dict(new, refinement_contexts=old["refinement_contexts"])
        denied = c.call("build_package", dict(request, expected_build_inputs=forged), succeeds=False)
        assert denied["code"] == "MissingDependency", denied

    with session(binary, work / "cold", store) as fresh:
        for pub in (nx, ny, current, client):
            restored = fresh.call("import_package", dict(path=pub["package_path"]))
            assert inputs(restored) == inputs(pub)
        recovered = verify(fresh, opened(fresh, "client"))
        assert recovered["publication_projection"] == last["publication_projection"]
        assert build(fresh, work, 9) == new
        print(store, client["version_hash"], query, new["refinement_contexts"])


if __name__ == "__main__":
    for store in ("file", "sqlite"):
        with TemporaryDirectory() as d:
            exercise(Path(sys.argv[1]).resolve(), Path(d), store)

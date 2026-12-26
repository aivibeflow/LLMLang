"""Recheck exact, target-scoped callbacks after replacing their provider over HTTP MCP."""

import argparse
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
from mcp_e2e import local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import opened, pin
from unified_stdlib_vector_e2e import run_native_witness

LINUX = dict(arch="x86_64", os="linux")
MAC = dict(arch="aarch64", os="macos")
PLAIN = dict(op="put_contract", id="plain", rules=[])
POSITIVE = dict(op="put_contract", id="positive", rules=[dict(kind="ensures", predicate="result >= 1")])
PTR = "CConstPtr<U8>"
KINDS = {"pick": (PTR, "plain", "unsafe "), "number": ("I32", "positive", "")}


def fn(name, signature, body, contract, **kwargs):
    return dict(
        op="put_function",
        id=name,
        signature=signature,
        canonical_body=body,
        provided_contract=contract,
        **kwargs,
    )


def api(owner, name):
    kind, contract, prefix = KINDS[name]
    arg = "value" if owner == "vendor" else "x"
    return dict(
        op="put_interface",
        id=owner + name,
        name=owner + "." + name,
        signature=f"{prefix}({arg}: {kind}) -> {kind}",
        public_contract=local(contract),
    )


def bind(owner, name, body, target):
    return dict(
        op="bind",
        interface=local(owner + name),
        implementation=local(body),
        expected_implementation=None,
        **target,
    )


def provider(c, number, missing=False, mutable=False):
    ops = [PLAIN, POSITIVE]
    if number == 9:
        helper = apply(
            c,
            create(c, "vendor"),
            "helper",
            POSITIVE,
            fn(
                "wide",
                "(value: I32) -> I32",
                "{ let n = 9i64; if n == 9i64 { return 9i32; } else { return 1i32; } }",
                local("positive"),
            ),
        )
        ids = helper["identities"]
    else:
        helper = create(c, "vendor")
    for name, (_, contract, _) in KINDS.items():
        spec = api("vendor", name)
        if mutable and name == "pick":
            spec["signature"] = spec["signature"].replace("CConstPtr", "CMutPtr")
        ops.append(spec)
        if name == "pick":
            ops.append(fn(name, spec["signature"], "{ return value; }", local(contract)))
        for t in (LINUX, MAC):
            if name == "pick":
                if not missing or t == LINUX:
                    ops.append(bind("vendor", name, name, t))
                continue
            value = number if t == LINUX else 11
            body = f"{{ return {value}i32; }}"
            if number == 9 and t == LINUX:
                body = f'{{ return call("{ids["wide"]}", "{ids["positive"]}", value); }}'
            ops += [
                fn(t["os"], spec["signature"], body, local(contract), **t),
                bind("vendor", name, t["os"], t),
            ]
    w = apply(c, helper, "vendor", *ops)
    verify(c, w)
    return publish(c, w)


def consumer(c, p):
    setup = apply(
        c, create(c, "client"), "retain", PLAIN, POSITIVE, pin(p), *(api("vendor", k) for k in KINDS)
    )
    ids = setup["identities"]
    plain = ids["plain"]
    invoke = []
    for name, (kind, contract, prefix) in KINDS.items():
        required = ids[contract]
        callee = api("vendor", name)["signature"]
        signature = f'{prefix}(x: {kind}, cb: Callable<{callee}, "{required}">) -> {kind}'
        invoke.append(fn(name, signature, "{ unsafe { cb(x) } }" if prefix else "{ cb(x) }", plain))
    linked = apply(c, setup, "consumers", *invoke)
    ops = []
    for name, (_, contract, prefix) in KINDS.items():
        spec = api("client", name)
        spec["public_contract"] = ids[contract]
        entry = linked["identities"][name]
        call = f'call("{entry}", "{plain}", x, |v| vendor::{name}(v))'
        text = "{ unsafe { " + call + " } }" if prefix else "{ " + call + " }"
        ops.extend(
            [
                spec,
                fn(name, spec["signature"], text, ids[contract]),
                bind("client", name, name, LINUX),
                bind("client", name, name, MAC),
            ]
        )
    return apply(c, linked, "callbacks", *ops)


def build(c, work, n):
    b = c.call("build_package", dict(package_name="client", target="linux-x86_64"))
    assert len(b["build_inputs"]["refinement_contexts"]) == 2
    run_native_witness(
        work,
        b,
        0,
        "callback",
        f"""
use llmlang_native::{{{b['exports']['client.pick']} as pick,{b['exports']['client.number']} as number}};
fn main() {{
    let value=5u8;
    let p=&value as *const u8;
    unsafe {{
        assert_eq!(pick(p).unwrap(),p);
        assert!(pick(std::ptr::null()).unwrap().is_null());
    }}
    assert_eq!(number(6).unwrap(),{n});
}}
""",
    )
    return b["build_inputs"]


def inputs(pub):
    return {key: pub[key] for key in ("version_hash", "imports")}


def install(c, old, new):
    replaced = c.call("import_package", dict(path=new["package_path"], expected_current=inputs(old)))
    assert inputs(replaced) == inputs(new)


def facts(report, caller, chosen):
    checks = report["dependency_upgrade"]["checks"]
    rows = {(r["qualified_interface"], r["target"]["os"]): r for r in checks}
    assert set(rows) == {("vendor." + k, t["os"]) for k in KINDS for t in (LINUX, MAC)} and len(checks) == 4
    for (name, os), r in rows.items():
        shape = r["retained_callback"]["inputs"]
        assert r["status"] == "VERIFIED"
        assert r["candidate_version"] == chosen["version_hash"]
        assert r["importer_version"] == caller["version_hash"]
        assert r["caller_impl_hash"] == shape["caller"]
        assert r["callable_boundary_hash"] == shape["boundary"]
        assert r["required_contract_hash"] == shape["requirement"]["required_contract_hash"]
        assert r["binding_scope"] == [r["target"]["arch"], os]
        assert r["assumptions"] == []
        assert shape["kind"] == ("scalar" if name == "vendor.number" else "unsafe_pointer_identity")
    (proof,) = report["report"]["report"]["checks"]
    assert proof["body"] == proof["refinement"] == "verified"
    return rows, proof


def transitive(c, work):
    sig = api("vendor", "number")["signature"]
    api_leaf = dict(
        op="put_interface", id="leaf", name="leaf.number", signature=sig, public_contract=local("positive")
    )
    make = apply(
        c,
        create(c, "leaf"),
        "leaf",
        POSITIVE,
        api_leaf,
        fn("leaf_fn", sig, "{ return 7i32; }", local("positive")),
        bind("", "leaf", "leaf_fn", {}),
    )
    original = publish(c, make)
    supplier = apply(
        c,
        create(c, "vendor"),
        "relay",
        POSITIVE,
        PLAIN,
        pin(original),
        api_leaf,
        api("vendor", "number"),
        api("vendor", "pick"),
        fn("number", sig, "{ return leaf::number(value); }", local("positive")),
        fn("pick", api("vendor", "pick")["signature"], "{ return value; }", local("plain")),
        *(bind("vendor", k, k, t) for k in KINDS for t in (LINUX, MAC)),
    )
    relay = publish(c, supplier)
    client = publish(c, consumer(c, relay))
    w = opened(c, "client")
    before = verify(c, w)
    old = build(c, work, 7)
    ids = make["identities"]
    changed = apply(
        c,
        opened(c, "leaf"),
        "wide",
        fn(
            "next",
            sig,
            "{ let n = 9i64; if n == 9i64 { return 9i32; } else { return 1i32; } }",
            ids["positive"],
        ),
        dict(
            op="bind",
            interface=ids["leaf"],
            implementation=local("next"),
            expected_implementation=ids["leaf_fn"],
        ),
    )
    leaf = publish(c, changed)
    staged = apply(c, opened(c, "vendor"), "repin", pin(leaf))
    verify(c, staged)
    current = publish(c, staged)
    assert current["version_hash"] == relay["version_hash"] and current["imports"] != relay["imports"]
    rejected = c.call("commit_workspace", scope(w), succeeds=False)
    assert rejected["code"] == "Conflict", rejected

    def selected(r):
        return {
            (k["qualified_interface"], k["target"]["os"]): k
            for k in r["dependency_upgrade"]["checks"]
            if k["caller_package"] == "client"
        }

    after = verify(c, w)
    a, b = selected(before), selected(after)
    assert len(a) == len(b) == 4
    for k, row in a.items():
        assert row["retained_callback"] == b[k]["retained_callback"]
        assert row["impl_hash"] == b[k]["impl_hash"]
        assert row["candidate_imports"] != b[k]["candidate_imports"]
        assert row["verification_context_hash"] != b[k]["verification_context_hash"]
    path = b["vendor.number", "macos"]["source_effects"]["feature_paths"]["lang.type.i64"]
    assert len(path) == 2 and path[1] == "leaf@" + changed["identities"]["next"]
    assert inputs(publish(c, w)) == inputs(client)
    new = build(c, work, 9)
    assert old["imports"] == new["imports"] and old["version_hash"] == new["version_hash"]
    assert old["refinement_contexts"] != new["refinement_contexts"]
    forged = dict(new, refinement_contexts=old["refinement_contexts"])
    refusal = c.call(
        "build_package",
        dict(package_name="client", target="linux-x86_64", expected_build_inputs=forged),
        succeeds=False,
    )
    assert refusal["code"] == "MissingDependency"
    print("transitive", client["version_hash"], current["version_hash"])


def run(binary, work):
    with session(binary, work / "transitive", "file") as c:
        transitive(c, work)
    pubs = []
    for label, n, missing in [("before", 7, False), ("after", 9, False), ("missing", 9, True)]:
        with session(binary, work / label) as c:
            pubs.append(provider(c, n, missing))
    original, changed, missing = pubs
    with session(binary, work / "mutable") as c:
        mutable = provider(c, 9, mutable=True)
    for store in ("file", "sqlite"):
        root = work / store
        with session(binary, root, store) as c:
            c.call("import_package", dict(path=original["package_path"]))
            w = consumer(c, original)
            r = verify(c, w)
            first = publish(c, w)
            old, baseline = facts(r, first, original)
            previous = build(c, work, 7)
            install(c, original, changed)
            staged = apply(c, opened(c, "client"), "repin", pin(changed))
            r = verify(c, staged)
            new, proof = facts(r, first, changed)
            assert proof["modular_query_hash"] == baseline["modular_query_hash"]
            assert proof["body_procedure"] in proof["reused_procedures"]
            for k, a in old.items():
                b = new[k]
                assert a["retained_callback"] == b["retained_callback"]
                assert a["caller_impl_hash"] == b["caller_impl_hash"]
                assert a["verification_context_hash"] != b["verification_context_hash"]
                same = k != ("vendor.number", "linux")
                assert (a["impl_hash"] == b["impl_hash"]) == same
                assert (a["implementation_proof"] == b["implementation_proof"]) == same
            assert len(new["vendor.number", "linux"]["source_effects"]["feature_paths"]["lang.type.i64"]) == 2
            assert "lang.type.i64" not in new["vendor.number", "macos"]["source_effects"]["features"]
            current = publish(c, staged)
            assert current["version_hash"] == first["version_hash"] and current["imports"] != first["imports"]
            latest = build(c, work, 9)
            assert set(latest["refinement_contexts"]).isdisjoint(previous["refinement_contexts"])
            for stale in [
                None,
                previous["refinement_contexts"],
                latest["refinement_contexts"][:1],
                ["ab" * 32],
            ]:
                forged = deepcopy(latest)
                if stale is None:
                    del forged["refinement_contexts"]
                else:
                    forged["refinement_contexts"] = stale
                error = c.call(
                    "build_package",
                    dict(package_name="client", target="linux-x86_64", expected_build_inputs=forged),
                    succeeds=False,
                )
                assert error["code"] == "MissingDependency", error
            install(c, changed, missing)
            wrong = apply(c, opened(c, "client"), "bad", pin(missing))
            report = c.call("verify_workspace", scope(wrong))
            (failure,) = report["dependency_upgrade"]["failures"]
            assert failure["qualified_interface"] == "vendor.pick" and failure["target"] == MAC
            rejected = c.call("commit_workspace", scope(wrong), succeeds=False)
            assert rejected["verification"]["dependency_upgrade"]["failures"] == [failure], rejected
            install(c, missing, mutable)
            prior = opened(c, "client")
            bad = c.call(
                "apply_change_set",
                dict(**scope(prior), idempotency_key="changed_access", operations=[pin(mutable)]),
                succeeds=False,
            )
            assert bad["code"] == "ValidationFailed" and "pinned signature" in bad["message"]
            failures = bad["verification"]["dependency_upgrade"]["failures"]
            assert len(failures) == 2 and {f["target"]["os"] for f in failures} == {"linux", "macos"}
            assert all(
                f["qualified_interface"] == "vendor.pick"
                and f["function_signature_hash"] != f["candidate_function_signature_hash"]
                for f in failures
            )
            assert (
                c.call("inspect_workspace", dict(workspace_id=prior["workspace_id"]))["revision"]
                == prior["revision"]
            )
            install(c, mutable, changed)
            assert build(c, work, 9) == latest
        with session(binary, root, store) as c:
            recovered, _ = facts(verify(c, opened(c, "client")), current, changed)
            assert {k: r["verification_context_hash"] for k, r in recovered.items()} == {
                k: r["verification_context_hash"] for k, r in new.items()
            }
            assert build(c, work, 9) == latest
            print(store, current["version_hash"], proof["modular_query_hash"], latest["refinement_contexts"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    with TemporaryDirectory() as work:
        run(parser.parse_args().binary.resolve(), Path(work))

"""Retain exact provider declarations and reprove the selected mutation after repinning."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_record_call import forward
from unified_record_mutation import (BODY, COPY, SWAP, TARGET, layout, apply, constructor, create, declarations,
                                     operation, run_native_witness, scope, session)


def pin(version):
    return {"op": "put_import", "type": "native_package", "library": "points", "version": version}


def verify(client, draft, provider):
    response = client.call("verify_workspace", scope(draft))
    assert response["report"]["ok"], response
    checks = response["report"]["report"]["state_mutation_checks"]
    rows = [r for r in checks if r["implementation_hash"] == draft["identities"]["copyfrom"]]
    assert len(rows) == 3 and all(r["callee_impl_hash"] == provider and r["argument_slots"] == [1, 0]
                                  for r in rows), rows
    return response["dependency_upgrade"]["checks"][0]["verification_context_hash"]


def witness(client, work, expected):
    for level in [0, 3]:
        built = client.call("build_package", {"package_name": "consumer", "target": "linux-x86_64", "optimize": bool(level)})
        make, copy = (built["exports"]["consumer." + n] for n in ("make", "copyfrom"))
        run_native_witness(work, built, level, "cross", f"""
fn main() {{
    let mut p = llmlang_native::{make}(42,0);
    let q = llmlang_native::{make}(99,0);
    assert_eq!(llmlang_native::{copy}(&mut p,&q),{expected});
    assert_eq!((p.low,p.high,q.low,q.high),(99,99,99,99));
}}""")


def branches(client, work):
    base = layout(client, "choices")
    providers = apply(client, base, "providers", constructor(base, "choices", BODY)
                      + operation(base, "choices", SWAP, "swap", "exclusive")
                      + operation(base, "choices", COPY.replace("return previous;", "return source;"),
                                  "transfer", "owned", "owned"))

    def branch(mode, body):
        ops = forward(base, "choices", "pick" + mode, "", mode, body)
        for op in ops[:2]:
            op["signature"] = op["signature"].replace(") ->", ", flag: Bool) ->")
        return ops

    yes = "choices::swap(&mut *src, &mut *dst)"
    no = "choices::swap(&mut *dst, &mut *src)"
    move = "choices::transfer(src, &mut *dst)"
    for i, (mode, body) in enumerate([
        ("exclusive", f"{{ if flag {{ return {yes}; }} choices::swap(&mut *dst, &mut *dst) }}"),
        ("exclusive", f"{{ if flag {{ return choices::swap(&mut *src, &mut *src); }} {no} }}"),
        ("owned", f"{{ if flag {{ return {move}; }} choices::transfer(src, src) }}"),
        ("owned", f"{{ if flag {{ let t = {move}; return src; }} {move} }}"),
        ("owned", f"{{ if flag {{ return {move}; }} let t = {move}; src }}"),
    ]):
        apply(client, providers, "branchalias" + str(i), branch(mode, body), succeeds=False)
    draft = apply(client, providers, "calls",
                  branch("exclusive", f"{{ if flag {{ return {yes}; }} {no} }}")
                  + branch("owned", f"{{ if flag {{ return {move}; }} {move} }}"))
    report = client.call("verify_workspace", scope(draft))
    assert report["report"]["ok"], report
    checks = report["report"]["report"]["state_mutation_checks"]
    for mode, count in [("exclusive", 12), ("owned", 6)]:
        rows = [r for r in checks if r["implementation_hash"] == draft["identities"]["pick" + mode]]
        assert len(rows) == count and {r["guard_value"] for r in rows} == {False, True}, rows
        assert all(r["argument_slots"] == ([1, 0] if r["guard_value"] or mode == "owned" else [0, 1])
                   for r in rows)
    client.call("commit_workspace", scope(draft))
    for level in [0, 3]:
        built = client.call("build_package", {"package_name": "choices", "target": "linux-x86_64", "optimize": bool(level)})
        make, pick, give = (built["exports"]["choices." + n] for n in ("make", "pickexclusive", "pickowned"))
        run_native_witness(work, built, level, "branches", f"""
fn main() {{
    for flag in [false, true] {{
        let mut a = llmlang_native::{make}(42, 0);
        let mut b = llmlang_native::{make}(99, 0);
        assert_eq!(llmlang_native::{pick}(&mut a, &mut b, flag), if flag {{ 99 }} else {{ 42 }});
        assert_eq!((a.low,b.low),(99,42));
        let moved = llmlang_native::{give}(&mut a, b, flag);
        assert_eq!((a.low,moved.low),(42,42));
    }}
}}""")


def eligible(client, expected):
    from unified_parameter_discovery import exact, query
    scope = dict(package_name="consumer")
    params = [exact({"struct_impl_hash":expected})]*2
    opts = dict(runtime_profile="auto",only_features=["lang.type.i64"])
    assert not query(client,scope,params,**dict(opts,only_features=[]))["matches"]
    rows = query(client,scope,params,**opts)["matches"]
    assert {r["interface_name"] for r in rows} == {"consumer.copyfrom","points.replace"},rows
    result, = [r for r in rows if r["interface_name"] == "consumer.copyfrom"]
    assert result["function_signature_content"].index("dst") < result["function_signature_content"].index("src")
    assert result["eligibility"]["required_features"] == ["lang.type.i64"]
    return result


def exercise(server, work):
    with session(server, work / "author") as client:
        branches(client, work)
        rows = declarations("points")
        base = apply(client, create(client, "points"), "base", rows)
        binding = {"op": "bind_structure", "name": "points.Range", "structure": base["identities"]["range"],
                   "expected_structure": None, **TARGET}
        ops = operation(base, "points")
        provider = apply(client, base, "functions", constructor(base, "points", BODY) + ops)
        unbound = client.call("commit_workspace", scope(provider))
        require = dict(ops[1], public_contract=local("plain"))
        consumer = create(client, "consumer")
        no_type = rows + [pin(unbound["version_hash"]), require]
        failure = apply(client, consumer, "unbound", no_type, succeeds=False)
        assert "exact selected provider structure type" in failure["message"], failure
        opened = client.call("open_workspace", {"package_name": "points"})
        bound = apply(client, opened, "bind", [binding])
        first = client.call("commit_workspace", scope(bound))
        stale = apply(client, consumer, "stale", no_type, succeeds=False)
        assert stale["code"] == "MissingDependency" and unbound["version_hash"] in stale["message"], stale
        for i, changes in enumerate([rows + [require], rows + [pin(first["version_hash"])],
                                     rows[:-1] + [pin(first["version_hash"]), require]]):
            apply(client, consumer, "missing" + str(i), changes, succeeds=False)
        imported = rows + [pin(first["version_hash"])]
        wrong_mode = dict(require, signature=require["signature"].replace("shared", "exclusive"))
        wrong = apply(client, consumer, "wrongloan", imported + [wrong_mode], succeeds=False)
        assert "selected prototype differs" in wrong["message"], wrong
        stronger = {"op": "put_contract", "id": "stronger",
                    "rules": [{"kind": "ensures", "predicate": "result == 0"}]}
        apply(client, consumer, "wrongpromise",
              imported + [stronger, dict(require, public_contract=local("stronger"))], succeeds=False)
        retained = apply(client, consumer, "require", imported + [require])
        from unified_parameter_discovery import exact, query, TOOL, LINUX
        params = [exact({"struct_impl_hash":base["identities"]["range"]})]*2
        opts = dict(runtime_profile="auto",only_features=["lang.type.i64"])
        selected, = query(client,scope(retained),params,**opts)["matches"]
        sig = selected["function_signature_content"]
        assert sig.index("source") < sig.index("dest") and selected["impl_hash"] == provider["identities"]["replace"]
        name = selected["interface_name"].replace(".","::")
        caller = forward(retained, "consumer", "copyfrom", "", "shared", "{ "+name+"(&*src, &mut *dst) }")
        alias = forward(retained, "consumer", "copyfrom", "", "exclusive",
                        "{ points::replace(&mut *src, &mut *dst) }")
        refusal = apply(client, retained, "mode", alias, succeeds=False)
        assert "loan mode" in refusal["message"], refusal
        draft = apply(client, retained, "caller", constructor(retained, "consumer", BODY) + caller)
        assert draft["identities"]["copyfrom"] == "694860d339e435c39bafc8a8c2eec8b6328457930d785f09c8d2e12cf531a4eb"
        before = verify(client, draft, provider["identities"]["replace"])
        original = client.call("commit_workspace", scope(draft))
        prior = eligible(client,base["identities"]["range"])
        selection = dict(package_name="consumer")
        cursor = query(client,selection,params,limit=1,**opts)["next_cursor"]
        witness(client, work, 42)
        changed = client.call("open_workspace", {"package_name": "points"})
        replacement = operation(base, "points", COPY.replace("return previous;", "return dest.low;"))
        replacement[2]["expected_implementation"] = provider["identities"]["replace"]
        updated = apply(client, changed, "update", replacement)
        second = client.call("commit_workspace", scope(updated))
        assert first["version_hash"] != second["version_hash"]
        request = dict(scope=selection,parameters=params,target=LINUX,**opts)
        assert client.call(TOOL,request,succeeds=False)["code"] == "MissingDependency"
        changed = client.call("open_workspace", {"package_name": "consumer"})
        current = apply(client, changed, "repin", [pin(second["version_hash"]), caller[0]])
        assert draft["identities"]["copyfrom"] == current["identities"]["copyfrom"]
        after = verify(client, current, updated["identities"]["replace"])
        assert after != before
        published = client.call("commit_workspace", scope(current))
        # VersionHash binds the local public surface. The import selection
        # and the exact proof context both changed independently of it.
        assert published["version_hash"] == original["version_hash"]
        assert client.call(TOOL,dict(request,cursor=cursor),succeeds=False)["code"] == "InvalidArguments"
        latest = eligible(client,base["identities"]["range"])
        assert prior["impl_hash"] == latest["impl_hash"]
        for key in ("capability_graph_digest","verification_context_hash"):
            assert prior["eligibility"][key] != latest["eligibility"][key]
    for backend in ("file","sqlite"):
        with session(server, work / ("cold_"+backend), backend) as client:
            for package in [second, published]:
                assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
            assert eligible(client,base["identities"]["range"]) == latest
            witness(client, work, 99)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))

"""Repin a state mutation and two scalar bindings in the same native package."""

from copy import deepcopy
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import publish, verify
from unified_lifecycle_repin_e2e import BIND, FUNCTION, RULE, interface, opened, pin
from unified_record_package import (
    BODY, COPY, apply, constructor, create, declarations, forward, operation,
    run_native_witness, session,
)
from unified_selected_repin_e2e import LINUX, MAC, WIDE


def scalar(n, target, body, contract, api, old=None):
    return [dict(FUNCTION, **target, id=n, provided_contract=contract, canonical_body=body),
            dict(BIND, **target, implementation=local(n), interface=api, expected_implementation=old)]


def build(c, work, result, value, previous=None):
    args = dict(package_name="consumer", target="linux-x86_64", optimize=False)
    built = c.call("build_package", args)
    inputs = built["build_inputs"]
    make, copy, number = (built["exports"]["consumer." + key] for key in ("make", "copyfrom", "value"))
    run_native_witness(work, built, 0, "repin", f"""
fn main() {{
    let mut p = llmlang_native::{make}(42,0);
    let q = llmlang_native::{make}(99,0);
    assert_eq!(llmlang_native::{copy}(&mut p,&q),{result});
    assert_eq!((p.low,p.high,q.low,q.high),(99,99,99,99));
    assert_eq!(llmlang_native::{number}().unwrap(),{value});
}}""")
    assert len(inputs["refinement_contexts"]) == 2
    if previous:
        assert set(previous["refinement_contexts"]).isdisjoint(inputs["refinement_contexts"])
        for i, stale in enumerate(previous["refinement_contexts"]):
            forged = deepcopy(inputs)
            forged["refinement_contexts"][i] = stale
            forged["refinement_contexts"].sort()
            error = c.call("build_package", dict(args, expected_build_inputs=forged), succeeds=False)
            assert error["code"] == "MissingDependency" and "recorded build inputs" in error["message"]
    return inputs


def evidence(report, ids, wide=False):
    checks = report["dependency_upgrade"]["checks"]
    assert len(checks) == 3
    mutation, = (r for r in checks if r["qualified_interface"] == "points.replace")
    assert mutation["target"] == LINUX and mutation["impl_hash"] == ids["replace"]
    for name, target in (("lx", LINUX), ("darwin", MAC)):
        row, = (r for r in checks if r["qualified_interface"] == "points.value" and r["target"] == target)
        assert row["required_contract_hash"] != row["candidate_contract_hash"]
        assert row["refinement_proof"]["backend"] == "Boogie"
        assert row["impl_hash"] == ids[name] and row["status"] == "VERIFIED"
        assert ("lang.type.i64" in row["source_effects"]["features"]) == (wide and target == MAC)
    return {r["caller_impl_hash"]: r["verification_context_hash"] for r in checks}


def points(c):
    rows = declarations("points")
    mac = dict(abi="macos-aarch64-c", version=1)
    extra = [dict(rows[3], id="apple", target_abi_profile=mac),
             dict(rows[4], id="arm", layout=local("apple"))]
    base = apply(c, create(c, "points"), "declare", rows + extra + [RULE, interface("points")])
    ids = base["identities"]
    binding = dict(op="bind_structure", name="points.Range", structure=ids["range"],
                   expected_structure=None, **LINUX)
    assert ids["layout"] != ids["apple"] and ids["type"] != ids["arm"]
    ops = operation(base, "points")
    initial = apply(c, base, "provide", [binding, dict(binding, **MAC)] + ops
                    + scalar("lx", LINUX, "{ return 7i32; }", ids["positive"], ids["api"])
                    + scalar("darwin", MAC, "{ return 9i32; }", ids["positive"], ids["api"]))
    projection = verify(c, initial)["publication_projection"]["projection"]
    bindings = projection["structure_bindings"]
    assert {r["target_abi_profile"]["abi"]: r["type_hash"] for r in bindings} == {
        "linux-x86_64-sysv": ids["type"], mac["abi"]: ids["arm"]}
    first = publish(c, initial)
    old = initial["identities"]
    return base, first, old


def exercise(binary, work, store):
    with session(binary, work / "author", store) as c:
        base, first, old = points(c)
        rows = declarations("points")
        mac = dict(abi="macos-aarch64-c", version=1)
        ids = base["identities"]
        ops = operation(base, "points")
        weak = dict(RULE, rules=[dict(kind="ensures", predicate="result >= 0")])
        require = dict(ops[1], public_contract=local("plain"))
        consumer = create(c, "consumer")
        surface = [weak, interface("consumer"), dict(interface("points"), id="req"), pin(first), require]
        wrong = deepcopy(rows)
        wrong[3]["target_abi_profile"] = mac
        failure = apply(c, consumer, "wrong", wrong + surface, succeeds=False)
        assert "layout" in failure["message"] or "structure" in failure["message"], failure
        swapped = deepcopy(rows)
        swapped[3]["fields"] = [dict(name="low", options=[dict(byte_order="be")])]
        mismatch = apply(c, consumer, "endian", swapped + surface, succeeds=False)
        assert "does not support a byte order" in mismatch["message"], mismatch
        retained = apply(c, consumer, "requirements", rows + surface)
        req = retained["identities"]
        caller = forward(retained, "consumer", "copyfrom", "", "shared", "{ points::replace(&*src, &mut *dst) }")
        bodies = constructor(retained, "consumer", BODY) + caller
        retained = apply(c, retained, "state", bodies)
        bodies = []
        for name, target in (("linux", LINUX), ("mac", MAC)):
            bodies += scalar(name, target, "{ return points::value(); }", req["positive"], req["api"])
        draft = apply(c, retained, "forward", bodies)
        before = evidence(verify(c, draft), old)
        original = publish(c, draft)
        previous = build(c, work, 42, 7)

        # Keep the same nominal declaration and mutation, but withdraw
        # only the Linux layout. The Apple selection cannot substitute.
        saved = shutil.copytree(first["package_path"], work / "complete")
        without = apply(c, opened(c, "points"), "withdraw", [
            dict(op="unbind_structure", name="points.Range", expected_structure=ids["range"], **LINUX)])
        missing = publish(c, without)
        assert missing["version_hash"] != first["version_hash"]
        failure = apply(c, opened(c, "consumer"), "layout", [pin(missing)], succeeds=False)
        assert "missing structure binding for points.Range" in failure["message"] and "linux" in failure["message"], failure
        restored = c.call("import_package", dict(path=str(saved), expected_current={
            k: missing[k] for k in ("version_hash", "imports")}))
        assert restored["version_hash"] == first["version_hash"]
        assert evidence(verify(c, opened(c, "consumer")), old) == before

        def replace(body):
            change = operation(base, "points", body)
            change[2]["expected_implementation"] = old["replace"]
            return change

        bad = apply(c, opened(c, "points"), "bad", replace(COPY.replace("source.high", "previous")))
        refusal = c.call("commit_workspace", scope(bad), succeeds=False)
        assert refusal["code"] == "VerificationFailed", refusal
        assert build(c, work, 42, 7) == previous
        updated = apply(c, opened(c, "points"), "update",
                        replace(COPY.replace("return previous;", "return dest.low;"))
                        + scalar("lx", LINUX, "{ return 11i32; }", ids["positive"], ids["api"], old["lx"])
                        + scalar("darwin", MAC, WIDE, ids["positive"], ids["api"], old["darwin"]))
        second = publish(c, updated)
        current = apply(c, opened(c, "consumer"), "repin", [pin(second)])
        after = evidence(verify(c, current), updated["identities"], wide=True)
        assert first["version_hash"] != second["version_hash"]
        assert before.keys() == after.keys() and all(before[k] != after[k] for k in after)
        latest = publish(c, current)
        assert original["version_hash"] == latest["version_hash"] and original["imports"] != latest["imports"]
        inputs = build(c, work, 99, 11, previous)
        selected = {b["impl_hash"] for b in inputs["bindings"] if b["package_name"] == "points"}
        assert selected == {updated["identities"][name] for name in ("lx", "replace")}
    with session(binary, work / "cold", store) as c:
        for package in (second, latest):
            restored = c.call("import_package", {"path": package["package_path"]})
            assert restored["version_hash"] == package["version_hash"] and restored["imports"] == package["imports"]
        assert evidence(verify(c, opened(c, "consumer")), updated["identities"], wide=True) == after
        assert build(c, work, 99, 11) == inputs
        print(store, latest["version_hash"], second["version_hash"], inputs["refinement_contexts"])


def rollback(binary, work, store):
    """A valid provider need not meet a particular importer's requirements."""
    def provider(label, minimum, linux):
        with session(binary, work / label, store) as c:
            rule = dict(RULE, rules=[dict(kind="ensures", predicate=f"result >= {minimum}")])
            ws = apply(c, create(c, "source"), "provider", [rule, interface("source")]
                       + scalar("lx", LINUX, linux, local("positive"), local("api"))
                       + scalar("mac", MAC, "{ return 9i32; }", local("positive"), local("api")))
            return publish(c, ws)

    first = provider("initial", 1, "{ return 7i32; }")
    weak = provider("weak", 0, "{ return 7i32; }")
    wide = provider("wide", 1, WIDE)
    strong = provider("strong", 2, "{ return 11i32; }")

    with session(binary, work / "guard", store) as c:
        def install(package, prior):
            expected = {key: prior[key] for key in ("version_hash", "imports")}
            installed = c.call("import_package", dict(path=package["package_path"], expected_current=expected))
            assert installed["version_hash"] == package["version_hash"]

        c.call("import_package", dict(path=first["package_path"]))
        limit = dict(RULE, id="limit", rules=RULE["rules"] + [dict(kind="only_features", allowed_features=[])])
        retained = apply(c, create(c, "guard"), "imports", [
            RULE, limit, pin(first), interface("source"),
            dict(interface("guard"), id="out", public_contract=local("limit"))])
        ids = retained["identities"]
        ws = apply(c, retained, "body", scalar("use", LINUX, "{ return source::value(); }",
                                              ids["positive"], ids["out"]))
        baseline = verify(c, ws)
        live = publish(c, ws)
        for proposal in (weak, wide):
            install(proposal, first)
            draft = apply(c, opened(c, "guard"), "repin", [pin(proposal)])
            if proposal is weak:
                report = c.call("verify_workspace", scope(draft))
                assert not report["report"]["ok"]
                assert report["failures"][0]["obligation"] == "caller_contract_refinement"
                assert c.call("commit_workspace", scope(draft), succeeds=False)["code"] == "VerificationFailed"
            else:
                for tool in ("verify_workspace", "commit_workspace"):
                    error = c.call(tool, scope(draft), succeeds=False)
                    assert "excludes lang.type.i64" in error["message"], error
            install(first, proposal)
            restored = verify(c, opened(c, "guard"))
            assert restored["dependency_upgrade"]["feature_contexts"] == baseline["dependency_upgrade"]["feature_contexts"]
            table = c.call("inspect_spg", dict(package_name="guard", table="imports"))["tables"]
            assert table["imports"]["source:native_package"]["version"] == first["version_hash"]

        install(strong, first)
        draft = apply(c, opened(c, "guard"), "repin", [pin(strong)])
        upgraded = verify(c, draft)

        def caller_queries(report):
            return sorted((r["impl_hash"], r["modular_query_hash"]) for r in report["report"]["report"]["checks"])

        assert caller_queries(baseline) and caller_queries(baseline) == caller_queries(upgraded)
        for new in upgraded["report"]["report"]["checks"]:
            assert {new["body_procedure"], new["refinement_procedure"]} <= set(new["reused_procedures"])
        prior, = baseline["dependency_upgrade"]["checks"]
        check, = upgraded["dependency_upgrade"]["checks"]
        assert prior["caller_impl_hash"] == check["caller_impl_hash"] == ws["identities"]["use"]
        assert prior["candidate_contract_hash"] != check["candidate_contract_hash"]
        assert check["required_contract_hash"] == prior["required_contract_hash"]
        assert check["implementation_proof"]["query_hash"] != prior["implementation_proof"]["query_hash"]
        assert check["refinement_proof"]["backend"] == "Boogie"
        current = publish(c, draft)
        assert current["version_hash"] == live["version_hash"] and current["imports"] != live["imports"]
        print(store, "contract and feature rollback", current["version_hash"])


if __name__ == "__main__":
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as directory:
            exercise(Path(sys.argv[1]).resolve(), Path(directory), backend)
            rollback(Path(sys.argv[1]).resolve(), Path(directory), backend)

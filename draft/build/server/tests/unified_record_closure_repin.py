"""Follow a mixed record and scalar replacement through a stable relay pin."""

from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_parent_cleanup import cleanup, declaration, factory
from unified_record_target_repin import (
    BODY, COPY, LINUX, MAC, RULE, WIDE, apply, constructor, create, declarations,
    forward, interface, local, opened, operation, pin, points, publish,
    run_native_witness, scalar, scope, session, verify,
)


def relay(c, base, first):
    require = dict(operation(base, "points")[1], public_contract=local("plain"))
    weak = dict(RULE, rules=[dict(kind="ensures", predicate="result >= 0")])
    draft = create(c, "relay")
    for key in ("fields", "invariant", "cleanup"):
        changed = declarations("points")
        if key == "fields":
            fields = changed[2]["fields"]
            fields[0], fields[1] = fields[1], fields[0]
        elif key == "invariant":
            changed[1]["rules"][0]["predicate"]["operator"] = "le"
        else:
            changed[2]["cleanup"] = "release"
        failure = apply(c, draft, key, changed + [pin(first), require], succeeds=False)
        assert "missing Structure target" in failure["message"] and base["identities"]["range"] in failure["message"]
    ws = apply(c, draft, "retain", declarations("points") + [
        weak, interface("relay"), dict(interface("points"), id="req"), pin(first), require])
    ids = ws["identities"]
    left = forward(ws, "relay", "left", "", "shared", "{ points::replace(&*src, &mut *dst) }")
    right = forward(ws, "relay", "right", "", "shared", "{ points::replace(&*src, &mut *dst) }")
    for row in right[:2]:
        a, b = row["signature"][1:].split(") ->")
        dest, src = a.split(", src:")
        row["signature"] = f"(src:{src}, {dest}) ->{b}"
    ops = constructor(ws, "relay", BODY) + left + right
    for name, target in (("linux", LINUX), ("mac", MAC)):
        ops += scalar(name, target, "{ return points::value(); }", ids["positive"], ids["api"])
    return apply(c, ws, "exports", ops)


def observer(c, provider):
    parts = []
    for key in ("part", "other"):
        rows = declaration("observer", key, "amount")
        rows[1]["cleanup"] = "release"
        rows[0]["rules"][0]["predicate"]["operator"] = "gt"
        parts.extend(rows)
    weak = dict(RULE, rules=[dict(kind="ensures", predicate="result >= 0")])
    ws = apply(c, create(c, "observer"), "owned", [
        dict(op="put_contract", id="plain", rules=[]), *parts,
        *declaration("observer", "pair", "total", [("left", "part"), ("right", "other")]),
        weak, interface("observer"), dict(interface("relay"), id="req"), pin(provider)])
    ids = ws["identities"]
    make = factory("observer", ids)
    make[0]["canonical_body"] = make[0]["canonical_body"].replace(
        "right: Record_" + ids["part"], "right: Record_" + ids["other"])
    bound = apply(c, ws, "release", cleanup("observer", "part", ids, 4)
                  + cleanup("observer", "other", ids, 7))
    top = apply(c, bound, "top", make + scalar(
        "entry", LINUX, "{ return relay::value(); }", ids["positive"], ids["api"]))
    return top, ids, bound["identities"]


def state(report, methods, selected, last_read="high"):
    checks = report["report"]["report"]["state_mutation_checks"]
    for name, slots in (("left", [1, 0]), ("right", [0, 1])):
        rows = [r for r in checks if r["implementation_hash"] == methods[name]]
        assert len(rows) == 3 and all(r["argument_slots"] == slots and r["status"] == "VERIFIED"
                                     and r["callee_impl_hash"] == selected for r in rows)
        exit_row, = [r for r in rows if r["check_boundary"] == "operation_exit"]
        dst, src = slots[1], slots[0]
        assert exit_row["writes"] == [[f"p{dst}_low"], [f"p{dst}_high"]]
        assert exit_row["reads"] == [[f"p{dst}_low"], [f"p{src}_low"], [f"p{src}_{last_read}"]]
    edges = [r for r in report["dependency_upgrade"]["checks"] if r["caller_package"] == "relay"]
    assert {r["caller_impl_hash"] for r in edges} == {methods[k] for k in ("linux", "mac", "left", "right")}
    return {r["caller_impl_hash"]: r["verification_context_hash"] for r in edges}


def owner(report, drops):
    results = report["report"]["report"]
    sequence = results["state_construction_checks"][0]["cleanup_sequence"]
    assert [r["callee_impl_hash"] for r in sequence] == [drops["partrelease"], drops["otherrelease"]]
    verified = {r["implementation_hash"] for r in results["state_mutation_checks"] if r["status"] == "VERIFIED"}
    assert {drops["partrelease"], drops["otherrelease"]} <= verified
    return sorted((r["impl_hash"], r["modular_query_hash"]) for r in results["checks"])


def execute(c, work, result, number, old=None):
    receipts = {}
    for level in (0, 3):
        for name in ("relay", "observer"):
            args = dict(package_name=name, target="linux-x86_64", optimize=bool(level))
            artifact = c.call("build_package", args)
            inputs = artifact["build_inputs"]
            receipts[name, level] = inputs
            make, value = [artifact["exports"][f"{name}.{key}"] for key in ("make", "value")]
            if name == "relay":
                left, right = [artifact["exports"]["relay." + key] for key in ("left", "right")]
                assert len(inputs["refinement_contexts"]) == 3
                code = f"""
    let mut p = llmlang_native::{make}(42,0);
    let mut r = llmlang_native::{make}(42,0);
    let q = llmlang_native::{make}(99,0);
    assert_eq!(llmlang_native::{left}(&mut p,&q), {result});
    assert_eq!(llmlang_native::{right}(&q,&mut r), {result});
    assert_eq!((p.low,p.high,q.low,q.high,r.low,r.high),(99,99,99,99,99,99));
"""
            else:
                assert {d["library"] for d in inputs["resolved_dependencies"]} == {"points", "relay"}
                code = f"""
    fn owned<T>(_: &T) {{ assert!(std::mem::needs_drop::<T>()); }}
    let p = llmlang_native::{make}();
    owned(&p);
    assert_eq!((p.left.amount,p.right.amount),(2,3));
    drop(p);
"""
            run_native_witness(work, artifact, level, name, f"""
fn main() {{
    {code}
    assert_eq!(llmlang_native::{value}().unwrap(), {number});
}}""")
            if old:
                past = old[name, level]
                assert inputs["version_hash"] == past["version_hash"]
                assert inputs["refinement_contexts"] != past["refinement_contexts"]
                if name == "observer":
                    assert inputs["imports"] == past["imports"]
                stale = dict(inputs, refinement_contexts=past["refinement_contexts"])
                err = c.call("build_package", dict(args, expected_build_inputs=stale), succeeds=False)
                assert err["code"] == "MissingDependency", err
    return receipts


def exercise(binary, work, store):
    with session(binary, work / "author", store) as c:
        base, first, old = points(c)
        middle = relay(c, base, first)
        methods = middle["identities"]
        prior = state(verify(c, middle), methods, old["replace"])
        original = publish(c, middle)
        top, ids, drops = observer(c, original)
        queries = owner(verify(c, top), drops)
        app = publish(c, top)
        previous = execute(c, work, 42, 7)
        bad = cleanup("observer", "other", ids, 0)
        bad[2]["expected_implementation"] = drops["otherrelease"]
        invalid = apply(c, opened(c, "observer"), "break", bad)
        failed = c.call("verify_workspace", scope(invalid))
        assert not failed["report"]["ok"] and any(
            r["implementation_hash"] == invalid["identities"]["otherrelease"] and r["status"] == "REJECTED"
            for r in failed["report"]["report"]["state_mutation_checks"])
        assert c.call("commit_workspace", scope(invalid), succeeds=False)["code"] == "VerificationFailed"
        pending = opened(c, "observer")
        verify(c, pending)
        # Both source fields are equal by the provider's entry invariant.
        # Change a real read as well as the returned value.
        changed = COPY.replace("source.high", "source.low").replace("return previous;", "return dest.low;")
        change = operation(base, "points", changed)
        change[2]["expected_implementation"] = old["replace"]
        api = base["identities"]
        updated = apply(c, opened(c, "points"), "replace", change
                        + scalar("lx", LINUX, "{ return 11i32; }", api["positive"], api["api"], old["lx"])
                        + scalar("darwin", MAC, WIDE, api["positive"], api["api"], old["darwin"]))
        second = publish(c, updated)
        revised = apply(c, opened(c, "relay"), "repin", [pin(second)])
        after = state(verify(c, revised), methods, updated["identities"]["replace"], "low")
        assert after.keys() == prior.keys() and all(after[k] != prior[k] for k in after)
        latest = publish(c, revised)
        assert original["version_hash"] == latest["version_hash"] and original["imports"] != latest["imports"]
        stale = c.call("commit_workspace", scope(pending), succeeds=False)
        assert stale["code"] == "Conflict", stale
        warm = verify(c, opened(c, "observer"))
        assert owner(warm, drops) == queries and queries
        for r in warm["report"]["report"]["checks"]:
            assert {r["body_procedure"], r["refinement_procedure"]} <= set(r["reused_procedures"])
        current = execute(c, work, 99, 11, previous)
    with session(binary, work / "cold", store) as c:
        for p in (second, latest, app):
            restored = c.call("import_package", dict(path=p["package_path"]))
            assert restored["version_hash"] == p["version_hash"] and restored["imports"] == p["imports"]
        assert state(verify(c, opened(c, "relay")), methods, updated["identities"]["replace"], "low") == after
        assert owner(verify(c, opened(c, "observer")), drops) == queries
        assert execute(c, work, 99, 11) == current
        print(store, latest["version_hash"], app["version_hash"], second["version_hash"])


if __name__ == "__main__":
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as directory:
            exercise(Path(sys.argv[1]).resolve(), Path(directory), backend)

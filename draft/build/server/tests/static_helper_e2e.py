"""Check exact closed helper applications in ADR-062 constructors."""
import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from static_certificate_scope import check_construction, git_recovery, tables
from static_initializer import constructor, initialize, layouts, slot
from static_result_e2e import OWNER, prepare
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import session


def helper(step, limit, body=None):
    return [{"op": "put_contract", "id": "inc", "rules": [
                {"kind": "requires", "predicate": f"x <= {limit}"},
                {"kind": "ensures", "predicate": f"result == x + {step}"}]},
            {"op": "put_function", "id": "bump",
             "signature": "(x: U8) -> U8", "canonical_body": body or f"{{ return x + {step}u8; }}",
             "provided_contract": local("inc")}]


def call(helper, arg):
    return f'call("{helper["bump"]}", "{helper["inc"]}", {arg})'


def fields(h, step):
    # Both versions return the same fields. Even the invariant proof must
    # track the new constructor and its exact helper.
    n = call(h, call(h, f"{42 - 2 * step}u8"))
    other = call(h, f"{5 - step}u8")
    return f"n: {n}, other: {other}"


def inspect(client, workspace, selected, generated, phase, package=None):
    result = verify(client, workspace)
    report = result["report"]["report"]
    stats = result["cache_stats"]
    counts = {"first": (4, 1), "warm": (0, 0), "change": (3, 1),
              "cold": (5, 1), "restart": (0, 0), "damaged": (7, 1)}
    assert (stats["direct_z3_checks_started"], stats["boogie_batches_started"]) == counts[phase], stats
    assert stats["certificates"] == {"generated": len(generated), "replayed": len(selected) - len(generated)}
    checks = report["record_result_checks"]
    assert len(report["state_construction_checks"]) == len(selected)
    proofs = []
    for ids in selected:
        init = ids["init"]
        body, = [r for r in checks if r["implementation_hash"] == init and r["kind"] == "body_conformance"]
        assert body["status"] == "VERIFIED" and body["contract_hash"] == ids["claim"]
        pre = [r for r in checks if r["implementation_hash"] == init and r["kind"] == "callee_precondition"]
        site, = pre
        assert site["status"] == "VERIFIED" and site["callee_impl_hash"] == ids["bump"]
        assert site["contract_hash"] == ids["inc"] and site["closed_arguments"] == ids["arguments"]
        state, = [r for r in report["state_construction_checks"] if r["implementation_hash"] == init]
        assert state["status"] == "VERIFIED" and state["solver_check"] == (init in generated)
        if init in generated:
            assert "verification_run_reuse" not in state
        if package:
            hit = state["verification_run_reuse"]
            assert hit["source"] == "package" and hit["certificate_rechecked"]
            run = package["verification_runs"][hit["run_id"]]
            assert run["certificate"] == state["checked_certificate"]
            assert package["verification_obligations"][run["obligationHash"]]["callerImplHash"] == init
        proof, _, _ = check_construction(ids, workspace["manifest"], state, init in generated, 42, 5)
        if "dag" in ids:
            proof["dag"] = ids["dag"]
        proofs.append(dict(proof, helper=ids["bump"], required=ids["inc"], slot=ids["counter"]))
    return proofs


def check_history(package, ids):
    obligations = list(package["verification_obligations"].values())

    def verified(kind, owner):
        row, = [r for r in obligations if r["kind"] == kind and r["callerImplHash"] == owner]
        runs = [r for r in package["verification_runs"].values() if r["obligationHash"] == row["obligationHash"]]
        assert runs and all(r["status"] == "VERIFIED" for r in runs)
        return row

    verified("body_conformance", ids["bump"])
    verified("body_conformance", ids["init"])
    verified("structure_contract_check", ids["init"])
    edge = verified("call_compatibility", ids["init"])
    assert edge["calleeImplHash"] == ids["bump"]
    assert edge["callerRequiredContractHash"] == ids["inc"]
    assert package["functions"][ids["bump"]]["providedContractHash"] == ids["inc"]
    text = package["functions"][ids["init"]]["canonicalBody"]
    assert text.count(f'call("{ids["bump"]}", "{ids["inc"]}", ') == 3


def refusals(binary, root, store):
    with session(binary, root / "invalid", store) as client:
        w, ids = prepare(client)

        def reject(key, fields):
            operation = constructor(ids, fields)
            error = client.call("apply_change_set", {**scope(w), "idempotency_key": key,
                                "operations": [operation]}, succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
            return error["message"]

        w = apply(client, w, "bounded", *helper(1, 40))
        narrow = w["identities"]
        # The inner invocation is valid. Its result violates the outer precondition
        # even though both additions fit and the final projected state is correct.
        assert "precondition" in reject("outer", fields(narrow, 1))
        w = apply(client, w, "correct", *helper(1, 41))
        good = w["identities"]
        test = fields(good, 1)
        assert "precondition" in reject("last", test.replace("4u8)", "42u8) - 38u8"))
        reject("width", test.replace("40u8", "40u16"))
        reject("overflow", test.replace("40u8", "255u8 + 1u8 - 216u8"))
        reject("wrong-required", test.replace(good["inc"], narrow["inc"]))
        reject("wrong-provider", test.replace(good["bump"], narrow["bump"]))
        reject("missing", test.replace(good["bump"], "0" * 64))
        reject("global", test.replace("40u8", "counter.n"))
        reject("allocate", test.replace("40u8", "allocate()"))
        reject("loop", test.replace("40u8", "loop {}"))
        reject("foreign", test.replace("40u8", "unsafe { vendor::read() }"))
        reject("no-argument", test.replace(", 40u8", ""))
        platform = dict(helper(1, 41)[1], provided_contract=good["inc"], arch="x86_64", os="linux")
        w = apply(client, w, "platform", platform)
        reject("platform-call", test.replace(good["bump"], w["identities"]["bump"]))
        other = dict(platform, arch="", os="", signature="(x: U16) -> U16",
                     canonical_body="{ return x + 1u16; }")
        w = apply(client, w, "different-signature", other)
        reject("wrong-signature", test.replace(good["bump"], w["identities"]["bump"]))
        w = apply(client, w, "weak-bound", *helper(1, 255))
        reject("non-total", fields(w["identities"], 1))
        w = apply(client, w, "false-result", helper(1, 41, "{ return x + 2u8; }")[1] |
                  {"provided_contract": good["inc"]})
        wrong = w["identities"]["bump"]
        reject("unsupported-body", test.replace(good["bump"], wrong))
        result = client.call("verify_workspace", scope(w))
        assert not result["report"]["ok"]
        client.call("commit_workspace", scope(w), succeeds=False)


def dag_refusals(binary, root, store):
    with session(binary, root / "bad-chain", store) as client:
        w, ids = prepare(client)

        def make(name, step, limit, expression=None):
            nonlocal w
            body = "{ return " + expression + "; }" if expression else None
            w = apply(client, w, name, *helper(step, limit, body))
            return w["identities"]

        def reject(key, h):
            # All calls below would fit at the actual constructor arguments.
            # A leaf or wrapper can still fail elsewhere in its declared domain.
            fields = "n: " + call(h, "40u8") + ", other: 5u8"
            error = client.call("apply_change_set", {**scope(w), "idempotency_key": key,
                                "operations": [constructor(ids, fields)]}, succeeds=False)
            assert "unsupported closed constructor helper" in error["message"], error

        leaf = make("leaf", 1, 41)
        # At x = 41 the inner result is 42, too large for the second call.
        twice = make("wide", 2, 41, call(leaf, call(leaf, "x")))
        reject("invalid-second-use", twice)
        failed = client.call("verify_workspace", scope(w))
        assert not failed["report"]["ok"]
        client.call("commit_workspace", scope(w), succeeds=False)

        unsafe = make("overflow", 1, 255)
        reject("unsafe-leaf", make("unsafe-wrapper", 2, 40, call(unsafe, "x") + " + 1u8"))
        wrong = make("wrong", 1, 41, "x + 2u8")
        reject("wrong-leaf", make("wrong-wrapper", 2, 40, call(wrong, "x") + " + 1u8"))
        reject("wrong-result", make("wrapper-claim", 3, 40, call(leaf, "x") + " + 1u8"))
        reject("intermediate", make("unchecked-range", 2, 254, call(leaf, "x") + " + 1u8"))
        other = make("other", 1, 40)
        swapped = dict(leaf, inc=other["inc"])
        mismatch = helper(2, 40, "{ return " + call(swapped, "x") + " + 1u8; }")
        error = client.call("apply_change_set", {**scope(w), "idempotency_key": "mismatch",
                            "operations": mismatch}, succeeds=False)
        assert "nonidentical required contract" in error["message"], error

        # Exercise both ordinary record_result boundaries before static selection.
        w = apply(client, w, "signed", {"op": "put_structure", "id": "state",
                  "name": OWNER + ".Signed", "parents": [], "copy_policy": "copyable",
                  "fields": [{"name": k, "type": "I8"} for k in ("n", "other")]}, *layouts())
        signed = dict(ids, state=w["identities"]["state"])
        error = client.call("apply_change_set", {**scope(w), "idempotency_key": "signed-result",
                            "operations": [constructor(signed, "n: 42i8, other: 5i8")]}, succeeds=False)
        assert "unsigned literal projection" in error["message"], error
        w = apply(client, w, "wrapper", {"op": "put_structure", "id": "state",
                  "name": OWNER + ".Wrapper", "parents": [], "copy_policy": "copyable",
                  "fields": [{"name": "pair", "type": {"struct_impl_hash": ids["state"]}}]})
        outer = dict(ids, state=w["identities"]["state"])
        nested = "pair: Record_" + ids["state"] + " { n: 42u8, other: 5u8 }"
        error = client.call("apply_change_set", {**scope(w), "idempotency_key": "nested-result",
                            "operations": [constructor(outer, nested)]}, succeeds=False)
        assert "empty function contract" in error["message"], error


def diamond(client, workspace, bound):
    """Reauthor the exact callers after changing only the leaf precondition."""
    def make(name, increment, limit, expression=None):
        nonlocal workspace
        body = None if expression is None else "{ return " + expression + "; }"
        workspace = apply(client, workspace, f"{name}-{bound}", *helper(increment, limit, body))
        return workspace["identities"]

    leaf = make("leaf", 1, bound)
    left = make("left", 2, 247, call(leaf, "x") + " + 1u8")
    right = make("right", 3, 246, call(leaf, "x + 2u8"))
    top = make("top", 5, 244, call(right, call(left, "x")))
    return workspace, dict(top, dag=dict(leaf=leaf, left=left, right=right, top=top))


def check_diamond(package, ids):
    data = ids["dag"]
    obligations = list(package["verification_obligations"].values())
    runs = list(package["verification_runs"].values())
    for name, children in {"top": ("left", "right"), "left": ("leaf",),
                           "right": ("leaf",), "leaf": ()}.items():
        owner = data[name]["bump"]
        assert package["functions"][owner]["providedContractHash"] == data[name]["inc"]
        rows = [o for o in obligations if o["callerImplHash"] == owner]
        assert len([o for o in rows if o["kind"] == "body_conformance"]) == 1
        edges = [o for o in rows if o["kind"] == "call_compatibility"]
        assert len(edges) == len(children)
        assert {(r["calleeImplHash"], r["callerRequiredContractHash"]) for r in edges} == {
            (data[c]["bump"], data[c]["inc"]) for c in children}
        for row in rows:
            hits = [r for r in runs if r["obligationHash"] == row["obligationHash"]]
            assert hits and all(r["status"] == "VERIFIED" for r in hits)


def exercise(binary, root, store, damage, dag=False):
    if dag:
        dag_refusals(binary, root, store)
    else:
        refusals(binary, root, store)
    with session(binary, root / "source", store) as client:
        w, ids = prepare(client)
        if dag:
            w, chain = diamond(client, w, 248)
            ids.update(chain)
        else:
            w = apply(client, w, "first-helper", *helper(1, 41))
            ids.update(w["identities"])
        w, first = initialize(client, w, ids, fields(ids, 5 if dag else 1))
        ids.update(w["identities"], init=first, arguments=[32, 37, 0] if dag else [40, 41, 4])
        w = apply(client, w, "shared", slot(ids, first, "shared"))
        original = inspect(client, w, [ids], {first}, "first")
        assert inspect(client, w, [ids], set(), "warm") == original
        old = publish(client, w)
        before = tables(client)
        check_history(before, ids)
        w = client.call("open_workspace", {"package_name": OWNER})
        if dag:
            check_diamond(before, ids)
            w, chain = diamond(client, w, 249)
            changed = {**ids, **chain}
        else:
            w = apply(client, w, "second-helper", *helper(2, 40))
            changed = {**ids, **w["identities"]}
        w, second = initialize(client, w, changed, fields(changed, 5 if dag else 2), previous=ids["counter"])
        changed.update(w["identities"], init=second, arguments=[32, 37, 0] if dag else [38, 40, 3])
        assert first != second and ids["counter"] != changed["counter"]
        expected = [ids, changed]
        evidence = inspect(client, w, expected, {second}, "change")
        assert evidence[:1] == original and evidence[0]["query"] != evidence[1]["query"]
        updated = publish(client, w)
        assert old["version_hash"] != updated["version_hash"]
        after = tables(client)
        assert before["functions"].items() <= after["functions"].items()
        assert len(after["versions"]) == 1 and ids["counter"] not in after["static_variables"]
        assert len(after["static_variables"]) == sum("certificate" in r for r in after["verification_runs"].values()) == 2
        for identity in expected:
            check_history(after, identity)
        assert before["functions"][ids["bump"]]["bodyHash"] != after["functions"][changed["bump"]]["bodyHash"]
        assert after["functions"][first]["bodyHash"] != after["functions"][second]["bodyHash"]
        if dag:
            for identity in expected:
                check_diamond(after, identity)
            for name, prior in ids["dag"].items():
                new = changed["dag"][name]
                assert prior["bump"] != new["bump"]
                assert (prior["inc"] == new["inc"]) == (name != "leaf")
                bodies = [after["functions"][r["bump"]]["bodyHash"] for r in (prior, new)]
                assert (bodies[0] == bodies[1]) == (name == "leaf")
        clean = git_recovery(root, updated)
    for restart in (False, True):
        with session(binary, root / "target", store) as client:
            if not restart:
                loaded = client.call("import_package", {"path": str(clean / OWNER)})
                assert loaded["version_hash"] == updated["version_hash"]
            assert tables(client) == after
            w = client.call("open_workspace", {"package_name": OWNER})
            assert inspect(client, w, expected, set(), "restart" if restart else "cold", after) == evidence
            assert inspect(client, w, expected, set(), "warm", after) == evidence
            if restart:
                built = client.call("build_package", {"package_name": OWNER, "target": "linux-x86_64"})
                assert subprocess.run([built["artifact"]]).returncode == 9
    bad = root / "bad"
    subprocess.run([damage, clean / OWNER, bad], check=True)
    with session(binary, root / "repair", store) as client:
        client.call("import_package", {"path": str(bad)})
        w = client.call("open_workspace", {"package_name": OWNER})
        assert inspect(client, w, expected, {first, second}, "damaged") == evidence
    return dict(previous=old["version_hash"], current=updated["version_hash"], projections=evidence)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--damage", type=Path, required=True)
    parser.add_argument("--dag", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        a, b = [exercise(args.binary.resolve(), Path(tmp) / store, store, args.damage, args.dag) for store in ("file", "sqlite")]
        assert a == b
        print(json.dumps(a, sort_keys=True, indent=2))

"""Replay failing ordinary public calls separately from selected provider proofs."""
from pathlib import Path
import sys

from mcp_e2e import scope
from unified_cycle_e2e import verify, publish
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import opened, pin
from unified_scalar_slots_e2e import export

SIG = "(x: U32, y: U32) -> U32"


def contract(name, post, pre=None):
    rules = [dict(kind="ensures", predicate=post)]
    if pre:
        rules.append(dict(kind="requires", predicate=pre))
    return dict(op="put_contract", id=name, rules=rules)


PUBLIC = contract("bound", "result == x", "x > y")
TRUE = contract("correct", "result == y", "y > x")
FALSE = contract("wrong", "result == x", "y > x")
UNGUARDED = contract("unguarded", "result == y")


def change(c, ws, key, *ops):
    return c.call("apply_change_set", dict(**scope(ws), idempotency_key=key, operations=ops))


def caller(c, who, pub, contract, args):
    required = export("pairs", "pick", "x", "bound", SIG)[1]
    ws = change(c, create(c, who), "retain", PUBLIC, required, pin(pub))
    return change(c, ws, "forward", contract,
                  *export(who, "check", f"pairs::pick({args})", contract["id"], SIG))


def failure(c, ws, provider, implementation, pre):
    reply = c.call("verify_workspace", scope(ws))
    gate = reply["dependency_upgrade"]
    assert gate["ok"] and not gate["failures"]
    edge, = gate["checks"]
    assert edge["status"] == "VERIFIED" and edge["impl_hash"] == implementation
    assert edge["candidate_version"] == provider["version_hash"]
    report = reply["report"]
    assert report["code"] == "VerificationFailed" and not report["ok"]
    witness, = report["report"]["checks"][0]["body_counterexamples"]
    failure_row, = reply["failures"]
    assert failure_row["provider_contexts"] == [edge["verification_context_hash"]]
    assert failure_row["evidence"] == witness
    assert report["report"]["status"] == "REJECTED"
    assert witness["status"] == "confirmed-contract" and "observed_outcome" not in witness
    assert witness["kind"] == ("callee-precondition" if pre else "body-postcondition")
    call = witness["invalid_call" if pre else "public_call"]
    assert call["interface_hash"] == edge["required_interface_hash"]
    assert call["required_contract_hash"] == edge["required_contract_hash"]
    x, y = (witness["arguments"][k] for k in ("x", "y"))
    assert 0 <= x < 2**32 and 0 <= y < 2**32
    assert call["arguments"] == dict(x=y, y=x)
    if pre:
        assert y <= x and "contract_outcome" not in witness
    else:
        assert y > x and witness["contract_outcome"] == dict(value=y, error=None)
    assert c.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"
    return call["callee"], edge["verification_context_hash"]


def test(binary, root, store):
    state = root / store
    with session(binary, state, store) as c:
        fn, api, bind = export("pairs", "pick", "x", "bound", SIG)
        weak = contract("weak", "result >= x")
        floor = export("pairs", "floor", "x", "weak", SIG)
        w = change(c, create(c, "pairs"), "initial", PUBLIC, fn, api, bind, weak, *floor)
        ids = w["identities"]
        verify(c, w)
        pub = publish(c, w)
        good = caller(c, "good", pub, TRUE, "y, x")
        verify(c, good)
        publish(c, good)
        request = dict(package_name="good", target="linux-x86_64", optimize=False)
        before = c.call("build_package", request)["build_inputs"]
        # The implementation happens to return x. Its public lower bound alone
        # cannot justify an exact result or a concrete projected outcome.
        weak_ws = change(c, create(c, "weakclient"), "retain", weak, floor[1], pin(pub))
        weak_ws = change(c, weak_ws, "call", UNGUARDED, *export(
            "weakclient", "exact", "pairs::floor(y, x)", "unguarded", SIG))
        rejected = c.call("verify_workspace", scope(weak_ws))["report"]
        assert not rejected["ok"] and rejected["report"]["status"] == "UNKNOWN"
        example, = rejected["report"]["checks"][0]["body_counterexamples"]
        assert example["status"] == "unconfirmed" and "contract_outcome" not in example
        assert c.call("commit_workspace", scope(weak_ws), succeeds=False)["code"] == "VerificationFailed"
        negative = caller(c, "badpost", pub, FALSE, "y, x")
        alias, context = failure(c, negative, pub, ids["pick"], False)
        failure(c, caller(c, "badpre", pub, UNGUARDED, "y, x"), pub, ids["pick"], True)
        updated = change(c, opened(c, "pairs"), "equivalent",
                         dict(fn, canonical_body="{ let value = x; return value; }", provided_contract=ids["bound"]),
                         dict(bind, interface=ids["pick_api"], expected_implementation=ids["pick"]))
        impl = updated["identities"]["pick"]
        assert impl != ids["pick"]
        verify(c, updated)
        replacement = publish(c, updated)
        repinned = change(c, opened(c, "good"), "repin", pin(replacement))
        verify(c, repinned)
        publish(c, repinned)
        bad = change(c, negative, "repin", pin(replacement))
        same, updated_context = failure(c, bad, replacement, impl, False)
        assert same == alias and updated_context != context
        stale = c.call("build_package", dict(request, expected_build_inputs=before), succeeds=False)
        assert stale["code"] == "MissingDependency", stale
        print(store, "public alias", alias, "selected contexts", context, updated_context, flush=True)
    with session(binary, state, store) as c:
        verify(c, opened(c, "good"))
        # A fabricated required guarantee cannot act as a caller premise,
        # even when the current selected provider has a genuine body proof.
        forged = contract("bound", "result == y", "x > y")
        ws = change(c, create(c, "forged"), "retain", forged, api, pin(replacement))
        ws = change(c, ws, "call", FALSE, *export("forged", "claim", "pairs::pick(y, x)", "wrong", SIG))
        preview = c.call("verify_workspace", scope(ws))
        assert not preview["dependency_upgrade"]["ok"] and not preview["report"]["ok"]
        rejected, = preview["dependency_upgrade"]["failures"]
        assert rejected["required_interface_hash"] != rejected["candidate_interface_hash"]
        assert rejected["impl_hash"] == impl and not preview["report"]["report"]["checks"]
        assert c.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"
        swapped = caller(c, "swapped", replacement, TRUE, "x, y")
        failed = c.call("verify_workspace", scope(swapped))["report"]
        assert not failed["ok"] and failed["report"]["status"] == "REJECTED"
        witness, = failed["report"]["checks"][0]["body_counterexamples"]
        assert witness["status"] == "confirmed-contract" and witness["kind"] == "callee-precondition"
        assert witness["arguments"] == witness["invalid_call"]["arguments"]
        assert witness["arguments"]["y"] > witness["arguments"]["x"]
        print(store, "swapped operands refused after restart")
        assert c.call("commit_workspace", scope(swapped), succeeds=False)["code"] == "VerificationFailed"


if __name__ == "__main__":
    server, work = (Path(a).resolve() for a in sys.argv[1:])
    if not __debug__ or work.exists():
        raise SystemExit("requires assertions and fresh state")
    work.mkdir(parents=True)
    for backend in ("file", "sqlite"):
        test(server, work, backend)

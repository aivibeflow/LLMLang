"""ADR-070 closed poll, stackful tail and checked callback boundaries over HTTP MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session
from unified_scheduling_effects_e2e import ZERO, WIDE, TARGET, rule, reject
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

VERSION = dict(op="set_version", version="1", expected_version=None)
WAIT = "effects { allows_up_to(coroutine_wait) forbids(kernel_entry) }"
ALL = "effects { allows_up_to(thread_block) }"
ASYNC = "async (value: I64) -> I64"
SYNC = "(value: I32) -> I32"


def contract(name, text):
    rules = [] if text is None else [rule(text)]
    rules.append(dict(kind="ensures", predicate="result == value"))
    return dict(op="put_contract", id=name, rules=rules)


def export(owner, signature, body, spec):
    return [dict(op="put_function", id="work", signature=signature, canonical_body=body,
                 provided_contract=spec),
            dict(op="put_interface", id="api", name=owner+".work", signature=signature,
                 public_contract=spec),
            dict(op="bind", interface=local("api"), implementation=local("work"),
                 expected_implementation=None, **TARGET)]


def computation(c, name, limit):
    w = apply(c, create(c, name), "leaf", VERSION, contract("zero", ZERO),
              dict(op="put_function", id="leaf", signature=ASYNC,
                   canonical_body="{ return value; }", provided_contract=local("zero")))
    ids = w["identities"]
    body = (f'{{ let pending = call("{ids["leaf"]}", "{ids["zero"]}", value); '
            'let moved = pending; return moved.await; }')
    return apply(c, w, "poll", contract("bound", limit), *export(name, ASYNC, body, local("bound")))


def provider(c):
    ops = export("producer", SYNC, "{ return value; }", local("strict"))
    ops[1]["public_contract"] = local("wide")
    return apply(c, create(c, "producer"), "provider", VERSION,
                 contract("strict", ZERO), contract("wide", WIDE), *ops)


def callback(c, name, pub, limit, retained=WIDE):
    w = apply(c, create(c, name), "retain", VERSION, contract("required", retained),
              dict(op="put_contract", id="plain", rules=[]), contract("limit", limit),
              dict(op="put_import", library="producer", type="native_package", version=pub["version_hash"]),
              dict(op="put_interface", id="need", name="producer.work", signature=SYNC,
                   public_contract=local("required")))
    ids = w["identities"]
    sig = f'(x: I32, cb: Callable<{SYNC}, "{ids["required"]}">) -> I32'
    invoke = apply(c, w, "consumer", dict(op="put_function", id="invoke", signature=sig,
                   canonical_body="{ cb(x) }", provided_contract=ids["plain"]))
    text = f'{{ call("{invoke["identities"]["invoke"]}", "{ids["plain"]}", value, |v| producer::work(v)) }}'
    return apply(c, invoke, "wrapper", *export(name, SYNC, text, ids["limit"]))


def direct(c, name, own, required, outer):
    w = apply(c, create(c, name), "target", VERSION, contract("target", own),
              contract("required", required), dict(op="put_contract", id="plain", rules=[]),
              dict(op="put_function", id="leaf", signature=SYNC, canonical_body="{ return value; }",
                   provided_contract=local("target")))
    ids = w["identities"]
    sig = f'(x: I32, cb: Callable<{SYNC}, "{ids["required"]}">) -> I32'
    stage = apply(c, w, "consumer", dict(op="put_function", id="invoke", signature=sig,
                  canonical_body="{ cb(x) }", provided_contract=ids["plain"]))
    text = (f'{{ call("{stage["identities"]["invoke"]}", "{ids["plain"]}", value, '
            f'|v| call("{ids["leaf"]}", "{ids["required"]}", v)) }}')
    return apply(c, stage, "bind", *export(name, SYNC, text, ids[outer]))


def tail(c, name, pub, own, retained):
    return apply(c, create(c, name), "tail", VERSION, contract("required", retained), contract("own", own),
                 dict(op="put_import", library="producer", type="native_package", version=pub["version_hash"]),
                 dict(op="put_interface", id="need", name="producer.work", signature=SYNC,
                      public_contract=local("required")),
                 *export(name, SYNC + " effects(suspends)", "{ return producer::work(value); }", local("own")))


def controls(c, pub):
    reject(c, direct(c, "localbad", WIDE, ZERO, "plain"), "kernel_entry")
    reject(c, callback(c, "unknown", pub, ZERO, None), "missing bound")
    reject(c, callback(c, "blocking", pub, "effects { forbids(thread_block) }", ALL), "thread_block")
    reject(c, computation(c, "tight", ZERO), "coroutine_wait")
    reject(c, callback(c, "narrow", pub, ZERO), "kernel_entry")
    reject(c, callback(c, "wrong", pub, ZERO, ZERO), "kernel_entry")
    stale = create(c, "stale")
    error = c.call("apply_change_set", dict(**scope(stale), idempotency_key="stale", operations=[
        dict(op="put_import", library="producer", type="native_package", version="a"*64)]), succeeds=False)
    assert error["code"] == "MissingDependency", error
    reject(c, tail(c, "nobound", pub, ALL, None), "missing bound")
    reject(c, tail(c, "tooquiet", pub, ZERO, WIDE), "kernel_entry")
    reject(c, tail(c, "privateonly", pub, ALL, ZERO), "kernel_entry")
    reject(c, tail(c, "blocktail", pub, ALL, ALL), "thread_block")
    base = apply(c, create(c, "unsupported"), "init", VERSION, contract("required", WIDE),
                 dict(op="put_import", library="producer", type="native_package", version=pub["version_hash"]),
                 dict(op="put_interface", id="need", name="producer.work", signature=SYNC,
                      public_contract=local("required")))
    for index, (body, reason) in enumerate((
        ("{ let pending = producer::work(value); return pending; }", "admitted fiber boundary"),
        ("{ task_fiber_cancel_current(); return producer::work(value); }", "expected let, return, or if"),
        ("{ return producer::work(value + 1i32); }", "admitted fiber boundary"),
        ("{ return producer::work(value).await; }", "unsupported scalar expression"),
    )):
        ops = export("unsupported", SYNC + " effects(suspends)", body, base["identities"]["required"])
        error = c.call("apply_change_set", dict(**scope(base), idempotency_key=f"negative{index}",
                       operations=ops), succeeds=False)
        assert reason in error["message"], error
    # Implicit release cannot impose an ordinary precondition.
    from unified_parent_cleanup import cleanup, declaration
    parts = declaration("clean", "part", "amount")
    parts[1]["cleanup"] = "release"
    base = apply(c, create(c, "clean"), "base",
                 dict(op="put_contract", id="plain", rules=[rule(ZERO), dict(kind="requires", predicate="true")]), *parts)
    error = c.call("apply_change_set", dict(**scope(base), idempotency_key="cleanup",
                   operations=cleanup("clean", "part", base["identities"], 4)), succeeds=False)
    assert "record mutation requires" in error["message"], error


def execute(root, built, name, level):
    assert built["verification_status"] == "unchecked"
    symbol = built["exports"][name + ".work"]
    if name == "poller":
        code = """
use std::{future::Future, task::{Poll, Context, Waker}};
fn main() {
    drop(work(3));  // Cold cancellation only releases Copy captures.
    let mut cx = Context::from_waker(Waker::noop());
    for value in [i64::MIN, 0, i64::MAX] {
        let mut f = std::pin::pin!(work(value));
        assert_eq!(f.as_mut().poll(&mut cx), Poll::Ready(Ok(value)));
    }
}
"""
    elif name == "fiber":
        code = "fn main() { for value in [i32::MIN, 0, i32::MAX] { assert_eq!(work(value), Some(Ok(value))); } }"
    else:
        code = "fn main() { for value in [i32::MIN, 0, i32::MAX] { assert_eq!(work(value), Ok(value)); } }"
    run_native_witness(root, built, level, name, f"use llmlang_native::{symbol} as work;\n" + code)


def run(binary, root, store):
    expected = {}
    with session(binary, root / "source", store) as c:
        w = computation(c, "poller", WAIT)
        proof = verify(c, w)["dependency_upgrade"]
        assert len(proof["feature_contexts"]) == 2
        poller = publish(c, w)
        p = provider(c)
        verify(c, p)
        pub = publish(c, p)
        wrap = callback(c, "wrapper", pub, WIDE)
        selected = verify(c, wrap)["dependency_upgrade"]
        check, = selected["checks"]
        assert check["call_site"] == "/canonical_body/body/callback"
        assert check["candidate_version"] == pub["version_hash"]
        assert check["candidate_contract_hash"] == p["identities"]["wide"]
        assert check["provided_contract_hash"] == p["identities"]["strict"]
        assert check["feature_context"] in selected["feature_contexts"]
        wrapped = publish(c, wrap)
        local_call = direct(c, "localok", ZERO, WIDE, "required")
        local_proof = verify(c, local_call)["dependency_upgrade"]
        local_pub = publish(c, local_call)
        f = tail(c, "fiber", pub, ALL, WIDE)
        tail_proof = verify(c, f)["dependency_upgrade"]
        edge, = tail_proof["checks"]
        assert edge["call_site"] == "/canonical_body/body/statements/0/value"
        assert edge["required_contract_hash"] == f["identities"]["required"]
        assert edge["candidate_version"] == pub["version_hash"]
        assert edge["candidate_contract_hash"] == p["identities"]["wide"]
        assert edge["provided_contract_hash"] == p["identities"]["strict"]
        assert edge["feature_context"] in tail_proof["feature_contexts"]
        fiber = publish(c, f)
        controls(c, pub)
        for package, report in ((poller, proof), (wrapped, selected), (local_pub, local_proof), (fiber, tail_proof)):
            name = package["package_name"]
            req = dict(package_name=name, target="linux-x86_64", expected_version_hash=package["version_hash"])
            inputs = c.call("build_package", req)["build_inputs"]
            assert inputs["feature_contexts"] == report["feature_contexts"]
            expected[name] = req, inputs
    with session(binary, root / "clean", store) as c:
        for package in (poller, pub, wrapped, local_pub, fiber):
            name = package["package_name"]
            restored = c.call("import_package", dict(path=str(clean_git_package(root / name, package))))
            assert restored["version_hash"] == package["version_hash"] and restored["imports"] == package["imports"]
    with session(binary, root / "clean", store) as c:
        rows = c.call("inspect_spg", dict(package_name="poller", mode="raw"))["tables"]["contract_rules"]
        assert {r["predicate"]["schedulingEffects"]["allowedMask"] for r in rows.values()
                if r["kind"] == "scheduling_effects"} == {0, 6}
        for name, (request, inputs) in expected.items():
            stale = dict(inputs, feature_contexts=inputs["feature_contexts"][1:])
            denied = c.call("build_package", dict(request, expected_build_inputs=stale), succeeds=False)
            assert denied["code"] == "MissingDependency", denied
            for level in (0, 3):
                built = c.call("build_package", dict(request, optimize=bool(level)))
                assert built["build_inputs"]["feature_contexts"] == inputs["feature_contexts"]
                execute(root, built, name, level)
            print(store, name, request["expected_version_hash"], "O0/O3 UNCHECKED")
    return {k: (r, i["feature_contexts"]) for k, (r, i) in expected.items()}


if __name__ == "__main__":
    results = []
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as folder:
            results.append(run(Path(sys.argv[1]).resolve(), Path(folder), backend))
    assert results[0] == results[1]

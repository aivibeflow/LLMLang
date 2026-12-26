"""Exact async calls, scalar outcome verification and native completion observation."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import scope
from unified_cycle_e2e import publish
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_vector_e2e import run_native_witness

NAME = "cooperate"
SYNC = "(value: I64) -> I64"
ASYNC = "async " + SYNC


def definitions(name, signature, source, contract):
    ops = public_function(NAME, name, signature, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = contract
    return ops


def direct(pin, contract, value="value"):
    return f'call("{pin}", "{contract}", {value})'


def author(client):
    w = apply(client, create(client, NAME), "init", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "same", "rules": [{"kind": "ensures", "predicate": "result == value"}]},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_contract", "id": "add", "rules": [
            {"kind": "ensures", "predicate": "result == value + 1"},
            {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
        ]},
        {"op": "put_contract", "id": "sign", "rules": [{"kind": "ensures", "predicate": "result == (value >= 0)"}]},
    ])
    same, plain, sign = (w["identities"][key] for key in ("same", "plain", "sign"))
    add = w["identities"]["add"]
    pins = {}
    for name, signature, body in [
        ("sync_value", SYNC, "{ return value; }"),
        ("cold", ASYNC, "{ return value; }"),
    ]:
        w = apply(client, w, name, definitions(name, signature, body, same))
        pins[name] = w["identities"][name]
    cold = direct(pins["cold"], same)
    sync = direct(pins["sync_value"], same)
    body = f'{{ let observed = {cold}.await; return {direct(pins["sync_value"], same, "observed")}; }}'
    w = apply(client, w, "middle", definitions("middle", ASYNC, body, same))
    pins["middle"] = w["identities"]["middle"]
    outer = f'{{ return {direct(pins["middle"], same)}.await; }}'
    w = apply(client, w, "outer", definitions("outer", ASYNC, outer, same))
    pins["outer"] = w["identities"]["outer"]
    compare = (f'{{ let first = {direct(pins["outer"], same)}.await; '
               f'let second = {direct(pins["outer"], same, "first")}.await; return second >= 0i64; }}')
    w = apply(client, w, "compare", definitions("compare", "async (value: I64) -> Bool", compare, sign))
    pins["compare"] = w["identities"]["compare"]
    increment = f'{{ let answer = {cold}.await; return answer + 1i64; }}'
    w = apply(client, w, "increment", definitions("increment", ASYNC, increment, add))
    pins["increment"] = w["identities"]["increment"]
    forward = f'{{ return {direct(pins["increment"], add)}.await; }}'
    w = apply(client, w, "forward", definitions("forward", ASYNC, forward, add))
    pins["forward"] = w["identities"]["forward"]
    stored = (f'{{ let first = {cold}; let second = {direct(pins["outer"], same, "7i64")}; '
              'let other = second.await; return first.await; }')
    captured = f'{{ let held = {direct(pins["cold"], same, "value + 1i64")}; return held.await; }}'
    deferred = f'{{ let held = {direct(pins["increment"], add)}; let before = {sync}; return held.await; }}'
    for key, source, contract in [("stored", stored, same), ("captured", captured, add), ("deferred", deferred, add)]:
        w = apply(client, w, key, definitions(key, ASYNC, source, contract))
        pins[key] = w["identities"][key]
    move = f"{{ let pending = {cold}; let moved = pending; return moved.await; }}"
    split = (f"{{ let pending = {cold}; if value >= 0i64 {{ let moved = pending; return moved.await; }} "
             "else { return pending.await; } }")
    join = (f"{{ let pending = {cold}; let remaining = {direct(pins['outer'], same)}; "
            "if value >= 0i64 { let left = pending; let one = left.await; } "
            "else { let two = pending.await; } return remaining.await; }")
    early = (f"{{ let pending = {cold}; if value >= 0i64 {{ return pending.await; }} "
             "let moved = pending; return moved.await; }")
    local = (f"{{ if value >= 0i64 {{ let held = {cold}; return held.await; }} "
             f"else {{ let other = {direct(pins['outer'], same)}; return other.await; }} }}")
    for key, source in [("transfer", move), ("split", split), ("joined", join),
                        ("early", early), ("local_branch", local)]:
        w = apply(client, w, key, definitions(key, ASYNC, source, same))
        pins[key] = w["identities"][key]
    guarded = (f"{{ let pending = {cold}; if value >= 0i64 {{ let pos = pending.await; return pos >= 0i64; }} "
               "else { let moved = pending; let neg = moved.await; return neg == 0i64; } }")
    w = apply(client, w, "guarded", definitions("guarded", "async (value: I64) -> Bool", guarded, sign))
    pins["guarded"] = w["identities"]["guarded"]
    refusals = {}
    for key, signature, source in [
        ("partial", ASYNC, join.replace("let two = pending.await;", "let two = value;")),
        ("moved_twice", ASYNC, move.replace("return moved.await;", "let next = pending; return moved.await;")),
        ("branch_duplicate", ASYNC, split.replace("return moved.await;", "return pending.await;")),
        ("branch_drop", ASYNC, split.replace("return pending.await;", "return value;")),
        ("stale_branch", ASYNC, local.replace(same, plain)),
        ("borrow", ASYNC, move.replace("= pending;", "= &pending;")),
        ("abi_param", "async (held: ComputationI64) -> I64", "{ return held.await; }"),
        ("abi_factory", "(value: I64) -> ComputationI64", f"{{ return {cold}; }}"),
        ("parameter", "async (held: Computation<I64>) -> I64", "{ return held.await; }"),
        ("factory", "(value: I64) -> Computation<I64>", f"{{ return {cold}; }}"),
        ("duplicate", ASYNC, f"{{ let held = {cold}; let one = held.await; return held.await; }}"),
        ("annotated", ASYNC, f"{{ let held: I64 = {cold}; return held.await; }}"),
        ("mutable", ASYNC, f"{{ let mut held = {cold}; return held.await; }}"),
        ("scalar_use", ASYNC, f"{{ let held = {cold}; let copied = held; return held.await; }}"),
        ("discard", ASYNC, f"{{ let held = {cold}; return value; }}"),
        ("escape", ASYNC, f"{{ let held = {cold}; return held; }}"),
        ("stale", ASYNC, stored.replace(same, plain)),
        ("wrong_slot", ASYNC, "{ let other = value; return other.await; }"),
        ("wrong_kind", ASYNC, f"{{ return {sync}.await; }}"),
        ("cold_escape", ASYNC, f"{{ return {cold}; }}"),
        ("mixed", ASYNC, f"{{ let observed = {cold}.await; return {cold}; }}"),
        ("synchronous", SYNC, outer),
        ("wrong_contract", ASYNC, outer.replace(same, plain)),
        ("missing_provider", ASYNC, outer.replace(pins["middle"], "f"*64)),
        ("stackful", SYNC + " effects(suspends)", "{ return value; }"),
        ("blocked", ASYNC, "{ return builtin::task_completion_block_for(value, 0u32); }"),
    ]:
        refusal = apply(client, w, key, definitions(key, signature, source, same), succeeds=False)
        assert refusal["code"] in ("ValidationFailed", "InvalidArguments"), refusal
        refusals[key] = refusal["message"]
    # Current MCP clauses require source text. A storage object cannot
    # inject a scheduling claim into a coroutine contract.
    rule = {"kind": "scheduling_effects", "predicate": {"scheduling_effects": {"allowed_mask": 0}}}
    inactive = apply(client, w, "inactive_mask", [
        {"op": "put_contract", "id": "mask", "rules": [rule]},
    ], succeeds=False)
    refusals["inactive_mask"] = inactive["message"]
    assert "expected scheduling clause string" in inactive["message"], inactive
    assert "await kind" in refusals["mixed"] and "await kind" in refusals["cold_escape"]
    for key, role in [("parameter", "parameter"), ("factory", "result"),
                      ("abi_param", "parameter"), ("abi_factory", "result")]:
        assert f"unsupported unified future {role}" in refusals[key], refusals[key]
        assert "activation effect binding" in refusals[key]
    assert "branch join" in refusals["partial"]
    assert "already consumed" in refusals["moved_twice"]
    assert "already consumed" in refusals["branch_duplicate"]
    assert "unconsumed" in refusals["branch_drop"]
    assert "already consumed" in refusals["duplicate"]
    assert "unconsumed" in refusals["discard"] and "unconsumed" in refusals["escape"]
    assert "required contract" in refusals["stale"]
    assert "missing direct callee" in refusals["missing_provider"]
    assert "required contract" in refusals["wrong_contract"]
    assert "requires an async computation" in refusals["wrong_kind"]
    verified = client.call("verify_workspace", scope(w))
    assert verified["report"]["ok"], verified
    evidence = verified["report"]["report"]
    assert evidence["status"] == "VERIFIED" and not evidence["no_behavioral_obligations"]
    assert len(evidence["checks"]) == len(pins)
    assert all(row["body"] == row["refinement"] == "verified" and
               row["domains"]["provided"]["status"] == "inhabited" for row in evidence["checks"])
    assert {row["implementation_hash"] for row in evidence["identities"].values()} == set(pins.values())
    edges = [("middle", "cold"), ("middle", "sync_value"), ("outer", "middle"), ("compare", "outer"), ("increment", "cold"), ("stored", "cold"), ("stored", "outer"), ("captured", "cold"), ("deferred", "sync_value")]
    edges.extend((name, "cold") for name in ("transfer", "split", "joined", "early", "local_branch", "guarded"))
    edges.extend((name, "outer") for name in ("joined", "local_branch"))
    assert {(row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
            for row in evidence["calls"]} == {(pins[a], pins[b], same) for a, b in edges} | {(pins[k], pins["increment"], add) for k in ("forward", "deferred")}
    published = publish(client, w)
    invalid = client.call("open_workspace", {"package_name": NAME})
    wrong = apply(client, invalid, "wrong_result", definitions("wrong_result", ASYNC,
                  split.replace("return moved.await;", "let observed = moved.await; return 0i64;"), same))
    report = client.call("verify_workspace", scope(wrong))
    assert report["failures"], report
    assert not report["report"]["ok"]
    failure = report["failures"][0]["evidence"]
    assert failure["kind"] == "body-postcondition" and failure["status"] == "confirmed-source"
    assert failure["arguments"]["value"] != failure["observed_outcome"]["value"]
    assert client.call("commit_workspace", scope(wrong), succeeds=False)["code"] == "VerificationFailed"
    return published, pins, dict(proof=evidence, refusals=refusals, failed_result=report["failures"])


def execute(work, built):
    runtime = Path(__file__).resolve().parents[3] / "src/server/native_local_tasks.rs"
    symbol = built["exports"][NAME + ".outer"]
    compare = built["exports"][NAME + ".compare"]
    forward = built["exports"][NAME + ".forward"]
    exported = ("stored", "captured", "deferred", "transfer", "split", "early", "joined",
                "local_branch", "guarded")
    extra = ", ".join(built["exports"][NAME + "." + k] + " as " + k for k in exported)
    source = f'include!("{runtime}");\nuse llmlang_native::{{{symbol} as outer, {compare} as compare, {forward} as forward, {extra}}};\n' + r"""
use __llmlang_local_tasks::*;
fn main() {
    struct Cleanup<'a>(&'a std::cell::Cell<bool>);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) { self.0.set(true); }
    }
    let released = std::cell::Cell::new(false);
    let alias = task_cancel_new();
    assert!(task_run_cancellable_pair_i64(&alias, async { 1 }, &alias, async { 2 }).is_none());
    let first = task_cancel_new();
    let second = task_cancel_new();
    let outcomes = task_run_cancellable_pair_i64(&first, async {
        let completion = task_completion(&second).unwrap();
        assert!(!task_completion_wait_for(&completion, 0).await);
        task_completion_wait(&completion).await;
        assert!(released.get());
        assert!(task_completion_wait_for(&completion, 0).await);
        assert!(task_completion_wait_yield_for(&completion, 0).await);
        assert!(!compare(i64::MIN).await.unwrap());
        assert!(compare(0).await.unwrap());
        assert_eq!(forward(41).await.unwrap(), 42);
        assert!(forward(i64::MAX).await.is_err());
        fn factory(value: i64) -> impl std::future::Future<Output=i64> + 'static {
            let pending = transfer(value);
            async move { pending.await.unwrap() }
        }
        async fn consume(pending: impl std::future::Future<Output=i64>) -> i64 {
            task_yield().await;
            pending.await
        }
        for x in [i64::MIN, -1, 0, 1, i64::MAX] {
            assert_eq!(consume(factory(x)).await, x);
            assert_eq!(split(x).await.unwrap(), x);
            assert_eq!(guarded(x).await.unwrap(), x >= 0);
            assert_eq!(early(x).await.unwrap(), x);
            assert_eq!(joined(x).await.unwrap(), x);
            assert_eq!(local_branch(x).await.unwrap(), x);
        }
        fn pass<F: std::future::Future>(future: F) -> F { future }
        let held = pass(stored(i64::MIN));
        let later = pass(deferred(29));
        task_yield().await;
        assert_eq!(later.await.unwrap(), 30);
        assert_eq!(held.await.unwrap(), i64::MIN);
        assert_eq!(captured(31).await.unwrap(), 32);
        assert!(captured(i64::MAX).await.is_err());
        assert!(deferred(i64::MAX).await.is_err());
        outer(i64::MIN).await.unwrap()
    }, &second, async {
        let _guard = Cleanup(&released);
        task_yield().await;
        outer(i64::MAX).await.unwrap()
    }).unwrap();
    assert_eq!(outcomes.first, Some(i64::MIN));
    assert_eq!(outcomes.second, Some(i64::MAX));

    // Capture a returned future in a pre-cancelled task. The executor
    // must release the capture before publishing the terminal outcome.
    let first = task_cancel_new();
    let second = task_cancel_new();
    let dropped = std::cell::Cell::new(false);
    let guard = Cleanup(&dropped);
    let held = joined(37);
    assert!(task_cancel(&first));
    let pair = task_run_cancellable_pair_i64(&first, async move {
        let _guard = guard;
        let value = held.await.unwrap();
        panic!("pre-cancelled task entered and produced {value}")
    }, &second, async {
        let view = task_completion(&first).unwrap();
        task_completion_wait(&view).await;
        assert!(dropped.get());
        transfer(19).await.unwrap()
    }).unwrap();
    assert_eq!(pair.first, None);
    assert_eq!(pair.second, Some(19));
}
"""
    run_native_witness(work, built, 0, "poll", source)


def exercise(server, work):
    state = work / "state"
    with session(server, state) as client:
        published, pins, evidence = author(client)
    with session(server, state) as client:
        tables = client.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]
        functions = tables["functions"]
        assert set(functions) == set(pins.values())
        rows = {name: functions[pin] for name, pin in pins.items()}
        assert rows["cold"]["bodyHash"] != rows["sync_value"]["bodyHash"]
        assert "let observed =" in rows["middle"]["canonicalBody"]
        assert "let second =" in rows["compare"]["canonicalBody"]
        assert "let moved = pending;" in rows["split"]["canonicalBody"]
        assert "return remaining.await;" in rows["joined"]["canonicalBody"]
        assert "second.await" in rows["stored"]["canonicalBody"]
        assert "first.await" in rows["stored"]["canonicalBody"]
        assert rows["compare"]["canonicalBody"].count(".await") == 2
        assert [s["initializer"]["kind"] for s in
                rows["compare"]["semanticBody"]["body"]["statements"][:-1]] == ["await", "await"]
        assert all(rows[name]["semanticBody"]["body"]["callable_kind"] == "async"
                   for name in ("cold", "middle", "outer", "compare", "increment", "forward"))
        built = client.call("build_package", {"target": "linux-x86_64", "package_name": NAME,
                            "optimize": False, "expected_version_hash": published["version_hash"]})
        execute(work, built)
        print(published["version_hash"], pins, built["verification_status"])
        return dict(evidence, rows=rows, build=built)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = exercise(args.server.resolve(strict=True), Path(tmp))
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")

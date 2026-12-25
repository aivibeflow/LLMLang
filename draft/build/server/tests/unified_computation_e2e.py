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
    refusals = {}
    for key, signature, source in [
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
    # This edition checks intrinsic coroutine restrictions. It does not
    # adopt the staged ADR-070 public mask encoding.
    rule = {"kind": "scheduling_effects", "predicate": {"scheduling_effects": {"allowed_mask": 0}}}
    inactive = apply(client, w, "inactive_mask", [
        {"op": "put_contract", "id": "mask", "rules": [rule]},
    ], succeeds=False)
    refusals["inactive_mask"] = inactive["message"]
    assert "scheduling_effects" in inactive["message"], inactive
    assert "await kind" in refusals["mixed"] and "await kind" in refusals["cold_escape"]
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
    edges = [("middle", "cold"), ("middle", "sync_value"), ("outer", "middle"), ("compare", "outer"), ("increment", "cold")]
    assert {(row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
            for row in evidence["calls"]} == {(pins[a], pins[b], same) for a, b in edges} | {(pins["forward"], pins["increment"], add)}
    published = publish(client, w)
    invalid = client.call("open_workspace", {"package_name": NAME})
    wrong = apply(client, invalid, "wrong_result", definitions("wrong_result", ASYNC,
                  f"{{ let observed = {cold}.await; return 0i64; }}", same))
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
    source = f'include!("{runtime}");\nuse llmlang_native::{{{symbol} as outer, {compare} as compare, {forward} as forward}};\n' + r"""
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
        outer(i64::MIN).await.unwrap()
    }, &second, async {
        let _guard = Cleanup(&released);
        task_yield().await;
        outer(i64::MAX).await.unwrap()
    }).unwrap();
    assert_eq!(outcomes.first, Some(i64::MIN));
    assert_eq!(outcomes.second, Some(i64::MAX));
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

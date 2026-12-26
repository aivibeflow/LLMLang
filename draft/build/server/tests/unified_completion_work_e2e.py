"""Publish and replay worker and completion decisions under the real local executor."""

import argparse
import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

from local_tasks_target import LOCAL_LEAF, SCOPED_CHILD
from mcp_e2e import scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

NAME = "completion_work"
FIXTURE = Path(__file__).resolve().parent / "fixtures" / NAME
OBSERVE = "async (view: Bool, pending: Bool, ready: Bool, fast: Bool, forced: Bool) -> I64"
OBSERVE_BODY = """{
    if !view { return -1i64; }
    if pending { return -2i64; }
    if !ready { return -3i64; }
    if !fast { return -4i64; }
    if !forced { return -5i64; }
    23i64
}"""
CANCEL = "async (view: Bool, requested: Bool, ready: Bool) -> I64"
CANCEL_BODY = """{
    if !view { return -1i64; }
    if !requested { return -2i64; }
    if !ready { return -3i64; }
    31i64
}"""


def decisions(cases, result):
    """A total, ordered truth table independent of the implementation branches."""
    previous = []
    outcomes = []
    for name, desired, error in cases:
        outcomes.append(" and ".join(previous + [f"{name} != {desired}", f"result == {error}"]))
        previous.append(f"{name} == {desired}")
    outcomes.append(" and ".join(previous + [f"result == {result}"]))
    return " or ".join(f"({outcome})" for outcome in outcomes)


def rule(key, predicate, overflow=False):
    rules = [{"kind": "ensures", "predicate": predicate}]
    if overflow:
        rules.append({"kind": "error_declaration", "error_label": "ArithmeticOverflow"})
    return {"op": "put_contract", "id": key, "rules": rules}


def definitions(name, signature, source, contract):
    ops = public_function(NAME, name, signature, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = contract
    return ops


def author(client):
    w = apply(client, create(client, NAME), "contracts", [
        {"op": "set_version", "version": "1", "expected_version": None},
        rule("add", "result == value + 4", True), rule("answer", "result == 41"),
        rule("observation", decisions([("view", "True", -1), ("pending", "False", -2),
             ("ready", "True", -3), ("fast", "True", -4), ("forced", "True", -5)], 23)),
        rule("cancellation", decisions([("view", "True", -1), ("requested", "True", -2),
             ("ready", "True", -3)], 31)),
    ])
    contracts = w["identities"]
    pins = {}
    for name, (sig, source), key in [
        ("leaf", LOCAL_LEAF, "add"), ("child", SCOPED_CHILD, "answer"),
        ("observe", (OBSERVE, OBSERVE_BODY), "observation"),
        ("cancel_waiter", (CANCEL, CANCEL_BODY), "cancellation"),
    ]:
        w = apply(client, w, name, definitions(name, sig, source, contracts[key]))
        pins[name] = w["identities"][name]
    poll = f'call("{pins["child"]}", "{contracts["answer"]}")'
    source = f"""{{ let work = {poll};
        if !ready {{ let moved = work; return moved.await; }}
        work.await
    }}"""
    signature = "async (ready: Bool) -> I64"
    w = apply(client, w, "consume", definitions("consume", signature, source, contracts["answer"]))
    pins["consume"] = w["identities"]["consume"]
    receipt = verify(client, w)
    print(receipt["report"]["report"]["boogie_summary"], flush=True)
    package = publish(client, w)
    return package, pins, receipt


def execute(work, built, level):
    runtime = Path(__file__).resolve().parents[3] / "src/server/native_local_tasks.rs"
    symbols = ("leaf", "child", "observe", "cancel_waiter", "consume")
    imports = ", ".join(built["exports"][NAME + "." + name] + " as " + name for name in symbols)
    program = f'include!("{runtime}");\nuse llmlang_native::{{{imports}}};\n' + r"""
use __llmlang_local_tasks::*;
use std::cell::Cell;

struct Guard<'a>(&'a Cell<usize>);
impl Drop for Guard<'_> {
    fn drop(&mut self) { self.0.set(self.0.get() + 1); }
}

fn main() {
    let first = task_cancel_new();
    let second = task_cancel_new();
    let drops = Cell::new(0);
    let cold = leaf(15);
    let moved = cold;
    let normal = task_run_cancellable_pair_i64(&first, async {
        let view = task_completion(&second).unwrap();
        let pending = task_completion_wait_for(&view, 0).await;
        task_completion_wait(&view).await;
        assert_eq!(drops.get(), 1);
        let ready = task_completion_is_ready(&view);
        let fast = task_completion_wait_for(&view, 0).await;
        let forced = task_completion_wait_yield_for(&view, 0).await;
        observe(true, pending, ready, fast, forced).await.unwrap()
    }, &second, async {
        let _guard = Guard(&drops);
        task_yield().await;
        moved.await.unwrap()
    }).unwrap();
    assert_eq!((normal.first, normal.second), (Some(23), Some(19)));
    assert!(!task_cancel(&second));

    let waiter = task_cancel_new();
    let other = task_cancel_new();
    let cancelled = Cell::new(0);
    let result = task_run_cancellable_pair_i64(&waiter, async {
        let _guard = Guard(&cancelled);
        let pending = child();
        let view = task_completion(&other).unwrap();
        task_completion_wait(&view).await;
        pending.await.unwrap()
    }, &other, async {
        assert_eq!(cancelled.get(), 0);
        let view = task_completion(&waiter).unwrap();
        let requested = task_cancel(&waiter);
        assert!(!task_cancel(&waiter));
        task_completion_wait(&view).await;
        assert_eq!(cancelled.get(), 1);
        cancel_waiter(true, requested, task_completion_is_ready(&view)).await.unwrap()
    }).unwrap();
    assert_eq!((result.first, result.second), (None, Some(31)));
    assert!(task_run_cancellable_pair_i64(&waiter, async { 1 }, &other, async { 2 }).is_none());

    task_run_pair_i64(async {
        for flags in 0u32..32 {
            let bit = |i: u32| flags & (1u32 << i) != 0;
            let outcome = observe(bit(0), bit(1), bit(2), bit(3), bit(4)).await.unwrap();
            let expected = match (bit(0), bit(1), bit(2), bit(3), bit(4)) {
                (false, ..) => -1, (_, true, ..) => -2, (_, _, false, ..) => -3,
                (_, _, _, false, _) => -4, (_, _, _, _, false) => -5, _ => 23,
            };
            assert_eq!(outcome, expected);
            if flags < 8 {
                let value = cancel_waiter(bit(0), bit(1), bit(2)).await.unwrap();
                assert_eq!(value, [-1, -2, -1, -3, -1, -2, -1, 31][flags as usize]);
            }
        }
        assert!(leaf(i64::MAX).await.is_err());
        assert_eq!(leaf(i64::MIN).await.unwrap(), i64::MIN + 4);
        assert_eq!(consume(true).await.unwrap(), 41);
        assert_eq!(consume(false).await.unwrap(), 41);
        0i64
    }, async { 1i64 }).unwrap();
}
"""
    run_native_witness(work, built, level, NAME, program)


def contents(path):
    # The selected definitions and obligations must reproduce independently
    # of timestamped run records and their binary index.
    return {f.name: f.read_bytes() for f in Path(path).iterdir()
            if f.suffix in (".pb", ".dump") and not f.name.startswith("verification_runs.")}


def exercise(binary, work, store):
    with session(binary, work / "author", store) as client:
        package, pins, receipt = author(client)
        version = package["version_hash"]
        assert version == "b6dc3f5a547145c20d260246c09a3dfe641d4551a5d9a1c098a4228a06e4878f"
        assert package["imports"] == {} and contents(package["package_path"]) == contents(FIXTURE)
        rows = client.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]["functions"]
        assert set(rows) == set(pins.values())
        for row in rows.values():
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert "value + 4i64" in rows[pins["leaf"]]["canonicalBody"]
        assert "!ready" in rows[pins["consume"]]["canonicalBody"]
        assert rows[pins["observe"]]["semanticBody"]["body"]["statements"][0]["condition"]["kind"] == "logical_not"
        report = receipt["report"]["report"]
        assert report["status"] == "VERIFIED" and not report["primitive_boundaries"]
        assert len(report["checks"]) == len(pins) and report["boogie_summary"]["verified"] == 10
        assert all(c["body"] == c["refinement"] == "verified" for c in report["checks"])
        projections = receipt["scheduling_projection"]["functions"]
        assert projections[pins["consume"]]["known_may_mask"] == 6
        assert projections[pins["consume"]]["inline"] == [["direct", pins["child"]], ["direct", pins["child"]]]
        child_contract = rows[pins["child"]]["providedContractHash"]
        assert report["calls"] == [{"caller_impl_hash": pins["consume"], "callee_impl_hash": pins["child"],
                                    "required_contract_hash": child_contract}]
        original = client.call("open_workspace", {"package_name": NAME})
        cold = f'call("{pins["child"]}", "{child_contract}")'
        refusals = {}
        for label, signature, body in [
            ("wrong_guard", "async (ready: I64) -> I64", "{ if !ready { return 1i64; } 2i64 }"),
            ("out_of_range", "async () -> I64", "{ -9223372036854775809i64 }"),
            ("discarded_tail", "async () -> I64", "{ 41i64; }"),
            ("stale_contract", "async () -> I64", "{ " + cold.replace(child_contract, "0"*64) + ".await }"),
            ("stale_provider", "async () -> I64", "{ " + cold.replace(pins["child"], "0"*64) + ".await }"),
            ("spent", "async () -> I64", f"{{ let held = {cold}; let moved = held; let x = moved.await; held.await }}"),
            ("lost", "async (ready: Bool) -> I64", f"{{ let held = {cold}; if !ready {{ return 41i64; }} held.await }}"),
            ("blocking", "async (view: TaskCompletionRef) -> I64",
             "{ builtin::task_completion_block_for(view, 0u32); 41i64 }"),
            ("view", "async (peer: TaskCancelRef) -> I64", "{ let view = builtin::task_completion(peer); 41i64 }"),
            ("yielding", "async () -> I64", "{ builtin::task_yield().await; 19i64 }"),
        ]:
            error = apply(client, original, label, definitions(label, signature, body, child_contract), succeeds=False)
            refusals[label] = error
        for label, reason in {
            "wrong_guard": "boolean operand", "out_of_range": "literal out of range",
            "discarded_tail": "discarded statements", "stale_contract": "verified compatibility",
            "stale_provider": "missing direct callee", "spent": "already consumed",
            "lost": "unconsumed cold computation", "yielding": "builtin.task_yield",
            "blocking": "unsupported body type", "view": "unsupported body type",
        }.items():
            assert reason in refusals[label]["message"], refusals[label]
        assert client.call("inspect_workspace", {"workspace_id": original["workspace_id"]})["revision"] == original["revision"]
        changed = apply(client, original, "flip", definitions("wrong_ready", OBSERVE,
                        OBSERVE_BODY.replace("!ready", "ready"), rows[pins["observe"]]["providedContractHash"]))
        failed = client.call("verify_workspace", scope(changed))
        assert not failed["report"]["ok"] and failed["failures"], failed
        witness = failed["failures"][0]["evidence"]
        assert witness["status"] == "confirmed-source" and witness["kind"] == "body-postcondition", witness
        args = witness["arguments"]
        assert args["view"] and not args["pending"]
        assert (witness["observed_outcome"]["value"] == -3) == args["ready"]
        assert client.call("commit_workspace", scope(changed), succeeds=False)["code"] == "VerificationFailed"

    checkout = clean_git_package(work / "git", dict(package, package_path=str(FIXTURE)))
    corrupt = work / "bad" / NAME
    shutil.copytree(checkout, corrupt)
    functions = corrupt / "functions.dump"
    data = functions.read_bytes()
    assert b"!ready" in data
    functions.write_bytes(data.replace(b"!ready", b" ready", 1))
    with session(binary, work / "restored", store) as client:
        refusals["corrupt"] = client.call("import_package", {"path": str(corrupt)}, succeeds=False)
        loaded = client.call("import_package", {"path": str(checkout)})
        assert loaded["version_hash"] == version
        restored = client.call("open_workspace", {"package_name": NAME})
        replay = verify(client, restored)
        assert replay["scheduling_projection"] == receipt["scheduling_projection"]
    with session(binary, work / "restored", store) as client:
        restored = client.call("open_workspace", {"package_name": NAME})
        replay = verify(client, restored)
        assert replay["scheduling_projection"] == receipt["scheduling_projection"]
        current = replay["report"]["report"]
        assert current["tools"] == report["tools"] and current["boogie_source_sha256"] == report["boogie_source_sha256"]
        assert current["reused_checks"] == len(pins) and current["reused_obligations"] == 10
        assert current["calls"] == report["calls"] and current["identities"] == report["identities"]
        assert client.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]["functions"] == rows
        request = {"package_name": NAME, "target": "linux-x86_64", "expected_version_hash": version}
        refusals["stale_version"] = client.call("build_package", dict(request, expected_version_hash="0"*64), succeeds=False)
        for level in (0, 3):
            built = client.call("build_package", dict(request, optimize=bool(level)))
            assert built["verification_status"] == "unchecked" and built["version_hash"] == version
            assert {b["impl_hash"] for b in built["build_inputs"]["bindings"]} == set(pins.values())
            execute(work, built, level)
            print(store, version, level, "unchecked", flush=True)
    return dict(version=version, pins=pins, rows=rows, proof=report, scheduling=receipt["scheduling_projection"],
                refusals=refusals, witness=witness, reused=current["reused_obligations"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        results = {store: exercise(args.server.resolve(strict=True), Path(tmp) / store, store)
                   for store in ("file", "sqlite")}
        for field in ("version", "pins", "rows", "proof", "scheduling", "reused"):
            assert results["file"][field] == results["sqlite"][field], field
        if args.evidence:
            args.evidence.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")

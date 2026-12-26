"""Check universal counter contracts independently of whole-loop induction."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import scope
from unified_computation_e2e import NAME, definitions, direct
from unified_cycle_e2e import publish
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply
from unified_stdlib_vector_e2e import run_native_witness

LIMIT = "async (limit: U32) -> U32"
POSITION = "async (index: U32, limit: U32) -> U32"


def rule(name, requires, ensures):
    return {"op": "put_contract", "id": name, "rules": [
        *({"kind": "requires", "predicate": p} for p in requires),
        *({"kind": "ensures", "predicate": p} for p in ensures),
    ]}


def author(client):
    w = apply(client, create(client, NAME), "contracts", [
        {"op": "set_version", "version": "1", "expected_version": None},
        rule("start", [], ["result == 0", "result <= limit"]),
        rule("advance", ["index < limit"], ["result == index + 1", "result <= limit", "result > index"]),
        rule("finish", ["index <= limit", "index >= limit"], ["result == limit"]),
        rule("complete", [], ["result == limit"]),
        rule("identity", [], ["result == index"]),
    ])
    contracts = w["identities"]
    pins = {}

    def define(name, sig, src, contract):
        nonlocal w
        w = apply(client, w, name, definitions(name, sig, src, contracts[contract]))
        pins[name] = w["identities"][name]

    define("entry", LIMIT, "{ return 0u32; }", "start")
    define("observe", "async (index: U32) -> U32", "{ return index; }", "identity")
    cold = direct(pins["observe"], contracts["identity"], "index")
    move = f"let work = {cold}; let pending = work; let cursor = pending.await; "
    step = "{ " + move + "return cursor + 1u32; }"
    define("step", POSITION, step, "advance")
    define("exit_at_limit", POSITION, "{ " + move + "return cursor; }", "finish")
    forward = direct(pins["step"], contracts["advance"], "index, limit")
    define("next_trip", POSITION, f"{{ let work = {forward}; return work.await; }}", "advance")
    start = direct(pins["entry"], contracts["start"], "limit")
    finish = direct(pins["exit_at_limit"], contracts["finish"], "index, limit")
    next_outer = direct(pins["next_trip"], contracts["advance"], "index - 1u32, limit")
    next_inner = direct(pins["step"], contracts["advance"], "j - 1u32, index")
    guard = "if limit > 3u32 { return limit; }"
    # The scalar checker proves the guarded composition separately from
    # each universal contract. This caller cannot license arbitrary loops.
    carried = direct(pins["observe"], contracts["identity"], "limit")
    inner_guard = "if index > 3u32 { return saved.await; }"
    nested = f"""{{
        let base = {start}.await;
        if base != 0u32 {{ return 0u32; }}
        let saved = {carried};
        if limit > 3u32 {{ return saved.await; }}
        let mut index = 0u32;
        while index < limit {{
            index = index + 1u32;
            {inner_guard}
            let mut j = 0u32;
            while j < index {{
                j = j + 1u32;
                let inner = {next_inner};
                if j == 1u32 {{
                    let first = inner.await;
                    if first != j {{ let failed = saved.await; return 0u32; }}
                    continue;
                }}
                let rest = inner;
                let observed = rest.await;
                if observed != j {{ let failed = saved.await; return 0u32; }}
            }}
            let outer = {next_outer};
            let advanced = outer.await;
            if advanced != index {{ let failed = saved.await; return 0u32; }}
        }}
        let last = {finish}.await;
        let cap = saved.await;
        if last != cap {{ return 0u32; }}
        return last;
    }}"""
    define("nested", LIMIT, nested, "complete")
    stopped = f"""{{
        {guard}
        let mut index = 0u32;
        while index < limit {{
            index = index + 1u32;
            let outer = {next_outer};
            if index == limit {{
                let last = outer;
                let done = last.await;
                if done != limit {{ return 0u32; }}
                break;
            }}
            let middle = outer.await;
            if middle >= limit {{ return 0u32; }}
        }}
        return limit;
    }}"""
    define("stopped", LIMIT, stopped, "complete")
    refusals = {}
    for key, body, reason in [
        ("unguarded", stopped.replace(guard, ""), "bound guard"),
        ("no_inner_guard", nested.replace(inner_guard, ""), "bound guard"),
        ("lost_continue", nested.replace("let first = inner.await;", "")
         .replace("if first != j { let failed = saved.await; return 0u32; }", ""), "loop exit"),
        ("lost_break", stopped.replace("let last = outer;", "").replace("let done = last.await;", "")
         .replace("if done != limit { return 0u32; }", ""), "loop exit"),
        ("lost_return", nested.replace("let failed = saved.await;", ""), "unconsumed"),
        ("carried_use", nested.replace("let first = inner.await;", "let early = saved.await; let first = inner.await;")
                              .replace("let failed = saved.await;", "let failed = index;", 1), "loop exit"),
        ("double_break", stopped.replace("let done = last.await;", "let gone = outer.await; let done = last.await;"),
         "already consumed"),
        ("double_continue", nested.replace("continue;", "let gone = inner.await; continue;"), "already consumed"),
        ("wrong_provider", nested.replace(pins["step"], "f" * 64), "missing direct callee"),
        ("wrong_contract", stopped.replace(contracts["advance"], contracts["finish"]), "required contract"),
    ]:
        refused = apply(client, w, key, definitions("bad", LIMIT, body, contracts["complete"]), succeeds=False)
        assert reason in refused["message"], (key, refused)
        refusals[key] = refused
    # ADR-026 state invariants have no function-loop binding or boundary.
    invalid = apply(client, w, "state_rule", [
        {"op": "put_contract", "id": "bad", "rules": [{"kind": "invariant", "predicate": "index <= limit"}]}
    ], succeeds=False)
    assert "unknown variant" in invalid["message"] and "invariant" in invalid["message"], invalid
    refusals["state_rule"] = invalid
    assert client.call("inspect_workspace", {"workspace_id": w["workspace_id"]})["revision"] == w["revision"]
    verified = client.call("verify_workspace", scope(w))
    assert verified["report"]["ok"], verified
    scheduling = verified["scheduling_projection"]
    assert scheduling["scope"] == "portable_scalar_computation" and scheduling["native"] == "UNCHECKED"
    rows = scheduling["functions"]
    assert set(rows) == set(pins.values())
    for name, pin in pins.items():
        row = rows[pin]
        assert row["known_may_mask"] == (0 if name in ("observe", "entry") else 6)
        assert row["unknown_mask"] == 0 and row["compatibility"]["status"] == "satisfied"
        assert row["forbids"]["thread_switch"]["status"] == "satisfied"
        assert row["intrinsic_allowed_mask"] == 15
    assert ["construct", pins["observe"]] in rows[pins["step"]]["cold"]
    assert ["direct", pins["observe"]] in rows[pins["step"]]["inline"]
    report = verified["report"]["report"]
    print(report["status"], report["boogie_summary"], flush=True)
    expected = {("step", "observe", "identity"), ("exit_at_limit", "observe", "identity"),
                ("next_trip", "step", "advance"), ("nested", "entry", "start"),
                ("nested", "observe", "identity"), ("nested", "exit_at_limit", "finish"),
                ("nested", "step", "advance"), ("nested", "next_trip", "advance"),
                ("stopped", "next_trip", "advance")}
    assert {(c["caller_impl_hash"], c["callee_impl_hash"], c["required_contract_hash"])
            for c in report["calls"]} == {(pins[a], pins[b], contracts[c]) for a, b, c in expected}
    assert report["status"] == "VERIFIED" and not report["primitive_boundaries"]
    assert report["boogie_summary"]["verified"] == 2 * len(pins)
    assert report["boogie_summary"]["errors"] == report["boogie_summary"]["expected_input_domain_probe_errors"]
    assert len(report["checks"]) == len(pins) and not report["no_behavioral_obligations"]
    assert all(row["body"] == row["refinement"] == "verified"
               and all(d["status"] == "inhabited" for d in row["domains"].values()) for row in report["checks"])
    published = publish(client, w)
    failures = {}
    for key, sig, bad, contract in [
        ("bad_entry", LIMIT, "{ return 1u32; }", "start"),
        ("no_progress", POSITION, step.replace("cursor + 1u32", "cursor"), "advance"),
        ("bad_exit", POSITION, "{ " + move + "return 0u32; }", "finish"),
        ("bad_continue", LIMIT, nested.replace("first != j", "first == j"), "complete"),
        ("bad_break", LIMIT, stopped.replace("done != limit", "done == limit"), "complete"),
    ]:
        fresh = client.call("open_workspace", {"package_name": NAME})
        changed = apply(client, fresh, key, definitions(key, sig, bad, contracts[contract]))
        failed = client.call("verify_workspace", scope(changed))
        assert not failed["report"]["ok"] and failed["failures"], failed
        witness = failed["failures"][0]["evidence"]
        assert witness["status"] == "confirmed-source" and witness["kind"] == "body-postcondition", (key, witness)
        args = witness["arguments"]
        result = witness["observed_outcome"]["value"]
        if key == "no_progress":
            assert args["index"] == result < args["limit"]
        elif key == "bad_entry":
            assert result == 1
        else:
            assert result == 0 < args["limit"]
        assert client.call("commit_workspace", scope(changed), succeeds=False)["code"] == "VerificationFailed"
        failures[key] = witness
    return {"scheduling": scheduling, "proof": report, "version": published["version_hash"], "pins": pins,
            "contracts": contracts, "failures": failures, "refusals": refusals}


def execute(work, built, level):
    runtime = Path(__file__).resolve().parents[3] / "src/server/native_local_tasks.rs"
    names = ("entry", "step", "next_trip", "exit_at_limit", "nested", "stopped")
    imports = ", ".join(built["exports"][NAME + "." + k] + " as " + k for k in names)
    program = f'include!("{runtime}");\nuse llmlang_native::{{{imports}}};\n' + r"""
use __llmlang_local_tasks::*;
use std::cell::Cell;

// An external witness for the host's settlement order. This guard is
// instrumentation, not part of a scalar proof or a new LLMLang provider.
struct Count<'a>(&'a Cell<u32>);
impl Drop for Count<'_> {
    fn drop(&mut self) { self.0.set(self.0.get() + 1); }
}
fn main() {
    let normal = Cell::new(0);
    let pair = task_run_pair_i64(async {
        let _guard = Count(&normal);
        for limit in [0u32, 1, 2, 3, 4, 1000, u32::MAX] {
            assert_eq!(entry(limit).await.unwrap(), 0);
            assert_eq!(exit_at_limit(limit, limit).await.unwrap(), limit);
            if limit > 0 {
                assert_eq!(step(limit - 1, limit).await.unwrap(), limit);
                assert_eq!(next_trip(limit - 1, limit).await.unwrap(), limit);
            }
            assert_eq!(nested(limit).await.unwrap(), limit);
            assert_eq!(stopped(limit).await.unwrap(), limit);
        }
        1i64
    }, async { 2i64 }).unwrap();
    assert_eq!((pair.first, pair.second, normal.get()), (1, 2, 1));

    let control = task_cancel_new();
    let peer = task_cancel_new();
    let count = Cell::new(0);
    let entered = Cell::new(false);
    let outcome = task_run_cancellable_pair_i64(&control, async {
        let _guard = Count(&count);
        let pending = nested(3);
        entered.set(true);
        task_yield().await;
        pending.await.unwrap() as i64
    }, &peer, async {
        assert!(entered.get() && count.get() == 0);
        let view = task_completion(&control).unwrap();
        assert!(task_cancel(&control));
        assert!(!task_cancel(&control));
        task_completion_wait(&view).await;
        assert_eq!(count.get(), 1);
        stopped(2).await.unwrap() as i64
    }).unwrap();
    assert_eq!((outcome.first, outcome.second, count.get()), (None, Some(2), 1));
    assert!(!task_cancel(&peer));
    assert!(task_run_cancellable_pair_i64(&control, async { 1 }, &peer, async { 2 }).is_none());
}
"""
    run_native_witness(work, built, level, "affine_step", program)


def exercise(binary, work, store):
    with session(binary, work / "state", store) as client:
        evidence = author(client)
    with session(binary, work / "state", store) as client:
        fresh = client.call("open_workspace", {"package_name": NAME})
        for _ in range(2):
            response = client.call("verify_workspace", scope(fresh))
            assert response["scheduling_projection"] == evidence["scheduling"]
            verified = response["report"]
            assert verified["ok"], verified
            replay = verified["report"]
            proof = evidence["proof"]
            assert replay.pop("reused_checks") == len(proof["checks"])
            procedures = set()
            for check in replay["checks"]:
                restored = set(check.pop("reused_procedures"))
                assert {check["body_procedure"], check["refinement_procedure"]} <= restored
                procedures.update(restored)
            assert replay.pop("reused_obligations") == len(procedures) == 18
            assert replay.pop("diagnostic") == ""
            assert replay == {k: v for k, v in proof.items() if k != "diagnostic"}, replay
            evidence["reused_procedures"] = sorted(procedures)
        rows = client.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]["functions"]
        assert set(rows) == set(evidence["pins"].values())
        for name, exit_kind in [("nested", "continue"), ("stopped", "break")]:
            row = rows[evidence["pins"][name]]
            assert exit_kind in row["canonicalBody"]
            loop, = [s for s in row["semanticBody"]["body"]["statements"] if s["kind"] == "while"]
            assert loop["measure"]["bound"]["kind"] == "binding"
            if name == "nested":
                loop, = [s for s in loop["body"] if s["kind"] == "while"]
            assert any(s["kind"] == "if" and s["then_branch"][-1]["kind"] == exit_kind for s in loop["body"])
        evidence["rows"] = rows
        evidence["inputs"] = []
        request = {"target": "linux-x86_64", "package_name": NAME, "expected_version_hash": evidence["version"]}
        for level in (0, 3):
            request["optimize"] = bool(level)
            built = client.call("build_package", request)
            assert built["verification_status"] == "unchecked" and built["version_hash"] == evidence["version"]
            inputs = built["build_inputs"]
            assert {b["impl_hash"] for b in inputs["bindings"]} == set(evidence["pins"].values())
            evidence["inputs"].append(inputs)
            execute(work, built, level)
            print(store, evidence["version"], level, "unchecked", flush=True)
    return evidence


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = {store: exercise(args.server.resolve(strict=True), Path(tmp) / store, store)
                  for store in ("file", "sqlite")}
        for field in ("version", "pins", "rows", "contracts", "proof", "inputs", "refusals", "reused_procedures"):
            assert result["file"][field] == result["sqlite"][field], field
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")

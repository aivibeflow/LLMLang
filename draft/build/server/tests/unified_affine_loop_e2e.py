"""Check measured async loops at admission, proof, publication and native replay."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import scope
from unified_computation_e2e import ASYNC, NAME, definitions, direct
from unified_cycle_e2e import publish
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply
from unified_stdlib_vector_e2e import run_native_witness


def author(client):
    w = apply(client, create(client, NAME), "start", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "same", "rules": [{"kind": "ensures", "predicate": "result == value"}]},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_contract", "id": "add", "rules": [
            {"kind": "ensures", "predicate": "result == value + 1"},
            {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
        ]},
    ])
    same, plain = (w["identities"][key] for key in ("same", "plain"))
    add = w["identities"]["add"]
    pins = {}
    w = apply(client, w, "cold", definitions("cold", ASYNC, "{ return value; }", same))
    pins["cold"] = w["identities"]["cold"]
    call = direct(pins["cold"], same)
    header = "let mut index = 0u32; while index < 3u32 { index = index + 1u32; "
    work = f"let held = {call}; let moved = held; let answer = moved.await; "
    cases = {
        "counted": "{ " + header + work + "if index == 2u32 { return answer; } } return 0i64; }",
        "skipped": "{ " + header + "if index < 2u32 { continue; } " + work
                   + "if index == 1u32 { return 0i64; } if value >= 0i64 { return answer; } } return value; }",
        "stopped": f"{{ let saved = {call}; " + header + work
                   + "if index == 2u32 { if value < 0i64 { let done = saved.await; return 0i64; } } "
                   + "if value < 0i64 { break; } } return saved.await; }",
    }
    dynamic = "async (value: I64, limit: U32) -> I64"
    guard = "if limit > 3u32 { return value; } "
    dynamic_header = header.replace("3u32", "limit")
    inner = "let mut j = 0u32; while j < 2u32 { j = j + 1u32; if j == 1u32 { continue; } "
    cases["dynamic"] = ("{ " + guard + dynamic_header + work
                        + "if index > limit { return 0i64; } if index == 2u32 { return answer; } } "
                        + "if index != limit { return 0i64; } return value; }")
    cases["nested"] = ("{ " + guard + dynamic_header + inner + work
                       + "if index > limit { return 0i64; } if j == 1u32 { return 0i64; } "
                       + "if index == 2u32 { return answer; } } if value < 0i64 { break; } } return value; }")
    for name, body in cases.items():
        w = apply(client, w, name, definitions(name, dynamic if name in ("dynamic", "nested") else ASYNC, body, same))
        pins[name] = w["identities"][name]
    w = apply(client, w, "increment", definitions("increment", ASYNC, "{ return value + 1i64; }", add))
    pins["increment"] = w["identities"]["increment"]
    checked = cases["counted"].replace(call, direct(pins["increment"], add))
    w = apply(client, w, "checked", definitions("checked", ASYNC, checked, add))
    pins["checked"] = w["identities"]["checked"]
    base = cases["counted"]
    refusals = {}
    for label, body, diagnostic in [
        ("consumed", base.replace("return answer;", "return moved.await;"), "already consumed"),
        ("lost", base.replace("let answer = moved.await;", "let answer = value;"), "unconsumed"),
        ("lost_break", base.replace("let moved", "if value < 0i64 { break; } let moved"), "loop exit"),
        ("lost_continue", base.replace("let moved", "if value < 0i64 { continue; } let moved"), "loop exit"),
        ("backedge", f"{{ let outstanding = {call}; " + header + "let done = outstanding.await; } return value; }",
         "backedge"),
        ("over_budget", base.replace("3u32", "9u32"), "bound"),
        ("zero_trips", base.replace("3u32", "0u32"), "bound"),
        ("wrong_start", base.replace("0u32", "1u32"), "zero-based"),
        ("hidden_poll", "{ let waiting = " + call + "; if waiting.await == 0i64 { return value; } return value; }",
         "poll"),
        ("stride", base.replace("+ 1u32", "+ 2u32"), "counter"),
        ("wrong_provider", base.replace(pins["cold"], "0" * 64), "missing direct callee"),
        ("wrong_contract", base.replace(same, plain), "required contract"),
        ("bad_await", base.replace("moved.await", "value.await"), "computation"),
        ("borrow", base.replace("= held;", "= &held;"), "references outside range views"),
    ]:
        error = apply(client, w, label, definitions("invalid", ASYNC, body, same), succeeds=False)
        assert diagnostic in error["message"], (label, error)
        assert client.call("inspect_workspace", {"workspace_id": w["workspace_id"]})["revision"] == w["revision"]
        refusals[label] = error
    for label, body, diagnostic in [
        ("unguarded", cases["dynamic"].replace(guard, ""), "bound guard"),
        ("wrong_guard", cases["dynamic"].replace("limit >", "limit <"), "bound guard"),
        ("nested_cost", cases["nested"].replace("j < 2u32", "j < 8u32"), "budget"),
        ("nested_lost", cases["nested"].replace("let moved", "if j > 0u32 { continue; } let moved"), "loop exit"),
        ("nested_twice", cases["nested"].replace("return answer;", "return moved.await;"), "already consumed"),
        ("path_counter", cases["nested"].replace("} return value; }", "} if index > 1u32 { return value; } return value; }"), "unavailable"),
    ]:
        error = apply(client, w, label, definitions("invalid", dynamic, body, same), succeeds=False)
        assert diagnostic in error["message"], (label, error)
        assert client.call("inspect_workspace", {"workspace_id": w["workspace_id"]})["revision"] == w["revision"]
        refusals[label] = error
    verified = client.call("verify_workspace", scope(w))
    assert verified["report"]["ok"], verified
    report = verified["report"]["report"]
    print(report["status"], report["boogie_summary"], flush=True)
    assert report["status"] == "VERIFIED" and not report["no_behavioral_obligations"]
    assert report["boogie_summary"]["verified"] == 2 * len(pins)
    assert all(c["body"] == c["refinement"] == "verified" and
               c["domains"]["provided"]["status"] == "inhabited" for c in report["checks"])
    assert {row["implementation_hash"] for row in report["identities"].values()} == set(pins.values())
    assert {(r["caller_impl_hash"], r["callee_impl_hash"], r["required_contract_hash"])
            for r in report["calls"]} == {(pins[k], pins["cold"], same) for k in cases} | {
                (pins["checked"], pins["increment"], add)}
    published = publish(client, w)
    fresh = client.call("open_workspace", {"package_name": NAME})
    changed = apply(client, fresh, "short", definitions("short", ASYNC, base.replace("3u32", "1u32"), same))
    failed = client.call("verify_workspace", scope(changed))
    assert not failed["report"]["ok"] and failed["failures"], failed
    witness = failed["failures"][0]["evidence"]
    assert witness["kind"] == "body-postcondition" and witness["status"] == "confirmed-source", witness
    assert witness["arguments"]["value"] != 0 and witness["observed_outcome"]["value"] == 0
    assert client.call("commit_workspace", scope(changed), succeeds=False)["code"] == "VerificationFailed"
    fresh = client.call("open_workspace", {"package_name": NAME})
    broken = cases["nested"].replace("index > limit", "index >= limit")
    invalid = apply(client, fresh, "nested_exit", definitions("nested_exit", dynamic, broken, same))
    failed = client.call("verify_workspace", scope(invalid))
    assert not failed["report"]["ok"] and failed["failures"], failed
    nested_witness = failed["failures"][0]["evidence"]
    assert nested_witness["kind"] == "body-postcondition" and nested_witness["status"] == "confirmed-source", nested_witness
    assert nested_witness["arguments"]["value"] != 0 and 1 <= nested_witness["arguments"]["limit"] <= 3
    assert nested_witness["observed_outcome"]["value"] == 0
    assert client.call("commit_workspace", scope(invalid), succeeds=False)["code"] == "VerificationFailed"
    return {"proof": report, "version": published["version_hash"], "pins": pins, "refusals": refusals,
            "wrong_bound": witness, "wrong_nested_exit": nested_witness}


def execute(work, built, level):
    runtime = Path(__file__).resolve().parents[3] / "src/server/native_local_tasks.rs"
    imports = ", ".join(built["exports"][NAME + "." + k] + " as " + k
                        for k in ("counted", "skipped", "stopped", "checked", "dynamic", "nested"))
    program = f'include!("{runtime}");\nuse llmlang_native::{{{imports}}};\n' + r"""
use __llmlang_local_tasks::*;
fn main() {
    let pair = task_run_pair_i64(async {
        for x in [i64::MIN, -1, 0, 1, i64::MAX] {
            for limit in [0u32, 1, 2, 3, 4, u32::MAX] {
                assert_eq!(dynamic(x, limit).await.unwrap(), x);
                assert_eq!(nested(x, limit).await.unwrap(), x);
            }
            assert_eq!(counted(x).await.unwrap(), x);
            assert_eq!(skipped(x).await.unwrap(), x);
            assert_eq!(stopped(x).await.unwrap(), x);
            assert_eq!(checked(x).await.ok(), x.checked_add(1));
        }
        11i64
    }, async { 12i64 }).unwrap();
    assert_eq!((pair.first, pair.second), (11, 12));

    let control = task_cancel_new();
    let peer = task_cancel_new();
    let captured = stopped(13);
    assert!(task_cancel(&control));
    assert!(!task_cancel(&control));
    let outcome = task_run_cancellable_pair_i64(&control, async move {
        let result = captured.await.unwrap();
        panic!("pre-cancelled loop entered: {result}");
    }, &peer, async {
        let view = task_completion(&control).unwrap();
        task_completion_wait(&view).await;
        counted(14).await.unwrap()
    }).unwrap();
    assert_eq!((outcome.first, outcome.second), (None, Some(14)));
    assert!(!task_cancel(&peer));
    assert!(task_run_cancellable_pair_i64(&control, async { 1 }, &peer, async { 2 }).is_none());
}
"""
    run_native_witness(work, built, level, "loop_poll", program)


def exercise(binary, work, store):
    with session(binary, work / "state", store) as client:
        evidence = author(client)
    with session(binary, work / "state", store) as client:
        rows = client.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]["functions"]
        assert set(rows) == set(evidence["pins"].values())
        for name in ("counted", "skipped", "stopped", "checked", "dynamic", "nested"):
            row = rows[evidence["pins"][name]]
            assert "while index < " in row["canonicalBody"]
            loop, = [s for s in row["semanticBody"]["body"]["statements"] if s["kind"] == "while"]
            if name in ("dynamic", "nested"):
                assert loop["measure"]["bound"]["kind"] == "binding"
                assert any(s["kind"] == "while" for s in loop["body"]) == (name == "nested")
                continue
            assert loop["measure"]["bound"] == {"kind": "integer", "ty": "u32", "value": "3"}
        evidence["rows"] = rows
        request = {"target": "linux-x86_64", "package_name": NAME, "expected_version_hash": evidence["version"]}
        wrong = client.call("build_package", {**request, "expected_version_hash": "0" * 64}, succeeds=False)
        assert wrong["code"] == "MissingDependency", wrong
        evidence["stale"] = {"version": wrong}
        evidence["inputs"] = []
        for level in (0, 3):
            request["optimize"] = bool(level)
            built = client.call("build_package", request)
            assert built["verification_status"] == "unchecked" and built["version_hash"] == evidence["version"]
            inputs = built["build_inputs"]
            assert {b["impl_hash"] for b in inputs["bindings"]} == set(evidence["pins"].values())
            evidence["inputs"].append(inputs)
            execute(work, built, level)
            if level == 0:
                client.call("build_package", {**request, "expected_build_inputs": inputs})
                for mutation in ("cold", "counted", "target", "rustc", "capability_graph_digest", "generated_source_sha256"):
                    stale = deepcopy(inputs)
                    if mutation == "target":
                        stale["target"] = "linux-i686"
                    elif mutation == "rustc":
                        stale["rustc"] += "-other-toolchain"
                    elif mutation in ("capability_graph_digest", "generated_source_sha256"):
                        stale[mutation] = "0" * 64
                    else:
                        selected, = [b for b in stale["bindings"] if b["impl_hash"] == evidence["pins"][mutation]]
                        selected["impl_hash"] = evidence["pins"]["skipped"]
                    refused = client.call("build_package", {**request, "expected_build_inputs": stale}, succeeds=False)
                    assert refused["code"] == "MissingDependency", refused
                    evidence["stale"][mutation] = refused
            print(store, evidence["version"], level, built["verification_status"], flush=True)
    return evidence


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = {store: exercise(args.server.resolve(strict=True), Path(tmp) / store, store)
                  for store in ("file", "sqlite")}
        for field in ("version", "pins", "rows", "proof", "inputs"):
            assert result["file"][field] == result["sqlite"][field], field
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")

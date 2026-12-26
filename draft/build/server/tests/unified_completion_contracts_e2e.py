"""Result-only postconditions on real hosted completion and settlement paths."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from completion_wait_e2e import wait_operations
from completion_protocol_checks import digest as canonical_digest, replace_receipts, verify_model
from mcp_e2e import local, scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_hosted_e2e import ROOT, TARGET, TASK, definition, setup
from unified_stdlib_vector_e2e import run_native_witness
from unified_size_spelling_e2e import apply, digest
from unified_stdlib_byte_sequence_e2e import clean_git_package

ORIGINAL = {op["id"]: (op["signature"], op["canonical_body"]) for op in wait_operations()
            if op["op"] == "put_function"}
VIEW = """let view = match builtin::task_completion(peer) {
    Some(view) => view, None => return -1i64,
};"""
READY = """{ %s
    if !builtin::task_completion_is_ready(&view) { return 0i64; }
    if !builtin::task_completion_wait_for(&view, 0u32).await { return -2i64; }
    1i64
}""" % VIEW
COMPLETED = """{ %s
    builtin::task_completion_wait(&view).await;
    if !builtin::task_completion_is_ready(&view) { return -2i64; }
    if !builtin::task_completion_wait_yield_for(&view, 0u32).await { return -3i64; }
    1i64
}""" % VIEW
# Only the runner can match both settled results. A cancelled peer is
# ready for the next observation even though its outcome was None.
DRIVER = ORIGINAL["main"][1].replace("let first =", """let view_first = builtin::task_cancel_new();
    let view_second = builtin::task_cancel_new();
    match builtin::task_run_cancellable_pair_i64(
        &view_first, waits::require_ready(&waiter), &view_second, waits::require_completed(&waiter)) {
        Some(checked) => match (checked.first, checked.second) {
            (Some(1), Some(1)) => (),
            _ => return 5,
        },
        None => return 6,
    }
    let first =""")
SIG = ORIGINAL["observe"][0]
SOURCES = {**ORIGINAL, "require_ready": (SIG, READY), "require_completed": (SIG, COMPLETED),
           "main": ("() -> ExitStatus", DRIVER)}
DOMAINS = {"observe": [-2, -1, 23], "producer": [19], "cancel_waiter": [-2, -1, 31],
           "require_ready": [-1, 0, 1], "require_completed": [-1, 1], "main": list(range(7))}


def contract(name, domain):
    predicate = " or ".join("result == " + str(value) for value in domain)
    return {"op": "put_contract", "id": name, "rules": [{"kind": "ensures", "predicate": predicate}]}


def author(client, runtime, library=False):
    package = "wait_results" if library else "waits"
    sources = dict(SOURCES)
    domains = dict(DOMAINS)
    if library:
        del sources["main"], domains["main"]
        pair = """{
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &first, waits::observe(&second), &second, waits::producer()) {
                Some(pair) => match (pair.first, pair.second) {
                    (Some(23), Some(19)) => 1i64,
                    _ => 0i64,
                },
                None => -1i64,
            }
        }"""
        cancel = pair.replace("waits::producer()", "waits::cancel_waiter(&first)").replace("Some(19)", "Some(31)")
        unavailable = pair.replace("&second, waits::producer()", "&first, waits::producer()")
        for name, source, values in [
            ("require_ok", pair, [-1, 0, 1]),
            ("cancelled", cancel, [-1, 0]),
            ("unavailable", unavailable, [-1]),
            ("impossible", pair.replace("Some(19)", "Some(18)"), [-1, 0]),
        ]:
            sources[name] = ("() -> I64", source)
            domains[name] = values
    ops = setup(runtime, TASK)
    ops.extend(contract("c_" + name, domain) for name, domain in domains.items())
    w = apply(client, create(client, package), "contracts", ops)
    contracts = w["identities"]
    ops = []
    for name, (sig, body) in sources.items():
        definition_ops = definition(package, name, sig, body.replace("waits::", package + "::"))
        definition_ops[0]["provided_contract"] = definition_ops[1]["public_contract"] = contracts["c_" + name]
        ops.extend(definition_ops)
    if not library:
        ops.append({"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None})
    w = apply(client, w, "bodies", ops)
    checked = verify(client, w)
    report = checked["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED"
    funcs = checked["scheduling_projection"]["functions"]
    names = {w["identities"][n]: n for n in domains}
    assert set(names) == set(funcs)
    for key, effect in funcs.items():
        n = names[key]
        if effect["submitted"]:
            assert effect["known_may_mask"] == 16 and not effect["inline"]
        else:
            assert effect["known_may_mask"] == (2 if n == "producer" else 6)
            assert effect["forbids"]["thread_block"]["status"] == "satisfied"
    protocol = report["completion_protocol"]
    assert protocol["profile"] == "llmlang.local-pair-protocol/v1"
    boundaries = {row["primitive"]: row for row in report["primitive_boundaries"]}
    assert set(boundaries) == {"builtin__" + task for task in TASK}
    for primitive, row in boundaries.items():
        link = row["completion_protocol"]
        assert row["status"] == link["implementation_status"] == "ASSUMED"
        assert row["target"] == TARGET
        assert link["entry"] == primitive.removeprefix("builtin__")
        assert link["source_hash"] == protocol["syntax"]["source_hash"]
        assert link["function_hash"] == protocol["syntax"]["functions"][link["entry"]]
        assert link["model_hash"] == protocol["model_hash"]
        assert link["binding_hash"] == canonical_digest([
            protocol["profile"], link["source_hash"], link["model_hash"], link["entry"], link["arity"],
            TARGET, row["implementation_hash"], row["primitive_runtime_digest"], row["primitive_contract_hash"]])
    checks = report["concurrency_checks"]
    assert len(checks) == (26 if library else 17), len(checks)
    for c in checks:
        key = c["implementation_hash"]
        assert c["model"] == "llmlang.hosted-completion.v2" and c["status"] == "VERIFIED"
        assert c["possible_results"] == domains[names[key]], (names[key], c["possible_results"])
        assert c["primitive_assumptions"]
        selected = {pin for _, pin in funcs[key]["submitted"]}
        assert {worker["implementation_hash"] for worker in c["completion"]["workers"].values()} == selected
        for a in c["primitive_assumptions"]:
            boundary = boundaries[a["primitive"]]
            assert a["protocol"] == boundary["completion_protocol"]
            assert a["contract_hash"] == boundary["primitive_contract_hash"] and a["calls"]
            assert a["runtime_digest"] == boundary["primitive_runtime_digest"]
            for edge in a["calls"]:
                assert edge["caller_impl_hash"] in selected | {key}
                assert edge["callee_impl_hash"] == a["implementation_hash"]
                assert edge["obligation_hash"] and edge["verification_context_hash"]
    pub = publish(client, w)
    return pub, checked, w["identities"]


def refusals(client):
    # Validate edits against the actual published worker table and selectors.
    errors = {}
    for label, source, expected, wrong in [
        ("no_view", COMPLETED, [1], -1),
        ("timeout", "{ %s if !builtin::task_completion_wait_for(&view, 0u32).await { return 0i64; } 1i64 }" % VIEW,
         [-1, 1], 0),
        ("cancel_is_not_terminal", "{ %s if !builtin::task_cancel(peer) { return -2i64; } if !builtin::task_completion_is_ready(&view) { return 0i64; } 1i64 }" % VIEW,
         [-1, -2, 1], 0),
        ("ready_is_not_pending", READY, [-1, 0], 1),
    ]:
        w = client.call("open_workspace", {"package_name": "waits"})
        ops = definition("waits", label, SIG, source)
        ops[0]["provided_contract"] = ops[1]["public_contract"] = local("claim")
        w = apply(client, w, label, [contract("claim", expected), *ops])
        reply = client.call("verify_workspace", scope(w))
        assert not reply["report"]["ok"], label
        checks = reply["report"]["report"]["concurrency_checks"]
        rejected = [c for c in checks if c["status"] == "REJECTED"]
        assert {c["kind"] for c in rejected} == {"body_conformance", "public_refinement"}, checks
        assert all(c["result"] == wrong and c["witness"]["source_confirmed"] for c in rejected)
        failed = client.call("commit_workspace", scope(w), succeeds=False)
        assert failed["code"] == "VerificationFailed", failed
        errors[label] = rejected[0]["witness"]
    return errors


def reject_false_success(client):
    w = client.call("open_workspace", {"package_name": "wait_results"})
    source = """{
        let shared = builtin::task_cancel_new();
        match builtin::task_run_cancellable_pair_i64(
            &shared, wait_results::producer(), &shared, wait_results::producer()) {
            Some(pair) => match (pair.first, pair.second) {
                (Some(19), Some(19)) => 1i64,
                _ => 0i64,
            },
            None => -1i64,
        }
    }"""
    ops = definition("wait_results", "false_success", "() -> I64", source)
    ops[0]["provided_contract"] = local("actual")
    ops[1]["public_contract"] = local("claim")
    w = apply(client, w, "false_success", [contract("actual", [-1]), contract("claim", [1]), *ops])
    reply = client.call("verify_workspace", scope(w))
    assert not reply["report"]["ok"]
    checks = [c for c in reply["report"]["report"]["concurrency_checks"]
              if c["implementation_hash"] == w["identities"]["false_success"]]
    assert {c["kind"]: c["status"] for c in checks} == {
        "body_conformance": "VERIFIED", "public_refinement": "REJECTED"}
    rejected, = (c for c in checks if c["status"] == "REJECTED")
    assert rejected["result"] == -1 and rejected["witness"]["event"] == "not_admitted"
    assert client.call("commit_workspace", scope(w), succeeds=False)["code"] == "VerificationFailed"
    return rejected["witness"]


def stale(client, tables, ids):
    package = "wait_results"
    w = client.call("open_workspace", {"package_name": package})
    api, = (key for key, row in tables["interfaces"].items() if row["name"] == package + ".producer")
    old = ids["producer"]
    sig, body = ORIGINAL["producer"]
    op = definition(package, "producer", sig, body.replace("19i64", "18i64"))[0]
    changed = apply(client, w, "stale", [
        dict(op, provided_contract=tables["functions"][old]["providedContractHash"]),
        {"op": "bind", **TARGET, "interface": api, "implementation": local("producer"),
         "expected_implementation": old},
    ])
    new = changed["identities"]["producer"]
    checks = client.call("verify_workspace", scope(changed))["report"]["report"]["concurrency_checks"]
    failures = [c for c in checks if c["implementation_hash"] == new]
    assert {c["kind"] for c in failures} == {"body_conformance", "public_refinement", "call_refinement"}
    assert all(c["status"] == "REJECTED" and c["result"] == 18 for c in failures)
    affected = [c for c in checks if c["implementation_hash"] == ids["impossible"]]
    assert len(affected) == 2
    for c in affected:
        assert c["status"] == "UNSUPPORTED" and 1 in c["possible_results"]
        assert c["completion"]["workers"]["wait_results.producer"]["implementation_hash"] == new
    assert client.call("commit_workspace", scope(changed), succeeds=False)["code"] == "VerificationFailed"
    return {"before": old, "after": new}


def native(client, work, name, version):
    for level in (0, 3):
        built = client.call("build_package", {"package_name": name, "target": "linux-x86_64",
                            "expected_version_hash": version, "optimize": bool(level)})
        assert built["verification_status"] == "unchecked"
        if name == "waits":
            subprocess.run([built["artifact"]], check=True, timeout=10)
        else:
            program = "fn main() {"
            for driver, expected in [("require_ok", 1), ("cancelled", 0), ("unavailable", -1), ("impossible", 0)]:
                symbol = built["exports"][name + "." + driver]
                program += f"assert_eq!(llmlang_native::{symbol}(), {expected});"
            run_native_witness(work, built, level, "library", program + "}")


def protocol(work):
    runtime = Path(__file__).resolve().parents[3] / "src/server/native_local_tasks.rs"
    scoped = Path(__file__).resolve().with_name("fixtures") / "scoped_movable_child_join.rs"
    source = work / "completion_protocol.rs"
    probe = scoped.with_name("completion_protocol.rs")
    source.write_text(f'include!("{runtime}");\ninclude!("{scoped}");\ninclude!("{probe}");\n')
    filters = ["completion_wait", "completion_deadline", "cancelling_timed_wait",
               "ready_result_cannot", "parked_frame_settles", "pre_cancelled_frame",
               "typed_task_locals_are_destroyed", "request_during_cleanup", "completed_frame_is_dropped",
               "completion_protocol_cancel_after_ready_yield"]
    results = {}
    for level in (0, 3):
        binary = work / f"completion-protocol-{level}"
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
                        "--test", source, "-o", binary], check=True, timeout=90)
        run = subprocess.run([binary, "--test-threads=1", *filters], capture_output=True, text=True,
                             check=True, timeout=20)
        cases = [line.split()[1] for line in run.stdout.splitlines() if line.endswith(" ... ok")]
        assert len(cases) >= 12, run.stdout
        results[f"O{level}"] = cases
    return results


def exercise(binary, work, store):
    pubs, receipts, rows = {}, {}, {}
    with session(binary, work / "author", store) as client:
        runtime = client.call("import_package", {"path": str(ROOT / "builtin")})
        pubs["builtin"] = dict(runtime, package_name="builtin", package_path=str(ROOT / "builtin"))
        for library in (False, True):
            pub, checked, ids = author(client, runtime, library)
            name = pub["package_name"]
            pubs[name] = pub
            receipts[name] = checked
            tables = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
            rows[name] = tables["functions"]
            for row in rows[name].values():
                assert row["canonicalBody"] and row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            if library:
                errors["false_success"] = reject_false_success(client)
                changed = stale(client, tables, ids)
            else:
                errors = refusals(client)
    paths = {n: clean_git_package(work / n, p) for n, p in pubs.items()}
    with session(binary, work / "clean", store) as client:
        for name, path in paths.items():
            loaded = client.call("import_package", {"path": str(path)})
            assert loaded["version_hash"] == pubs[name]["version_hash"]
    evidence = {}
    for attempt in range(3):
        if attempt == 1:
            originals = replace_receipts(work / "clean" / "proof-cache",
                                         receipts["wait_results"]["report"]["report"]["concurrency_checks"])
        with session(binary, work / "clean", store) as client:
            for name, prior in receipts.items():
                reply = verify(client, client.call("open_workspace", {"package_name": name}))
                assert reply["scheduling_projection"] == prior["scheduling_projection"]
                report = reply["report"]["report"]
                assert report["concurrency_checks"] == prior["report"]["report"]["concurrency_checks"]
                assert report["completion_protocol"] == prior["report"]["report"]["completion_protocol"]
                assert report["primitive_boundaries"] == prior["report"]["report"]["primitive_boundaries"]
                assert client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"] == rows[name]
                if attempt == 1 and name == "wait_results":
                    assert report["reused_concurrency_checks"] == len(report["concurrency_checks"]) - len(originals)
                    assert all(path.read_bytes() == original for path, original in originals.items())
                if attempt == 2:
                    assert report["reused_concurrency_checks"] == len(report["concurrency_checks"])
                    native(client, work, name, pubs[name]["version_hash"])
                    evidence[name] = {"protocol": report["completion_protocol"], "checks": report["concurrency_checks"], "effects": reply["scheduling_projection"],
                                      "reused": report["reused_concurrency_checks"]}
    return {"versions": {n: p["version_hash"] for n, p in pubs.items()}, "proofs": evidence,
            "refusals": errors, "stale": changed, "linux_x86_64": "unchecked O0/O3"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        runs = [exercise(args.server.resolve(strict=True), Path(tmp) / store, store) for store in ("file", "sqlite")]
        observations = protocol(Path(tmp))
    assert runs[0] == runs[1]
    runs[0]["unchecked_protocol"] = observations
    assert runs[0]["proofs"]["waits"]["protocol"] == runs[0]["proofs"]["wait_results"]["protocol"]
    runs[0]["model_checks"] = verify_model(runs[0]["proofs"]["waits"]["protocol"])
    if args.evidence:
        args.evidence.write_text(json.dumps(runs[0], sort_keys=True, indent=2) + "\n")
    print("Completion contracts passed on File and SQLite", runs[0]["versions"])

"""Resource exits and retained controls after a selected, settled pair."""
import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from completion_protocol_checks import digest as canonical
from settlement_checks import check_settlement
from deferred_checks import check_deferred
from entry_checks import check_entry
from lifecycle_checks import check_lifecycle
from synchronization_checks import check_synchronization
from mcp_e2e import local, scope
from unified_completion_contracts_e2e import ORIGINAL, SIG, contract
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_hosted_e2e import ROOT, TARGET, TASK, definition, setup
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package

NAME = "retained"
READ = """{
    let first = match builtin::task_completion(peer) {
        Some(v) => v, None => return -1i64,
    };
    if !builtin::task_completion_is_ready(&first) { return 0i64; }
    let second = match builtin::task_completion(peer) {
        Some(v) => v, None => return -1i64,
    };
    if builtin::task_cancel(peer) { return 0i64; }
    if !builtin::task_completion_wait_for(&second, 1u32).await { return 0i64; }
    builtin::task_completion_wait(&first).await;
    if !builtin::task_completion_wait_yield_for(&second, 0u32).await { return 0i64; }
    7i64
}"""
MAIN = """{
    let victim = builtin::task_cancel_new();
    let killer = builtin::task_cancel_new();
    match builtin::task_run_cancellable_pair_i64(
        &victim, retained::observe(&killer), &killer, retained::cancel_waiter(&victim)) {
        Some(pair) => match (pair.first, pair.second) {
            (None, Some(31)) => (),
            _ => return 1,
        },
        None => return 2,
    }
    let first = builtin::task_cancel_new();
    let second = builtin::task_cancel_new();
    let value = retained::read(&victim);
    let saved = value;
    let other = retained::producer();
    let moved = saved;
    match builtin::task_run_cancellable_pair_i64(&first, moved, &second, other) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(0), Some(19)) => 9,
            _ => 0,
        },
        None => 4,
    }
}"""
CASES = {
    "observe": (*ORIGINAL["observe"], [-1,-2,23]),
    "cancel_waiter": (*ORIGINAL["cancel_waiter"], [-1,-2,31]),
    "producer": (*ORIGINAL["producer"], [19]),
    "read": (SIG, READ, [-1,0,7]),
    "main": ("() -> ExitStatus", MAIN, [0,1,2,4]),
}


# The first driver checks a negative result theorem. This second driver
# distinguishes the actual results from any incidental pair mismatch.
LIVE = MAIN.replace("let victim =", """let own = builtin::task_cancel_new();
    let observer = builtin::task_cancel_new();
    match builtin::task_run_cancellable_pair_i64(
        &own, retained::read(&own), &observer, retained::producer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(0), Some(19)) => (),
            _ => return 3,
        },
        None => return 5,
    }
    let victim =""").replace("(Some(0), Some(19)) => 9,", "(Some(7), Some(19)) => (),").replace(
    "_ => 0,\n        },\n        None => 4,", """_ => return 6,
        },
        None => return 4,
    }
    let fresh = builtin::task_cancel_new();
    match builtin::task_run_cancellable_pair_i64(
        &victim, retained::producer(), &fresh, retained::producer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(19), Some(19)) => 8,
            _ => 9,
        },
        None => 0,""")


def live(binary, work, store):
    with session(binary, work/"live", store) as client:
        runtime = client.call("import_package", {"path":str(ROOT/"builtin")})
        sources = {**CASES, "main": ("() -> ExitStatus", LIVE, list(range(7)))}
        pub, ids, report = author(client, runtime, sources)
        assert report["status"] == "PARTIALLY_VERIFIED"
        drivers = [c for c in report["concurrency_checks"] if c["implementation_hash"] == ids["main"]]
        assert len(drivers) == 2
        for c in drivers:
            assert c["possible_results"] == list(range(7))
            early, cancelled, ready, spent = c["completion"]["ownership"]["pair_sites"]
            assert early["slots"][0]["retained_from"] is None
            assert ready["slots"][0]["retained_from"] == cancelled["site"]
            assert ready["may_match"] and not spent["may_admit"]
        for level in (0,3):
            built = client.call("build_package", {"package_name":NAME, "target":"linux-x86_64",
                "expected_version_hash":pub["version_hash"], "optimize":bool(level)})
            assert built["verification_status"] == "unchecked"
            subprocess.run([built["artifact"]], check=True, timeout=15)
            print(store, "live", level, pub["version_hash"], flush=True)


def author(client, runtime, sources=CASES):
    ops = setup(runtime, TASK)
    ops.extend(contract(k+"_rule", domain) for k, (_, _, domain) in sources.items())
    ws = apply(client, create(client, NAME), "contracts", ops)
    ops = []
    for k, (sig, body, _) in sources.items():
        changes = definition(NAME, k, sig, body)
        changes[0]["provided_contract"] = changes[1]["public_contract"] = ws["identities"][k+"_rule"]
        ops.extend(changes)
    ops.append({"op":"set_entry_point", "implementation":local("main"), "expected_implementation":None})
    ws = apply(client, ws, "workers", ops)
    ids = ws["identities"]
    report = verify(client, ws)["report"]["report"]
    pub = publish(client, ws)
    if sources is CASES:
        assert pub["version_hash"] == "fa43d87cf65ed9552ac7014db887bc89db49f4da8b9e4628924ba5d17126f4d3"
    return pub, ids, report


def inspect(report, ids):
    assert report["status"] == "PARTIALLY_VERIFIED"
    boundaries = report["primitive_boundaries"]
    assert len(boundaries) == 9 and all(b["status"] == "ASSUMED" for b in boundaries)
    protocol = report["completion_protocol"]
    assert len(protocol["syntax"]["functions"]) == 33 and protocol["implementation_status"] == "ASSUMED"
    check_settlement(protocol, boundaries)
    check_deferred(protocol)
    check_entry(protocol)
    check_lifecycle(protocol["model"]["lifecycle"])
    check_synchronization(protocol)
    checks = report["concurrency_checks"]
    assert len(checks) == 14
    drivers = []
    for c in checks:
        assert c["status"] == "VERIFIED" and c["primitive_assumptions"]
        name, = [k for k in CASES if ids[k] == c["implementation_hash"]]
        assert c["possible_results"] == sorted(CASES[name][2])
        if name != "main":
            continue
        drivers.append(c)
        first, second = c["completion"]["ownership"]["pair_sites"]
        assert first["pattern"] == [None, 31] and first["may_match"]
        assert second["pattern"] == [0, 19] and not second["may_match"]
        assert second["slots"][0] == {"worker":"retained.read", "capture":0, "moves":[4,5,7],
                                     "control":2, "retained_from":first["site"], "token":2,
                                     "capture_kind":"retained", "if_admitted_results":[7]}
        assert [s["token"] for p in (first, second) for s in p["slots"]] == list(range(4))
        worker = c["completion"]["workers"]["retained.read"]
        assert worker["implementation_hash"] == ids["read"]
        assert worker["normal_results"] == [-1,0,7] and worker["retained_terminal_results"] == [7]
        assert c["completion"]["ownership_profile"] == "llmlang.hosted-local-ownership/v1"
        ledger = worker["ownership"]
        assert ledger["release_order"] == "descending_binding_id"
        assert [(s["site"], s["result"], list(range(s["live_view_count"],0,-1))) for s in ledger["lexical_exit_sites"]] == [
            (0,-1,[]), (1,0,[1]), (2,-1,[1]), (3,0,[2,1]), (4,0,[2,1]), (6,0,[2,1]), (7,7,[2,1])]
        for event, view, site in zip(ledger["suspension_sites"], [2,1,2], [4,5,6], strict=True):
            assert event["borrowed_view"] == view and event["site"] == site
            assert event["cancel_live_view_count"] == 2
            assert event["if_wait_live_drop_before_views"] == (
                ["CompletionWait.drop"] + (["TaskDeadline.drop"] if site != 5 else []))
    assert len(drivers) == 2
    return drivers


def negative(client, ids):
    tables = client.call("inspect_spg", {"package_name":NAME, "mode":"raw"})["tables"]

    def open_ws():
        return client.call("open_workspace", {"package_name": NAME})

    original = open_ws()
    for label, old, new in [
        ("spent", "&first, moved", "&first, saved"),
        ("leftover", "&second, other", "&second, retained::producer()"),
        ("cross_exit", "let victim =", "let unused = retained::producer(); let victim ="),
        ("second_take", "&second, other", "&second, moved"),
    ]:
        body = MAIN.replace(old, new)
        assert body != MAIN
        op = definition(NAME, label, CASES["main"][0], body)[0]
        refused = apply(client, original, label, [
            dict(op, provided_contract=tables["functions"][ids["main"]]["providedContractHash"])], succeeds=False)
        assert refused["code"] == "ValidationFailed", refused
        assert client.call("inspect_workspace", {"workspace_id":original["workspace_id"]})["revision"] == original["revision"]

    for name, changed in [("read", READ.replace("7i64", "0i64")),
                          ("main", MAIN.replace("read(&victim)", "read(&second)"))]:
        # A different worker can keep its public result contract yet no
        # longer rule out status 9. A fresh control has no prior settlement.
        api, = (k for k, row in tables["interfaces"].items() if row["name"] == NAME+"."+name)
        old = ids[name]
        op = definition(NAME, name, CASES[name][0], changed)[0]
        ops = [dict(op, provided_contract=tables["functions"][old]["providedContractHash"]),
               {"op":"bind", **TARGET, "interface":api, "implementation":local(name), "expected_implementation":old}]
        if name == "main":
            ops.append({"op":"set_entry_point", "implementation":local(name), "expected_implementation":old})
        ws = apply(client, open_ws(), "change-"+name, ops)
        new = ws["identities"][name]
        result = client.call("verify_workspace", scope(ws))["report"]
        assert not result["ok"]
        checks = result["report"]["concurrency_checks"]
        affected = [c for c in checks if c["implementation_hash"] == (new if name == "main" else ids["main"])]
        assert len(affected) == 2
        for c in affected:
            assert c["status"] == "UNSUPPORTED" and 9 in c["possible_results"]
            if name == "read":
                worker = c["completion"]["workers"]["retained.read"]
                assert worker["implementation_hash"] == new and worker["retained_terminal_results"] == [0]
            else:
                assert c["completion"]["ownership"]["pair_sites"][1]["slots"][0]["retained_from"] is None
        assert client.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"


def damage(directory, check, before="TaskDeadline.drop", after="TaskDeadline.skip"):
    # Keep the protobuf length and recompute the receipt integrity hash.
    # The reconstructed job must still reject the altered evidence.
    changed = json.loads(json.dumps(check).replace(before, after))
    path, = (p for p in directory.iterdir() if p.is_file() and canonical([p.name, check]).encode() in p.read_bytes())
    raw = path.read_bytes()
    old = canonical([path.name, check])
    new = canonical([path.name, changed])
    assert before.encode() in raw and old != new
    path.write_bytes(raw.replace(before.encode(), after.encode()).replace(old.encode(), new.encode()))
    return path, raw


def exercise(binary, work, store):
    with session(binary, work/"author", store) as client:
        runtime = client.call("import_package", {"path": str(ROOT / "builtin")})
        pub, ids, report = author(client, runtime)
        drivers = inspect(report, ids)
        negative(client, ids)
        archive = clean_git_package(work/"git", pub)
    state = work/"restored"
    with session(binary, state, store) as client:
        client.call("import_package", {"path":str(ROOT/"builtin")})
        assert client.call("import_package", {"path":str(archive)})["version_hash"] == pub["version_hash"]
        original = verify(client, client.call("open_workspace", {"package_name":NAME}))["report"]["report"]
        assert original["concurrency_checks"] == report["concurrency_checks"]
    path, prior = damage(state/"proof-cache", drivers[0])
    protocol = report["completion_protocol"]
    reduced = dict(protocol["model"])
    del reduced["synchronization"]
    stale, saved = damage(state/"proof-cache", drivers[1], protocol["model_hash"],
                          canonical([protocol["profile"], reduced]))
    assert stale != path
    for expected in (12,14):
        with session(binary, state, store) as client:
            current = verify(client, client.call("open_workspace", {"package_name":NAME}))["report"]["report"]
            assert current["concurrency_checks"] == report["concurrency_checks"]
            assert current["reused_concurrency_checks"] == expected
            assert path.read_bytes() == prior and stale.read_bytes() == saved
            if expected == 14:
                for level in (0,3):
                    built = client.call("build_package", {"package_name":NAME, "target":"linux-x86_64",
                        "expected_version_hash":pub["version_hash"], "optimize":bool(level)})
                    assert built["verification_status"] == "unchecked"
                    subprocess.run([built["artifact"]], check=True, timeout=15)
                    print(store, level, pub["version_hash"], flush=True)
    live(binary, work, store)
    return report["concurrency_checks"]


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        results = [exercise(Path(sys.argv[1]).resolve(), Path(work)/store, store) for store in ("file","sqlite")]
        assert results[0] == results[1]

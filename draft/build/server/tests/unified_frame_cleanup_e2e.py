"""Cold ownership, cancellation checkpoints and settlement through public MCP."""
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cleanup_effects_e2e import operation, setup
from unified_completion_contracts_e2e import VIEW
from unified_cycle_e2e import verify
from unified_duplicates_e2e import session
from unified_hosted_e2e import ROOT, TARGET, definition
from unified_retained_completion_e2e import CASES, NAME, SIG, author, damage
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package

REQUEST = """{
    if builtin::task_cancel(peer) { return 5i64; }
    6i64
}"""
PARK = """{ %s
    if !builtin::task_cancel(peer) { return 6i64; }
    if builtin::task_cancel(peer) { return 8i64; }
    builtin::task_yield().await;
    7i64
}""" % VIEW
WAIT = PARK.replace("builtin::task_yield().await;", """if builtin::task_completion_wait_for(&view, 0u32).await {
        return 9i64;
    }""")
# Consume two cold tokens per pair. Check actual None outcomes first.
# The last pair instead tests a forbidden Some match (exit 9).
MAIN = """{
    let a = builtin::task_cancel_new();
    let b = builtin::task_cancel_new();
    let victim = builtin::task_cancel_new();
    let work = retained::request(&victim);
    let moved = work;
    match builtin::task_run_cancellable_pair_i64(&a, moved, &b, retained::producer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(5), Some(19)) => (),
            _ => return 1,
        },
        None => return 2,
    }
    let c = builtin::task_cancel_new();
    let cold = retained::producer();
    let saved = cold;
    match builtin::task_run_cancellable_pair_i64(&victim, saved, &c, retained::producer()) {
        Some(pair) => match (pair.first, pair.second) {
            (None, Some(19)) => (),
            _ => return 3,
        },
        None => return 4,
    }

    let d = builtin::task_cancel_new();
    let e = builtin::task_cancel_new();
    match builtin::task_run_cancellable_pair_i64(&d, retained::park(&d), &e, retained::waiter(&e)) {
        Some(pair) => match (pair.first, pair.second) {
            (None, None) => (),
            _ => return 5,
        },
        None => return 6,
    }
    let f = builtin::task_cancel_new();
    let g = builtin::task_cancel_new();
    match builtin::task_run_cancellable_pair_i64(&f, retained::request(&f), &g, retained::producer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(5), Some(19)) => (),
            _ => return 7,
        },
        None => return 8,
    }
    let h = builtin::task_cancel_new();
    let i = builtin::task_cancel_new();
    let other = builtin::task_cancel_new();
    let token = retained::request(&other);
    let slot = token;
    match builtin::task_run_cancellable_pair_i64(&h, slot, &i, retained::producer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(5), Some(19)) => (),
            _ => return 1,
        },
        None => return 2,
    }
    let j = builtin::task_cancel_new();
    let later = retained::producer();
    let final_task = later;
    match builtin::task_run_cancellable_pair_i64(&other, final_task, &j, retained::producer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(19), Some(19)) => 9,
            _ => 0,
        },
        None => 4,
    }
}"""
SOURCES = {
    "producer": CASES["producer"],
    "request": (SIG, REQUEST, [5, 6]),
    "park": (SIG, PARK, [-1, 6, 7]),
    "waiter": (SIG, WAIT, [-1, 6, 7, 9]),
    "main": ("() -> ExitStatus", MAIN, list(range(9))),
}


def record_gate(c):
    # This exact synchronous owner already has selected releases. Neither
    # their private masks nor an all-effects declaration creates a frame ABI.
    w, ids = setup(c)
    op = operation(ids, "capture", "owned", "I64",
                   "{ builtin::task_yield().await; return p.base.first.part_value; }")[0]
    op["signature"] = "async " + op["signature"]
    for contract in ("strict", "blocking"):
        error = apply(c, w, "capture-" + contract, [dict(op, provided_contract=ids[contract])], succeeds=False)
        assert "no selected frame release" in error["message"], error


def stale_provider(c, ids):
    # Preserve the interface and result contract but remove the request.
    # Returning 5 now permits the next cold producer to run.
    tables = c.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]
    api, = (k for k, row in tables["interfaces"].items() if row["name"] == NAME + ".request")
    ws = c.call("open_workspace", {"package_name": NAME})
    for key, body in [
        ("spent", MAIN.replace("let moved = work;", "let moved = work; let again = work;")),
        ("leak", MAIN.replace("let moved = work;", "let moved = work; let lost = retained::producer();")),
    ]:
        bad = definition(NAME, key, "() -> ExitStatus", body)[0]
        bad["provided_contract"] = tables["functions"][ids["main"]]["providedContractHash"]
        error = apply(c, ws, key, [bad], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    old = ids["request"]
    op = definition(NAME, "request", SIG, "{ builtin::task_yield().await; 5i64 }")[0]
    edit = apply(c, ws, "new-provider", [
        dict(op, provided_contract=tables["functions"][old]["providedContractHash"]),
        {"op": "bind", **TARGET, "interface": api, "implementation": local("request"), "expected_implementation": old},
    ])
    reply = c.call("verify_workspace", scope(edit))["report"]
    assert not reply["ok"]
    drivers = [r for r in reply["report"]["concurrency_checks"] if r["implementation_hash"] == ids["main"]]
    assert len(drivers) == 2
    for r in drivers:
        assert r["status"] == "UNSUPPORTED" and 9 in r["possible_results"]
        assert r["completion"]["workers"]["retained.request"]["implementation_hash"] == edit["identities"]["request"]
        assert r["completion"]["ownership"]["pair_sites"][-1]["may_match"]
    assert c.call("commit_workspace", scope(edit), succeeds=False)["code"] == "VerificationFailed"


def exercise(binary, root, store):
    with session(binary, root / "gate", store) as c:
        record_gate(c)
    with session(binary, root / "author", store) as c:
        runtime = c.call("import_package", {"path": str(ROOT / "builtin")})
        pub, ids, report = author(c, runtime, SOURCES)
        assert all(b["status"] == "ASSUMED" for b in report["primitive_boundaries"])
        checks = report["concurrency_checks"]
        selected = [r for r in checks if r["implementation_hash"] == ids["main"]]
        assert len(selected) == 2
        for r in selected:
            assert r["status"] == "VERIFIED" and r["possible_results"] == SOURCES["main"][2]
            first, second, parked, winner, last, refused = r["completion"]["ownership"]["pair_sites"]
            assert first["slots"][0]["moves"] == [3, 4]
            slot = second["slots"][0]
            assert slot["pre_cancelled_at"] == first["site"] and slot["moves"] == [6, 7]
            assert slot["if_admitted_results"] == [] and second["may_match"]
            assert not refused["may_match"] and refused["slots"][0]["pre_cancelled_at"] == last["site"]
            assert [s["if_admitted_results"] for s in parked["slots"]] == [[6], [6]]
            assert winner["may_match"] and 5 in winner["slots"][0]["if_admitted_results"]
        stale_provider(c, ids)
        archive = clean_git_package(root / "git", pub)
    state = root / "restore"
    with session(binary, state, store) as c:
        c.call("import_package", {"path": str(ROOT / "builtin")})
        assert c.call("import_package", {"path": str(archive)})["version_hash"] == pub["version_hash"]
        assert verify(c, c.call("open_workspace", {"package_name": NAME}))["report"]["report"]["concurrency_checks"] == checks
    path, original = damage(state / "proof-cache", selected[0], "pre_cancelled_at", "pre_cancelled_no")
    with session(binary, state, store) as c:
        rebuilt = verify(c, c.call("open_workspace", {"package_name": NAME}))["report"]["report"]
        assert rebuilt["concurrency_checks"] == checks and path.read_bytes() == original
        assert rebuilt["reused_concurrency_checks"] == len(checks) - 1
        for level in (0, 3):
            built = c.call("build_package", {"package_name": NAME, "target": "linux-x86_64",
                "expected_version_hash": pub["version_hash"], "optimize": bool(level)})
            assert built["verification_status"] == "unchecked"
            subprocess.run([built["artifact"]], check=True, timeout=15)
    print(store, pub["version_hash"], len(checks), flush=True)
    return checks


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        results = [exercise(Path(sys.argv[1]).resolve(), Path(work) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]

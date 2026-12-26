"""Admitted local pair controls through typed MCP, exact receipt replay and Linux dispatch."""
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_completion_contracts_e2e import VIEW
from unified_cycle_e2e import verify
from unified_duplicates_e2e import session
from unified_hosted_e2e import ROOT, TARGET, definition
from unified_retained_completion_e2e import CASES, NAME, SIG, author, damage
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package

OBSERVE = """{ %s
    if !builtin::task_completion_wait_for(&view, 0u32).await { return 0i64; }
    7i64
}""" % VIEW


def pair(control, value):
    return """{
    let first = builtin::task_cancel_new();
    let second = builtin::task_cancel_new();
    let detached = builtin::task_cancel_new();
    let work = retained::probe(&%s);
    let moved = work;
    match builtin::task_run_cancellable_pair_i64(&first, moved, &second, retained::producer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(%d), Some(19)) => 9,
            _ => 0,
        },
        None => 4,
    }
}""" % (control, value)


# No wait can publish the current slot before its own cleanup. The other
# admitted slot may or may not be ready. The third control has no target.
SHAPES = {
    "main": ("first", -1, "own", [0]),
    "sibling": ("second", -1, "peer", [0, 7]),
    "unattached": ("detached", 7, "detached", [-1]),
}
SOURCES = {"probe": (SIG, OBSERVE, [-1, 0, 7]), "producer": CASES["producer"]}
for name, (control, value, _, _) in SHAPES.items():
    body = pair(control, value)
    if name == "main":
        SOURCES[name] = ("() -> ExitStatus", body, [0, 4])
    else:
        for result in (0, 4, 9):
            body = body.replace(f"=> {result},", f"=> {result}i64,")
        SOURCES[name] = ("() -> I64", body, [0, 4])


def rebind(client, ids):
    tables = client.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]
    old = ids["probe"]
    api, = (k for k, row in tables["interfaces"].items() if row["name"] == NAME + ".probe")
    op = definition(NAME, "probe", SIG, OBSERVE.replace("return 0i64", "return -1i64"))[0]
    edit = apply(client, client.call("open_workspace", {"package_name": NAME}), "new-provider", [
        dict(op, provided_contract=tables["functions"][old]["providedContractHash"]),
        {"op": "bind", **TARGET, "interface": api, "implementation": local("probe"), "expected_implementation": old},
    ])
    result = client.call("verify_workspace", scope(edit))["report"]
    assert not result["ok"]
    changed = [c for c in result["report"]["concurrency_checks"] if c["implementation_hash"] == ids["main"]]
    assert len(changed) == 2
    for check in changed:
        assert check["status"] == "UNSUPPORTED" and check["possible_results"] == [0, 4, 9]
        assert check["completion"]["workers"]["retained.probe"]["implementation_hash"] == edit["identities"]["probe"]
    assert client.call("commit_workspace", scope(edit), succeeds=False)["code"] == "VerificationFailed"


def exercise(binary, root, store):
    with session(binary, root / "author", store) as client:
        runtime = client.call("import_package", {"path": str(ROOT / "builtin")})
        pub, ids, report = author(client, runtime, SOURCES)
        checks = report["concurrency_checks"]
        for name, (_, _, kind, values) in SHAPES.items():
            selected = [c for c in checks if c["implementation_hash"] == ids[name]]
            assert {c["kind"] for c in selected} == {"body_conformance", "public_refinement"}
            for check in selected:
                assert check["status"] == "VERIFIED" and check["possible_results"] == [0, 4]
                assert check["completion"]["workers"]["retained.probe"]["normal_results"] == [-1, 0, 7]
                site, = check["completion"]["ownership"]["pair_sites"]
                slot = site["slots"][0]
                assert slot["capture_kind"] == kind and slot["if_admitted_results"] == values
                assert slot["moves"] == [3, 4] and not site["may_match"]
        rebind(client, ids)
        archive = clean_git_package(root / "git", pub)
    state = root / "restored"
    with session(binary, state, store) as client:
        client.call("import_package", {"path": str(ROOT / "builtin")})
        assert client.call("import_package", {"path": str(archive)})["version_hash"] == pub["version_hash"]
        reply = verify(client, client.call("open_workspace", {"package_name": NAME}))
        assert reply["report"]["report"]["concurrency_checks"] == checks
        rows = reply["scheduling_projection"]["functions"]
        assert rows[ids["probe"]]["known_may_mask"] == 6
        assert rows[ids["main"]]["known_may_mask"] == 16
    driver = next(c for c in checks if c["implementation_hash"] == ids["unattached"])
    path, original = damage(state / "proof-cache", driver, "detached", "attached")
    for lost in (1, 0):
        with session(binary, state, store) as client:
            report = verify(client, client.call("open_workspace", {"package_name": NAME}))["report"]["report"]
            assert report["concurrency_checks"] == checks
            assert report["reused_concurrency_checks"] == len(checks) - lost and path.read_bytes() == original
            if not lost:
                for level in (0, 3):
                    built = client.call("build_package", {"package_name": NAME, "target": "linux-x86_64",
                        "expected_version_hash": pub["version_hash"], "optimize": bool(level)})
                    assert built["verification_status"] == "unchecked"
                    subprocess.run([built["artifact"]], check=True, timeout=15)
    print(store, pub["version_hash"], len(checks), flush=True)
    return checks


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        results = [exercise(Path(sys.argv[1]).resolve(), Path(work) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]

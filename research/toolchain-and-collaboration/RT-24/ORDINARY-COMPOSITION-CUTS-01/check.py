"""Cut two ordinary publication sequences between Git and Toolchain persistence."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
from tempfile import TemporaryDirectory

BASE = "bca03c57a5e3ea9eee960cc7916637c314990f41"
ROOT = Path("research/toolchain-and-collaboration")
TRACKED = ROOT / "RT-24/GIT-TRACKED-PACKAGE-RECOVERY-01"
PERSISTENT = ROOT / "RT-19/PERSISTENT-MCP-WORKSPACE-RECOVERY-01"
ARCHIVE = ROOT / "RT-24/SNAPSHOT-MAPPING-RECOVERY-01/evidence.json"
HISTORIES = {"body_edit": ("presentation_rename", "body_edit"),
             "same_value_recreation_in_slot": ("body_edit", "same_value_recreation_in_slot")}
BRANCH = "refs/heads/main"
BACKEND = "sqlite"
CUT = 74
TOKEN_KEY = "RT24_COMPOSITION_MCP_TOKEN"


def module(path, name):
    """Load the exact fixture implementation without installing software."""
    spec = importlib.util.spec_from_file_location(name, path)
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


def inputs(checkout, server):
    """Check current and historical sources before using the ordinary interfaces."""
    paths = (TRACKED / "check.py", TRACKED / "protocol.json", PERSISTENT / "run.py", ARCHIVE,
             Path("draft/src/server/main.rs"), Path("draft/src/server/lib.rs"))
    sources = {}
    for relative in paths:
        data = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{relative}"])
        assert (checkout / relative).read_bytes() == data
        sources[str(relative)] = sha256(data).hexdigest()
    fixture = module(checkout / TRACKED / "check.py", "git_package_producer")
    persistent = module(checkout / PERSISTENT / "run.py", "persistent_toolchain_view")
    ordinary, previous = fixture.pinned_inputs(checkout, server)
    data = json.loads((checkout / ARCHIVE).read_bytes())
    archive = {name: {"history": data["archived_history_outcomes"][name],
                      "policies": {key: sorted(row["exits"]) for key, row in data["recovery_cases"][name].items()}}
               for name in HISTORIES}
    return fixture, ordinary, persistent, sources | previous, archive


def cut_worker(checkout, order, repo, old, new, endpoint, payload, snapshot):
    """Perform just one ordinary operation, then terminate before the driver replies."""
    if order == "git_first":
        fixture = module(Path(checkout) / TRACKED / "check.py", "cut_git_package")
        fixture.git(repo, "update-ref", BRANCH, new, old)
        assert fixture.git_text(repo, "rev-parse", BRANCH) == new
    else:
        persistent = module(Path(checkout) / PERSISTENT / "run.py", "cut_catalog")
        with persistent.client("independent", endpoint, os.environ[TOKEN_KEY]) as client:
            imported = client.call("import_package", {"path": payload})
            assert imported["snapshot_id"] == snapshot and imported["verification_status"] == "unchecked"
    os._exit(CUT)


def observe(fixture, persistent, repo, catalog):
    """Read exact Git head and the persisted ordinary catalog using independent APIs."""
    state = persistent.read_catalog(catalog, BACKEND, "state")
    assert persistent.read_catalog(catalog, BACKEND, "pending") is None
    return {"head": fixture.git_text(repo, "rev-parse", BRANCH),
            "snapshots": sorted(state["snapshots"])}


def import_tree(fixture, ordinary, client, scratch, repo, generation, expected, interface):
    """Reconstruct the nominated Git tree and independently check its imported SPG."""
    with TemporaryDirectory(prefix="reopen-", dir=scratch) as directory:
        clone = Path(directory) / "clone"
        fixture.git(scratch, "clone", "--quiet", "--no-local", str(repo), str(clone))
        tracked = fixture.verify_tree(clone, generation)
        assert tracked == expected["files"]
        alias = json.loads((clone / fixture.MAPPING).read_text())
        path = clone / fixture.PAYLOAD
        imported = client.call("import_package", {"path": str(path)})
        assert imported["verification_status"] == "unchecked"
        result = ordinary.observe_package(client, imported | {"package_path": str(path)},
                                          alias["edge"]["caller"], interface)
        assert result == expected["artifact"]
        assert all(result[key] == alias[key] for key in ("snapshot", "version", "selected", "edge"))
        return {"commit": generation["commit"], "tree": generation["tree"], "snapshot": imported["snapshot_id"],
                "verified_members": len(tracked), "selected": result["selected"], "caller_edge": result["edge"],
                "import_status": imported["verification_status"]}


def experiment(checkout, server, fixture, ordinary, persistent, case, source, before, after, roster, interface, order):
    """Run and restart one sequence; select only the public Git head during recovery."""
    repo = case / "publication"
    stage = case / "prepared"
    catalog = case / "catalog"
    catalog.mkdir()
    for destination in (repo, stage):
        fixture.git(case, "clone", "--quiet", "--no-local", str(source), str(destination))
    fixture.git(repo, "switch", "--quiet", "--detach", before["commit"])
    fixture.git(repo, "update-ref", BRANCH, before["commit"])
    old = roster[before["export"]]
    new = roster[after["export"]]
    assert fixture.verify_tree(stage, after) == new["files"]
    assert fixture.git_text(repo, "merge-base", before["commit"], after["commit"]) == before["commit"]
    old_id, new_id = old["artifact"]["snapshot"], new["artifact"]["snapshot"]
    token = secrets.token_urlsafe(32)
    with persistent.daemon(server, catalog, BACKEND, token) as (daemon, endpoint):
        with persistent.client("independent", endpoint, token) as client:
            tools = {tool["name"]: sorted(tool["inputSchema"].get("properties", {}))
                     for tool in client.request("tools/list")["tools"]}
            assert tools["commit_workspace"] == ["expected_revision", "run_process_cases", "workspace_id"]
            assert tools["import_package"] == ["path"]
            assert not any(word in name for name in tools for word in ("mapping", "worktree", "synchronized_commit"))
            preloaded = import_tree(fixture, ordinary, client, case, repo, before, old, interface)
        initial = observe(fixture, persistent, repo, catalog)
        assert initial == {"head": before["commit"], "snapshots": [old_id]}
        caller = [sys.executable, "-B", __file__, "worker", str(checkout), order, str(repo), before["commit"],
                  after["commit"], endpoint, str(stage / fixture.PAYLOAD), new_id]
        stopped = subprocess.run(caller, env=os.environ | {TOKEN_KEY: token}, capture_output=True, timeout=90)
        assert (stopped.returncode, stopped.stdout, stopped.stderr) == (CUT, b"", b""), stopped.stderr
        interrupted = observe(fixture, persistent, repo, catalog)
        expected = {"head": after["commit"] if order == "git_first" else before["commit"],
                    "snapshots": [old_id] if order == "git_first" else sorted({old_id, new_id})}
        assert interrupted == expected
        daemon.kill()
        server_exit = daemon.wait(timeout=10)
    assert server_exit == -9
    with persistent.daemon(server, catalog, BACKEND, token) as (_, endpoint):
        restarted = observe(fixture, persistent, repo, catalog)
        assert restarted == interrupted
        with persistent.client("independent", endpoint, token) as client:
            available = new_id in restarted["snapshots"]
            result = client.call("inspect_spg", {"snapshot_id": new_id, "table": "functions"}, succeeds=available)
            if not available:
                assert result["code"] == "MissingReference"
            selected = after if restarted["head"] == after["commit"] else before
            recovered = import_tree(fixture, ordinary, client, case, repo, selected,
                                    roster[selected["export"]], interface)
            assert recovered["commit"] == restarted["head"]
            if order == "toolchain_first":
                fixture.git(repo, "update-ref", BRANCH, after["commit"], before["commit"])
            final = import_tree(fixture, ordinary, client, case, repo, after, new, interface)
            again = import_tree(fixture, ordinary, client, case, repo, after, new, interface)
            assert final == again
    last = observe(fixture, persistent, repo, catalog)
    assert last == {"head": after["commit"], "snapshots": sorted({old_id, new_id})}
    return {"before": preloaded, "initial": initial, "worker_exit": stopped.returncode,
            "worker_reply_bytes": len(stopped.stdout), "daemon_exit": server_exit, "cut": interrupted,
            "restart": restarted, "target_lookup_after_restart": "present" if available else result["code"],
            "recovered": recovered, "final": final, "final_state": last, "retry": again, "tool_fields": tools}


def run(checkout, server, scratch):
    """Execute both orderings for each mapped history and preserve exact evidence."""
    fixture, ordinary, persistent, sources, archive = inputs(checkout, server)
    source = scratch / "producer_repo"
    source.mkdir()
    try:
        history, roster, interface, refusal = fixture.record_histories(ordinary, server, scratch, source)
        generations = {item["name"]: item for item in history}
        rows = {}
        for name, (first, last) in HISTORIES.items():
            before, after = generations[first], generations[last]
            between = generations["missing_tracked_package"] if name == "same_value_recreation_in_slot" else None
            assert before["commit"] != after["commit"]
            if between:
                assert before["tree"] == after["tree"]
                assert fixture.git_text(source, "rev-parse", f"{after['commit']}^") == between["commit"]
                assert fixture.git_text(source, "rev-parse", f"{between['commit']}^") == before["commit"]
            else:
                assert fixture.git_text(source, "rev-parse", f"{after['commit']}^") == before["commit"]
            attempts = {}
            for order in ("git_first", "toolchain_first"):
                case = scratch / f"{name}-{order}"
                case.mkdir()
                attempts[order] = experiment(checkout, server, fixture, ordinary, persistent, case, source,
                                             before, after, roster, interface, order)
            rows[name] = {"predecessor": before, "target": after, "intervening": between, "attempts": attempts}
    finally:
        ordinary.mcp.shutdown_suite_daemons()
    return {"experiment": "ORDINARY-COMPOSITION-CUTS-01", "baseline": BASE, "sources_sha256": sources,
            "archive": archive, "server": fixture.fingerprint(server), "backend": BACKEND,
            "git": fixture.git_text(checkout, "--version"), "python": sys.version.split()[0],
            "seed": os.environ.get("PYTHONHASHSEED"), "histories": rows, "ordinary_retarget_refusal": refusal,
            "producer_artifacts": roster}


def main():
    """Run the ordinary client worker or the disposable replay."""
    if sys.argv[1:2] == ["worker"]:
        cut_worker(*sys.argv[2:])
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-composition-cuts-") as directory:
        payload = run(args.checkout.resolve(), args.server.resolve(), Path(directory))
    print(json.dumps(payload, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

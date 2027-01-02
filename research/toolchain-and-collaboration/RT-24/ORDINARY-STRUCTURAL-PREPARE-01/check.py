"""Observe actual Git prepare exits and ordinary persistent structural recovery."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import secrets
from select import select
import subprocess
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
RT24 = Path("research/toolchain-and-collaboration/RT-24")
STRUCTURE = RT24 / "ORDINARY-STRUCTURAL-HISTORIES-01"
DIVERGENCE = RT24 / "DIVERGENT-ORDINARY-PACKAGE-01"
CANDIDATE = RT24 / "SNAPSHOT-MAPPING-RECOVERY-01"
CUTS = RT24 / "ORDINARY-COMPOSITION-CUTS-01"
PERSISTENCE = Path("research/toolchain-and-collaboration/RT-19/PERSISTENT-MCP-WORKSPACE-RECOVERY-01/run.py")
REF = "refs/heads/selected"
BACKEND = "sqlite"


def module(path, name):
    """Load pinned prior fixture roles without commercial or remote services."""
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def pin(checkout):
    """Bind the prior study definitions, complete common/candidate matrices and ordinary sources."""
    paths = [parent / name for parent, names in (
        (STRUCTURE, ("check.py", "compare.py", "replay-37.json", "replay-91.json")),
        (DIVERGENCE, ("check.py", "compare.py", "replay-37.json", "replay-91.json")),
        (CANDIDATE, ("run.py", "evidence.json")),
        (CUTS, ("check.py", "evidence.json")),
    ) for name in names]
    paths += [PERSISTENCE, Path("draft/src/server/lib.rs"), Path("draft/src/server/main.rs"),
              Path("draft/adr/014-git-semantic-merge.md")]
    evidence = {}
    for relative in paths:
        exact = subprocess.check_output(["git", "-C", checkout, "show", f"{PROTOCOL['baseline']}:{relative}"])
        assert exact == (checkout / relative).read_bytes()
        evidence[str(relative)] = sha256(exact).hexdigest()
    return evidence


def read_selected(fixture, persistent, repo, directory):
    """Observe exact public branch and persisted catalog independently."""
    state = persistent.read_catalog(directory, BACKEND, "state")
    assert persistent.read_catalog(directory, BACKEND, "pending") is None
    return {"ref": fixture.git_text(repo, "rev-parse", REF), "snapshots": sorted(state["snapshots"])}


def schema(client):
    """Record the actual observed public Toolchain interface boundary."""
    fields = {tool["name"]: sorted(tool["inputSchema"].get("properties", {}))
              for tool in client.request("tools/list")["tools"]}
    assert fields["commit_workspace"] == ["expected_revision", "run_process_cases", "workspace_id"]
    assert fields["import_package"] == ["path"]
    assert not any("worktree" in name or "mapping" in name or "synchronized_commit" in name for name in fields)
    return {name: fields[name] for name in ("commit_workspace", "import_package")}


def prepare(fixture, repo, old, target, read):
    """Observe a real prepared transaction, then end the client input without a commit."""
    with subprocess.Popen(["git", "-C", str(repo), "update-ref", "--stdin"], env=fixture.GIT_ENV,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as tx:
        try:
            tx.stdin.write("start\n")
            tx.stdin.flush()
            assert select([tx.stdout], [], [], 5)[0] and tx.stdout.readline().strip() == "start: ok"
            tx.stdin.write(f"update {REF} {target} {old}\nprepare\n")
            tx.stdin.flush()
            assert select([tx.stdout], [], [], 5)[0]
            acknowledgement = tx.stdout.readline().strip()
            assert acknowledgement == "prepare: ok", acknowledgement
            prepared = read()
            assert prepared["ref"] == old
            tx.stdin.close()
            assert tx.wait(timeout=5) == 0
            trailing, error = tx.stdout.read(), tx.stderr.read()
            assert trailing == error == ""
        finally:
            if tx.poll() is None:
                tx.terminate()
    return {"acknowledgement": acknowledgement, "no_commit_input": True, "exit": tx.returncode, "during": prepared}


def fingerprint(raw):
    """Summarize a complete observed tracked inventory deterministically."""
    return sha256(json.dumps(raw, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def restore_structural(fixture, structural, client, clone, expected):
    """Check each Git blob, import exact path and compare the complete public structural SPG."""
    generation = expected["generation"]
    tracked = fixture.verify_tree(clone, generation)
    assert tracked == expected["files"]
    mapping = json.loads((clone / fixture.MAPPING).read_bytes())
    assert mapping == expected["mapping"]
    loaded = client.call("import_package", {"path": str(clone / fixture.PAYLOAD)})
    assert loaded["snapshot_id"] == mapping["snapshot"] and loaded["verification_status"] == "unchecked"
    inspected = structural.inspect(client, loaded | {"package_path": str(clone / fixture.PAYLOAD)}, mapping["callers"])
    assert inspected == mapping
    return {"generation": generation, "mapping": inspected, "members": len(tracked),
            "inventory_sha256": fingerprint(tracked), "status": loaded["verification_status"]}


def install_ref(fixture, repo, commit):
    """Set up a local test ref, recording its later exact publication steps."""
    fixture.git(repo, "update-ref", "--create-reflog", "-m", "fixture predecessor", REF, commit)


def structural_cut(fixture, structural, persistent, server, scratch, source, history):
    """Run one structural transition through Git prepare EOF and ordinary SQLite reopen."""
    before, after = history
    predecessor, target = (row["generation"]["commit"] for row in history)
    old, new = (row["mapping"]["snapshot"] for row in history)
    assert old != new and fixture.git_text(source, "rev-parse", f"{target}^") == predecessor
    with TemporaryDirectory(prefix="structural-cut-", dir=scratch) as directory:
        work = Path(directory)
        repo, catalog = work / "checkout", work / "catalog"
        fixture.git(work, "clone", "--quiet", "--no-local", str(source), str(repo))
        install_ref(fixture, repo, predecessor)
        initial_reflog = fixture.git_text(repo, "reflog", "show", "--format=%H", REF).splitlines()
        token = secrets.token_urlsafe(32)

        def selected():
            return read_selected(fixture, persistent, repo, catalog)

        with persistent.daemon(server, catalog, BACKEND, token) as (process, endpoint):
            with persistent.client("independent", endpoint, token) as client:
                fields = schema(client)
                retained = restore_structural(fixture, structural, client, repo, before)
                preloaded = restore_structural(fixture, structural, client, repo, after)
            warmed = selected()
            assert warmed == {"ref": predecessor, "snapshots": sorted((old, new))}
            pending_git = prepare(fixture, repo, predecessor, target, selected)
            after_eof = selected()
            assert pending_git["during"] == warmed == after_eof
            assert fixture.git_text(repo, "reflog", "show", "--format=%H", REF).splitlines() == initial_reflog
            process.kill()
            stopped = process.wait(timeout=10)
        assert stopped == -9
        with persistent.daemon(server, catalog, BACKEND, token) as (_, endpoint):
            restarted = selected()
            assert restarted == warmed
            with persistent.client("independent", endpoint, token) as client:
                recovered = restore_structural(fixture, structural, client, repo, before)
                assert recovered == retained
                fixture.git(repo, "update-ref", "-m", "exact ordinary publication", REF, target, predecessor)
                selected_after = selected()
                assert selected_after == warmed | {"ref": target}
                retry = subprocess.run(["git", "-C", str(repo), "update-ref", REF, target, predecessor],
                                       env=fixture.GIT_ENV, capture_output=True, text=True, timeout=10)
                assert retry.returncode != 0 and target in retry.stderr and predecessor in retry.stderr
                assert selected() == selected_after
                after_recovery = restore_structural(fixture, structural, client, repo, after)
                repeated = restore_structural(fixture, structural, client, repo, after)
                assert after_recovery == repeated == preloaded
            reflog = fixture.git_text(repo, "reflog", "show", "--format=%H", REF).splitlines()
            assert reflog == [target, *initial_reflog]
        assert retained["mapping"]["callers"] == preloaded["mapping"]["callers"]
        assert retained["mapping"] != preloaded["mapping"]
        return {"old_import": retained, "warm_target": preloaded, "before_prepare": warmed,
                "git_prepare": pending_git, "after_eof": after_eof, "daemon_exit": stopped,
                "restart": restarted, "first_public_recovery": recovered,
                "after_cas": selected_after, "same_old_retry": {"exit": retry.returncode, "stderr": retry.stderr},
                "final_public_recovery": after_recovery, "repeat": repeated,
                "reflog": [initial_reflog, reflog], "public_fields": fields}


def divergence_import(fixture, ordinary, client, clone, entry, interface, *, accept=True):
    """Independently reconstruct one genuine divergent package and attempt exact normal import."""
    generation = entry["generation"]
    tracked = fixture.verify_tree(clone, generation)
    assert tracked == entry["files"]
    alias = json.loads((clone / fixture.MAPPING).read_bytes())
    path = clone / fixture.PAYLOAD
    outcome = client.call("import_package", {"path": str(path)}, succeeds=accept)
    if not accept:
        assert outcome["code"] == "Conflict" and "binding version already identifies another snapshot" in outcome["message"]
        absent = client.call("inspect_spg", {"snapshot_id": alias["snapshot"], "table": "functions"}, succeeds=False)
        assert absent["code"] == "MissingReference"
        return {"import": outcome, "lookup": absent["code"], "attempted": generation,
                "attempted_snapshot": alias["snapshot"], "members": len(tracked)}
    assert outcome["verification_status"] == "unchecked" and outcome["snapshot_id"] == alias["snapshot"]
    package = ordinary.observe_package(client, outcome | {"package_path": str(path)}, alias["edge"]["caller"], interface)
    assert package == entry["artifact"]
    assert all(package[key] == alias[key] for key in ("snapshot", "version", "selected", "edge"))
    return {"generation": generation, "mapping": package, "members": len(tracked)}


def divergent_cut(fixture, ordinary, persistent, server, scratch, source, histories, interface, ours, theirs):
    """Keep one warm exact sibling and verify stale Git versus competing package admission."""
    with TemporaryDirectory(prefix="sibling-cut-", dir=scratch) as directory:
        work = Path(directory)
        repo, catalog = work / "checkout", work / "catalog"
        fixture.git(work, "clone", "--quiet", "--no-local", str(source), str(repo))
        own = histories[ours]["generation"]["commit"]
        other = histories[theirs]["generation"]["commit"]
        base = histories["ancestor"]["generation"]["commit"]
        assert fixture.git_text(repo, "merge-base", own, other) == base
        assert histories[ours]["artifact"]["version"] == histories[theirs]["artifact"]["version"]
        assert histories[ours]["artifact"]["snapshot"] != histories[theirs]["artifact"]["snapshot"]
        install_ref(fixture, repo, own)
        first_log = fixture.git_text(repo, "reflog", "show", "--format=%H", REF).splitlines()
        token = secrets.token_urlsafe(32)
        with persistent.daemon(server, catalog, BACKEND, token) as (process, endpoint):
            with persistent.client("independent", endpoint, token) as client:
                initial = divergence_import(fixture, ordinary, client, repo, histories["ancestor"], interface)
                left = divergence_import(fixture, ordinary, client, repo, histories[ours], interface)
                refused = divergence_import(fixture, ordinary, client, repo, histories[theirs], interface, accept=False)
            warmed = read_selected(fixture, persistent, repo, catalog)
            assert warmed == {"ref": own, "snapshots": sorted((initial["mapping"]["snapshot"], left["mapping"]["snapshot"]))}
            stale = subprocess.run(["git", "-C", str(repo), "update-ref", "--stdin"], env=fixture.GIT_ENV,
                                   input=f"start\nupdate {REF} {other} {base}\nprepare\n", text=True,
                                   capture_output=True, timeout=10)
            assert stale.returncode != 0 and stale.stdout.splitlines() == ["start: ok"]
            assert own in stale.stderr and base in stale.stderr and "expected" in stale.stderr, stale.stderr
            assert read_selected(fixture, persistent, repo, catalog) == warmed
            process.kill()
            stopped = process.wait(timeout=10)
        assert stopped == -9
        with persistent.daemon(server, catalog, BACKEND, token) as (_, endpoint):
            restarted = read_selected(fixture, persistent, repo, catalog)
            assert restarted == warmed
            with persistent.client("independent", endpoint, token) as client:
                recovered = divergence_import(fixture, ordinary, client, repo, histories[ours], interface)
                again = divergence_import(fixture, ordinary, client, repo, histories[theirs], interface, accept=False)
                assert recovered == left and again == refused
            assert read_selected(fixture, persistent, repo, catalog) == warmed
        last_log = fixture.git_text(repo, "reflog", "show", "--format=%H", REF).splitlines()
        assert last_log == first_log
        return {"orientation": [ours, theirs], "base": initial, "selected": left, "second_import": refused,
                "before_prepare": warmed, "stale_prepare": {"exit": stale.returncode, "stdout": stale.stdout,
                                                           "stderr": stale.stderr},
                "daemon_exit": stopped, "restart": restarted, "exact_public_recovery": recovered,
                "second_import_after_restart": again, "reflog": [first_log, last_log]}


def run(args, scratch):
    """Materialize exactly the retained history definitions, one recovery scope at a time."""
    inputs = pin(args.checkout)
    structural = module(args.checkout / STRUCTURE / "check.py", "structural_source")
    divergence = module(args.checkout / DIVERGENCE / "check.py", "divergent_source")
    persistent = module(args.checkout / PERSISTENCE, "ordinary_catalog")
    fixture, ordinary, inherited, historical = structural.pinned_inputs(args.checkout, args.server,
                                                                           args.checkout / CANDIDATE / "evidence.json")
    previous_structure = json.loads((args.checkout / STRUCTURE / "replay-37.json").read_bytes())
    previous_divergence = json.loads((args.checkout / DIVERGENCE / "replay-37.json").read_bytes())
    structural_root = scratch / "structural"
    structural_root.mkdir()
    with TemporaryDirectory(prefix="structural-author-", dir=scratch) as temporary:
        catalog = Path(temporary) / "catalog"
        try:
            publications, projections, refusals, namespace, _ = structural.author(ordinary, args.server, catalog)
            histories = structural.track(fixture, structural_root, publications, projections)
        finally:
            ordinary.mcp.stop_suite_daemon(catalog)
    assert not catalog.exists()
    assert refusals == previous_structure["verification_refusals"] and namespace == previous_structure["foreign_namespace_refusal"]
    structural_results = {}
    for name, rows in histories.items():
        for new, prior in zip(rows, previous_structure["histories"][name], strict=True):
            assert new["verified"] == prior["verified"]
            assert {key: new["mapping"][key] for key in ("version", "selected", "callers")} == {
                key: prior["mapping"][key] for key in ("version", "selected", "callers")}
        structural_results[name] = structural_cut(fixture, structural, persistent, args.server, scratch,
                                                  structural_root / name, rows)
    fork = scratch / "divergent"
    fork.mkdir()
    histories, fork_refusals, verified, interface = divergence.make_histories(ordinary, fixture, args.server,
                                                                            scratch, fork)
    assert fork_refusals == previous_divergence["incompatible_retargets"] and verified == previous_divergence["gate_status"]
    stable_fields = ("version", "selected", "selected_body", "caller_body", "edge")
    for name, row in histories.items():
        prior = previous_divergence["histories"][name]
        assert {key: row["artifact"][key] for key in stable_fields} == {key: prior["artifact"][key] for key in stable_fields}
        assert row["files"].keys() == prior["files"].keys()
    conflict = divergence.inspect_conflict(fixture, fork, histories)
    fork_results = [divergent_cut(fixture, ordinary, persistent, args.server, scratch, fork, histories,
                                  interface, ours, theirs) for ours, theirs in (("left", "right"), ("right", "left"))]
    archive = {key: {"history": row["history"], "policies": {
        name: {"checkpoint_names": sorted(value["exits"]), "mapping": value["mapping"]}
        for name, value in row["policies"].items()
    }} for key, row in historical.items()}
    return {"inputs": inputs | inherited, "structural": structural_results, "divergent": fork_results,
            "historical_candidate": archive, "refusals": refusals, "namespace": namespace,
            "divergent_refusals": fork_refusals, "git_conflict": conflict,
            "server": fixture.fingerprint(args.server), "git": fixture.git_text(args.checkout, "--version"),
            "seed": os.environ.get("PYTHONHASHSEED")}


def main():
    """Persist only the machine receipt from the disposable fixture."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    args.checkout, args.server = args.checkout.resolve(), args.server.resolve()
    with TemporaryDirectory(prefix="llmlang-structural-prepare-") as directory:
        report = run(args, Path(directory))
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Compare ordinary durable F32 receipts across daemon and verifier changes."""

import argparse
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
from secrets import token_urlsafe
import selectors
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
P = json.loads((HERE / "protocol.json").read_bytes())
PRIOR = next(name for name in P["inputs"] if name.endswith("/check.py"))
ARCHIVE = next(name for name in P["inputs"] if name.endswith("/evidence.json"))


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def cache_keys(state):
    return {entry.name for entry in (state / "proof-cache").glob("*") if entry.is_file()}


@contextmanager
def matched_daemon(executable, state, store, token):
    """Use the normal authenticated server with a stable ephemeral test environment."""
    from mcp_e2e import TestSession, connect_http

    command = [executable, "--daemon", "--listen", "127.0.0.1:0",
               "--state-store", store, "--state-dir", state]
    env = os.environ | {"LLMLANG_MCP_TOKEN": token}
    assert not token in " ".join(map(str, command))
    with subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                          stderr=subprocess.PIPE, text=True) as child:
        try:
            with selectors.DefaultSelector() as ready:
                ready.register(child.stderr, selectors.EVENT_READ)
                assert ready.select(timeout=10), "ordinary daemon startup expired"
            prefix = "llmlang-server: listening on "
            ready = child.stderr.readline().strip()
            assert ready.startswith(prefix), "ordinary daemon did not report readiness"
            with connect_http(ready.removeprefix(prefix), token=token, timeout=20) as client:
                assert client.request("ping") == {}
                yield TestSession(client, state), child.pid
        finally:
            child.terminate()
            try:
                child.communicate(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()
                child.communicate()
                raise
            assert child.returncode == 0, "ordinary daemon termination failed"


def adjudicate(read_proof, client, request, state, archive):
    before = cache_keys(state)
    subject = client.call("inspect_workspace", {"workspace_id": request["workspace_id"]})
    assert subject["revision"] == request["expected_revision"]
    checked = read_proof(client, request)
    assert checked["solver"] == archive["solver"] and checked["runs"] == archive["runs"]
    reused = {role: row.get("reused", False) for role, row in checked["roles"].items()}
    clean_roles = {role: {k: v for k, v in row.items() if k != "reused"}
                   for role, row in checked["roles"].items()}
    assert clean_roles == archive["roles"]
    after = cache_keys(state)
    assert before <= after
    return {
        "direct_checks": checked["direct_checks"], "reused_roles": reused,
        "cache_files_before": len(before), "cache_files_after": len(after),
        "revision": subject["revision"], "same_archived_role_identities": True,
    }


def select_solver(selected, desired):
    if not selected.exists():
        selected.symlink_to(desired)
    elif selected.resolve() != desired:
        candidate = selected.with_suffix(".next")
        candidate.symlink_to(desired)
        candidate.replace(selected)
    assert selected.resolve() == desired


def matched(args, root, store, tools, read_proof, archive):
    from solver_recovery_target import author

    selected = root / "verifier"
    state = root / "retained"
    token = token_urlsafe(32)
    rows = {}
    pids = set()
    request = None
    with patch.dict(os.environ, {"Z3": str(selected)}):
        for label, solver in (("first_A", "A"), ("restart_A", "A"), ("restart_B", "B"),
                              ("restart_B_repeat", "B"), ("restart_return_A", "A"),
                              ("isolated_A", "A"), ("isolated_B", "B")):
            select_solver(selected, tools[solver])
            assert digest(selected) == digest(tools[solver])
            isolated = label.startswith("isolated_")
            catalog = root / label if isolated else state
            with matched_daemon(args.server, catalog, store, token) as (client, pid):
                assert pid not in pids, "process identity not separated"
                pids.add(pid)
                subject = author(client) if request is None or isolated else request
                if request is None:
                    request = subject
                rows[label] = {"solver": solver, **adjudicate(read_proof, client, subject, catalog, archive)}
                if label == "first_A":
                    rows["same_process_A"] = {"solver": "A",
                        **adjudicate(read_proof, client, subject, catalog, archive)}
                if label == "restart_return_A":
                    assert client.call("commit_workspace", subject)["snapshot_id"]
    assert len(pids) == 7
    return {"rows": rows, "separate_launches": len(pids), "ordinary_publication": "published"}


def managed(args, state, store, solver, read_proof, archive):
    from mcp_e2e import read_endpoint, server, stop_suite_daemon
    from solver_recovery_target import author

    rows = {}
    with patch.dict(os.environ, {"Z3": str(solver)}):
        with server(args.server, state, state_store=store) as client:
            first = read_endpoint(state)
            request = author(client)
            rows["first_A"] = adjudicate(read_proof, client, request, state, archive)
            rows["same_process_A"] = adjudicate(read_proof, client, request, state, archive)
        stop_suite_daemon(state)
        with server(args.server, state, state_store=store) as client:
            next_endpoint = read_endpoint(state)
            assert next_endpoint["pid"] != first["pid"]
            assert (next_endpoint.get("token") and first.get("token") and
                    next_endpoint["token"] != first["token"])
            rows["restart_A"] = adjudicate(read_proof, client, request, state, archive)
            rows["same_process_after_restart"] = adjudicate(read_proof, client, request, state, archive)
        stop_suite_daemon(state)
    return {"rows": rows, "separate_launches": 2, "manager_rotated_credential": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "solver_a", "solver_b"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    for name, checksum in P["inputs"].items():
        expected = subprocess.check_output(
            ["git", "-C", args.checkout, "show", f"{P['baseline']}:{name}"], timeout=15
        )
        assert sha256(expected).hexdigest() == checksum and expected == (args.checkout / name).read_bytes()
    changes = subprocess.check_output(
        ["git", "-C", args.checkout, "diff", "--name-only", P["server_source"], P["baseline"], "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], timeout=15
    )
    assert not changes and digest(args.server) == P["server_sha256"]
    prior = runpy.run_path(str(args.checkout / PRIOR))
    tools = {"A": args.solver_a, "B": args.solver_b}
    checksums = {label: digest(path) for label, path in tools.items()}
    assert checksums == prior["SOLVERS"]
    assert {subprocess.check_output([path, "-version"], text=True).strip() for path in tools.values()} == {
        "Z3 version 4.13.3 - 64 bit"}
    archived = json.loads((args.checkout / ARCHIVE).read_bytes())["direct"]["previews"]["fresh_A"]
    sys.path.insert(0, str(args.checkout / "draft/build/server/tests"))
    from mcp_e2e import shutdown_suite_daemons

    observations = {}
    try:
        with TemporaryDirectory(prefix="llmlang-f32-restart-") as tmp:
            for store in P["profiles"]:
                root = Path(tmp) / store
                root.mkdir()
                observations[store] = {
                    "matched_environment": matched(args, root, store, tools, prior["read_proof"], archived),
                    "managed_restart": managed(args, root / "managed", store, tools["A"], prior["read_proof"], archived),
                }
                measured = observations[store]["matched_environment"]["rows"]
                for current, cold in (("first_A", "isolated_A"), ("restart_B", "isolated_B")):
                    for field in ("direct_checks", "reused_roles", "same_archived_role_identities"):
                        assert measured[current][field] == measured[cold][field]
                    assert measured[current]["direct_checks"] > 0
                    assert not any(measured[current]["reused_roles"].values())
    finally:
        shutdown_suite_daemons()
    evidence = {"id": P["id"], "baseline": P["baseline"], "server_sha256": P["server_sha256"],
                "verifiers": checksums, "python": platform.python_version(), "observations": observations,
                "archived_fresh_roles": archived["runs"]}
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

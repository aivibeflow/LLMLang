"""Exercise ordinary edit receipts across durable-state cuts and MCP adapter handoff."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import http.client
import importlib.util
import json
from pathlib import Path
import platform
import secrets
import signal
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
CUT_BEFORE, CUT_AFTER = PROTOCOL["cells"]["cuts"]
KEY = "same-authorized-edit-key"


def digest_json(value):
    """Hash the canonical JSON representation exercised by this scalar fixture."""
    wire = json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True).encode()
    return sha256(wire).hexdigest()


def setup(checkout, server):
    """Pin maintained source and prior authorized MCP fixtures."""
    subprocess.run(["git", "-C", checkout, "diff", "--exit-code", PROTOCOL["server_build"],
                    PROTOCOL["baseline"], "--", "draft/src/server", "draft/src/library",
                    "draft/build/server/Cargo.lock"], check=True, stdout=subprocess.DEVNULL)
    assert sha256(server.read_bytes()).hexdigest() == PROTOCOL["server_sha256"]
    previous = Path(PROTOCOL["prior_tool"])
    dependencies = (previous / "run.py", previous / "checkpoint.c",
                    Path("draft/build/server/tests/mcp_e2e.py"),
                    Path("draft/build/server/tests/mcp_test_daemon.py"),
                    Path("draft/build/server/mcp_client.py"))
    inputs = {}
    for relative in dependencies:
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{PROTOCOL['baseline']}:{relative}"])
        assert raw == (checkout / relative).read_bytes()
        inputs[str(relative)] = sha256(raw).hexdigest()
    spec = importlib.util.spec_from_file_location("workspace_prior", checkout / previous / "run.py")
    prior = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(prior)
    return prior, checkout / previous / "checkpoint.c", inputs


def observe_catalog(prior, directory, backend, request):
    """Read the stable project-data row independently from either physical store."""
    catalog = prior.read_catalog(directory, backend, "state")
    workspace = catalog["workspaces"][request["workspace_id"]]
    receipt = workspace["requests"].get(KEY)
    observation = {"revision": workspace["revision"], "receipt": None,
                   "functions": len(workspace["program"]["tables"].get("functions", {}))}
    if receipt is not None:
        assert receipt["operations"] == request["operations"]
        assert receipt["digest"] == digest_json([request["expected_revision"], request["operations"]])
        result = receipt["result"]
        body = workspace["program"]["tables"]["functions"][result["identities"]["add"]]["canonical_body"]
        observation["receipt"] = {"request_digest": receipt["digest"], "body": body, "result": result}
    return observation


def empty_workspace(prior, client, name, value):
    """Author an ordinary full request from a newly created revision-zero package."""
    workspace = client.call("create_package", {"name": name, "language_version": "0.1.0.0.0"})
    return prior.apply_request(workspace["workspace_id"], workspace["revision"], KEY,
                               prior.first_operations(result=value, promised=value))


def interrupt(prior, server, library, state, backend, transport, token, point, request):
    """Stop the trusted disposable process at the chosen completed timing marker."""
    trace = state.parent / "checkpoint.jsonl"
    with prior.daemon(server, state, backend, token, library=library, trace=trace, point=point) as (proc, url):
        with prior.client(transport, url, token) as session, ThreadPoolExecutor(max_workers=1) as executor:
            pending = executor.submit(session.call, "apply_change_set", request)
            try:
                prior.wait_for_checkpoint(proc, trace, point)
                assert not pending.done()
                observed = observe_catalog(prior, state, backend, request)
                assert prior.read_catalog(state, backend, "pending") is None
            finally:
                proc.kill()
                exit_status = proc.wait(timeout=8)
            assert exit_status == -signal.SIGKILL
            try:
                pending.result(timeout=10)
            except (http.client.RemoteDisconnected, OSError, ValueError):
                return observed
            raise AssertionError("An edit response arrived after the stopped process exited")


def run_case(prior, server, library, root, backend, point, origin, retry):
    """Compare physical edit state, exact retry result and ordinary adapter observation."""
    token = secrets.token_hex(32)
    state = root / "state"
    with prior.daemon(server, state, backend, token) as (_, url), prior.client(origin, url, token) as session:
        request = empty_workspace(prior, session, "recovery-edit", 43)
        sibling = empty_workspace(prior, session, "recovery-sibling", 45)
        sibling_reply = session.call("apply_change_set", sibling)
        assert prior.observe_edits(session, sibling_reply, "1.0.0", 45)["revision"] == 1
    sibling_before = observe_catalog(prior, state, backend, sibling)
    at_cut = interrupt(prior, server, library, state, backend, origin, token, point, request)
    was_durable = point == CUT_AFTER
    assert at_cut["revision"] == int(was_durable)
    assert (at_cut["receipt"] is not None) == was_durable
    if was_durable:
        assert at_cut["receipt"]["body"] == "{ return 43; }"
    else:
        assert at_cut["functions"] == 0

    with prior.daemon(server, state, backend, token) as (_, url), prior.client(retry, url, token) as session:
        after_restart = session.call("inspect_workspace", {"workspace_id": request["workspace_id"]})
        assert after_restart["revision"] == at_cut["revision"]
        assert observe_catalog(prior, state, backend, request) == at_cut
        response = session.call("apply_change_set", request)
        persisted = observe_catalog(prior, state, backend, request)
        assert response == persisted["receipt"]["result"]
        if was_durable:
            assert persisted == at_cut
        else:
            assert persisted["revision"] == 1 and persisted["functions"] == 2
        observed = prior.observe_edits(session, response, "1.0.0", 43)
        assert observed["author_body"] == persisted["receipt"]["body"]
        alternate = request | {"operations": prior.first_operations(result=44, promised=44)}
        refusal = session.call("apply_change_set", alternate, succeeds=False)
        assert refusal == {"code": "Conflict", "message": "idempotency key already used for a different request"}
        assert session.call("apply_change_set", request) == response
        assert observe_catalog(prior, state, backend, request) == persisted
        sibling_check = observe_catalog(prior, state, backend, sibling)
        assert sibling_check == sibling_before
        assert session.call("apply_change_set", sibling) == sibling_reply

    return {"store": backend, "checkpoint": point, "client_transition": [origin, retry],
            "cut_durable_state": at_cut, "retained_edit": persisted, "api_source": observed,
            "restart_revision": after_restart["revision"], "transport_reply_lost_at_cut": True,
            "checkpoint_process_exit": -signal.SIGKILL, "same_key_other_payload": refusal,
            "same_key_sibling_unaffected": True, "sibling_request_digest": sibling_before["receipt"]["request_digest"]}


def main():
    """Run the complete declared matrix on a disposable normal Toolchain server."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    args = parser.parse_args()
    server = args.server.resolve()
    prior, checkpoint, inputs = setup(args.checkout.resolve(), server)
    cases = []
    with TemporaryDirectory(prefix="llmlang-edit-recovery-") as temp:
        scratch = Path(temp)
        library = scratch / "checkpoint.so"
        options = ["-Wall", "-Wextra", "-Werror", "-shared", "-fPIC"]
        subprocess.run(["cc", *options, "-o", library, checkpoint, "-ldl"], check=True)
        library_hash = prior.digest(library)
        for backend in PROTOCOL["cells"]["stores"]:
            for point in PROTOCOL["cells"]["cuts"]:
                for origin, retry in PROTOCOL["cells"]["client_transitions"]:
                    with TemporaryDirectory(prefix="cell-", dir=scratch) as directory:
                        cases.append(run_case(prior, server, library, Path(directory), backend, point, origin, retry))
    print(json.dumps({"protocol": PROTOCOL["id"], "baseline": PROTOCOL["baseline"],
                      "server_build": PROTOCOL["server_build"], "source_sha256": inputs,
                      "server_sha256": PROTOCOL["server_sha256"], "checkpoint_sha256": library_hash,
                      "checkpoint_compile_options": options, "compiler": subprocess.check_output(
                          ["cc", "--version"], text=True).splitlines()[0],
                      "python": platform.python_version(), "host": f"{platform.system()} {platform.machine()}",
                      "cases": cases}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

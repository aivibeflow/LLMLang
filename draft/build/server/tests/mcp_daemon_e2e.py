"""Exercise llmlang-server daemon mode over its Unix socket.

Run with the built server executable as the first argument. The daemon
inherits the verifier and compiler tool paths from the test environment and
serves the same line-delimited JSON-RPC protocol as the stdio transport.
Covered behavior:

(а) a detached daemon serves a complete client session (initialize,
    create/apply/verify/commit) and keeps running after the client leaves;
(б) a second client session sees and continues the state left by the first
    (in-memory workspaces and committed snapshots are shared);
(в) two parallel clients observe serialized operations (each workspace
    revision is consumed exactly once);
(г) a second server on the same state directory refuses loudly, and a server
    asked for a live socket path refuses loudly;
(д) SIGTERM stops both foreground and detached servers, removing the socket
    file and pidfile;
(е) a dead socket file at the requested path is removed at startup;
(ж) the CLI client works against unix:// sockets and stdio commands alike.
"""

import argparse
import json
import os
from pathlib import Path
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time

CLIENT = Path(__file__).resolve().parents[1] / "mcp_client.py"
DRAFT = CLIENT.parents[2]
sys.path.insert(0, str(CLIENT.parent))
from mcp_client import connect


class TestSession:
    def __init__(self, client):
        self.client = client
        self.request = client.request

    def call(self, name, arguments, *, succeeds=True):
        result = self.client.call_tool(name, arguments)
        assert result.get("isError", False) == (not succeeds), (name, result)
        if succeeds:
            assert "structuredContent" in result, result
            return result["structuredContent"]
        if "structuredContent" in result:
            return result["structuredContent"]
        return json.loads(result["content"][0]["text"])


def private_directory(root, name):
    path = root / name
    path.mkdir(mode=0o700)
    return path


def wait_for_socket(socket_path, timeout=30.0):
    """Probe-connect until the daemon accepts; the probe session is harmless."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            probe = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            try:
                probe.connect(str(socket_path))
            finally:
                probe.close()
            return
        except OSError:
            time.sleep(0.05)
    raise AssertionError(f"socket {socket_path} did not accept connections within {timeout}s")


def wait_until(predicate, timeout, description):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.05)
    raise AssertionError(f"{description} did not happen within {timeout}s")


class Daemon:
    """A detached daemon started through --daemon, identified by its pidfile."""

    def __init__(self, executable, state_dir, socket_path, python):
        self.executable = executable
        self.state_dir = state_dir
        self.socket_path = socket_path
        self.python = python
        self.pid = None

    @property
    def pidfile(self):
        return Path(f"{self.socket_path}.pid")

    @property
    def log(self):
        return Path(f"{self.socket_path}.log")

    def uri(self):
        return f"unix://{self.socket_path}"

    def start(self):
        command = [
            self.executable, "--state-dir", str(self.state_dir), "--python", self.python,
            "--socket", str(self.socket_path), "--daemon",
        ]
        process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        stdout, stderr = process.communicate(timeout=90)
        assert process.returncode == 0, (
            f"the daemon parent exited with {process.returncode}: {stderr.decode()}")
        wait_for_socket(self.socket_path)
        assert self.pidfile.exists(), "the daemon did not publish its pidfile"
        self.pid = int(self.pidfile.read_text().strip())
        mode = stat.S_IMODE(os.stat(self.socket_path).st_mode)
        assert mode == 0o600, f"socket permissions are {oct(mode)}, expected 0600"

    def alive(self):
        try:
            os.kill(self.pid, 0)
        except ProcessLookupError:
            return False
        return True

    def stop(self, sig=signal.SIGTERM):
        """Signal the daemon and wait for the process and its files to go."""
        if self.pid is not None and self.alive():
            os.kill(self.pid, sig)
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline and (self.alive() or self.pidfile.exists()):
            time.sleep(0.05)
        assert not self.alive(), f"daemon pid {self.pid} ignored the shutdown signal"
        assert not self.pidfile.exists(), "the daemon left its pidfile behind"
        assert not self.socket_path.exists(), "the daemon left its socket file behind"

    def session(self):
        return connect(self.uri(), timeout=120)


def foreground_server(executable, state_dir, socket_path, python):
    """Start a foreground socket server; returns the Popen handle."""
    return subprocess.Popen(
        [executable, "--state-dir", str(state_dir), "--python", python, "--socket", str(socket_path)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )


def run_to_completion(command, timeout=90):
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    stdout, stderr = process.communicate(timeout=timeout)
    return process.returncode, stdout.decode(), stderr.decode()


def contract(name, value):
    return {
        "op": "put_contract", "id": name,
        "rules": [{"kind": "ensures", "predicate": f"result == {value}"}],
    }


def implementation(name, contract_ref, value=42):
    return {
        "op": "put_function", "id": name,
        "signature": "() -> I64", "canonical_body": f"{{ return {value}; }}",
        "provided_contract": contract_ref,
    }


def apply_request(workspace_id, expected_revision, key, operations):
    return {
        "workspace_id": workspace_id,
        "expected_revision": expected_revision,
        "idempotency_key": key,
        "operations": operations,
    }


def answer_operations():
    contract_ref = {"local": "spec"}
    return [
        {"op": "set_version", "version": "1.0.0", "expected_version": None},
        contract("spec", 42),
        implementation("answer", contract_ref),
        {"op": "put_interface", "id": "public", "name": "answer.answer",
         "public_contract": contract_ref},
        {"op": "bind", "interface": {"local": "public"}, "implementation": {"local": "answer"},
         "expected_implementation": None},
    ]


def check_full_cycle_and_shared_state(executable, root, python):
    """Cases (а) and (б): one daemon, sequential client sessions."""
    state = private_directory(root, "full-cycle")
    socket_path = root / "full-cycle.sock"
    daemon = Daemon(executable, state, socket_path, python)
    daemon.start()
    try:
        with daemon.session() as client:
            session = TestSession(client)
            assert {"tools", "resources"} <= client.server["capabilities"].keys()
            workspace = session.call("create_package", {
                "name": "answer", "language_version": "0.1.0.0.0"})
            workspace_id = workspace["workspace_id"]
            applied = session.call("apply_change_set", apply_request(
                workspace_id, workspace["revision"], "answer-v1", answer_operations()))
            verified = session.call("verify_workspace", {
                "workspace_id": workspace_id, "expected_revision": applied["revision"]})
            assert verified["report"]["ok"], verified
            committed = session.call("commit_workspace", {
                "workspace_id": workspace_id, "expected_revision": applied["revision"]})
            package = Path(committed["package_path"])
            assert package.is_dir() and (package / "manifest.json").is_file(), committed
        # The client left; the daemon keeps running and keeps its in-memory state.
        assert daemon.alive(), "the daemon exited when its only client disconnected"

        with daemon.session() as client:
            session = TestSession(client)
            view = session.call("inspect_workspace", {"workspace_id": workspace_id})
            assert view["revision"] == applied["revision"], view
            assert view["state"] == "committed", view
            assert view["snapshot_id"] == committed["snapshot_id"], view
            # The committed snapshot is registered in the shared process
            # state, so a second session opens and continues it.
            reopened = session.call("open_workspace",
                                    {"snapshot_id": committed["snapshot_id"]})
            assert reopened["base_snapshot"] == committed["snapshot_id"], reopened
            edited = session.call("apply_change_set", apply_request(
                reopened["workspace_id"], reopened["revision"], "extra-contract", [
                    {"op": "put_contract", "id": "extra", "rules": []}]))
            assert edited["revision"] == reopened["revision"] + 1, edited
            verified = session.call("verify_workspace", {
                "workspace_id": reopened["workspace_id"],
                "expected_revision": edited["revision"]})
            assert verified["report"]["ok"], verified
        print("daemon full cycle and shared in-memory state checks passed")
    finally:
        daemon.stop()


def check_parallel_sessions(executable, root, python):
    """Case (в): two parallel clients; operations serialize on revisions."""
    state = private_directory(root, "parallel")
    socket_path = root / "parallel.sock"
    daemon = Daemon(executable, state, socket_path, python)
    daemon.start()
    try:
        with daemon.session() as client:
            workspace = TestSession(client).call("create_package", {
                "name": "parallel", "language_version": "0.1.0.0.0"})
        base_revision = workspace["revision"]
        per_thread_batches = 3
        outcomes = {"stale": [], "applied": []}
        lock = threading.Lock()

        def worker(name):
            with daemon.session() as client:
                session = TestSession(client)
                for batch in range(per_thread_batches):
                    while True:
                        view = session.call("inspect_workspace",
                                            {"workspace_id": workspace["workspace_id"]})
                        request = apply_request(
                            workspace["workspace_id"], view["revision"],
                            f"{name}-{batch}",
                            [{"op": "put_contract", "id": f"{name}_c{batch}", "rules": []}])
                        result = client.call_tool("apply_change_set", request)
                        if not result.get("isError", False):
                            structured = result["structuredContent"]
                            assert structured["revision"] == view["revision"] + 1, structured
                            with lock:
                                outcomes["applied"].append((view["revision"],
                                                            structured["revision"]))
                            break
                        failure = json.loads(result["content"][0]["text"])
                        assert failure["code"] == "StaleRevision", failure
                        with lock:
                            outcomes["stale"].append(view["revision"])

        threads = [threading.Thread(target=worker, args=(name,)) for name in ("alpha", "beta")]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join(timeout=300)
            assert not thread.is_alive(), "a parallel client did not finish"
        applied = sorted(outcomes["applied"])
        expected = sorted((base_revision + step, base_revision + step + 1)
                          for step in range(2 * per_thread_batches))
        # Every revision was consumed exactly once: no lost updates, no forks.
        assert applied == expected, (applied, expected)
        with daemon.session() as client:
            view = TestSession(client).call("inspect_workspace",
                                            {"workspace_id": workspace["workspace_id"]})
        assert view["revision"] == base_revision + 2 * per_thread_batches, view
        print("parallel client serialization checks passed")
    finally:
        daemon.stop()


def check_loud_refusals(executable, root, python):
    """Case (г): second server on a locked state dir or a live socket refuses."""
    state = private_directory(root, "locked")
    socket_path = root / "locked.sock"
    second_socket = root / "second.sock"
    daemon = Daemon(executable, state, socket_path, python)
    daemon.start()
    try:
        # A foreground server on the same state directory fails loudly.
        process = foreground_server(executable, state, second_socket, python)
        stdout, stderr = process.communicate(timeout=90)
        assert process.returncode != 0, "a second server started on a locked state dir"
        assert "already in use" in stderr.decode(), stderr.decode()

        # A detached server on the same state directory fails loudly, and the
        # failure details survive in the daemon log of the failed attempt.
        code, stdout, stderr = run_to_completion([
            executable, "--state-dir", str(state), "--python", python,
            "--socket", str(second_socket), "--daemon"])
        assert code != 0, "a detached second server started on a locked state dir"
        log = Path(f"{second_socket}.log").read_text()
        assert "already in use" in log, log

        # A live socket path refuses loudly even with a fresh state directory.
        other_state = private_directory(root, "unlocked")
        process = foreground_server(executable, other_state, socket_path, python)
        stdout, stderr = process.communicate(timeout=90)
        assert process.returncode != 0, "a server took over a live socket path"
        assert "live" in stderr.decode(), stderr.decode()

        # The original daemon is unaffected and still serves clients.
        with daemon.session() as client:
            assert TestSession(client).request("ping") == {}
        print("second-server and live-socket refusals passed")
    finally:
        daemon.stop()


def check_sigterm_shutdown(executable, root, python):
    """Case (д): SIGTERM removes the socket file and pidfile in both modes."""
    detached_state = private_directory(root, "sigterm-detached")
    detached_socket = root / "sigterm-detached.sock"
    daemon = Daemon(executable, detached_state, detached_socket, python)
    daemon.start()
    daemon.stop(signal.SIGTERM)
    assert not Path(f"{detached_socket}.log").exists() or \
        "shutdown" in Path(f"{detached_socket}.log").read_text(), \
        "the daemon did not report its shutdown in the log"

    foreground_state = private_directory(root, "sigterm-foreground")
    foreground_socket = root / "sigterm-foreground.sock"
    process = foreground_server(executable, foreground_state, foreground_socket, python)
    wait_for_socket(foreground_socket)
    pidfile = Path(f"{foreground_socket}.pid")
    assert pidfile.exists(), "the foreground socket server did not publish its pidfile"
    process.send_signal(signal.SIGTERM)
    try:
        returncode = process.wait(timeout=30)
    finally:
        if process.poll() is None:
            process.kill()
    stdout, stderr = process.communicate()
    assert returncode == 0, (returncode, stderr.decode())
    assert not foreground_socket.exists(), "the foreground server left its socket file"
    assert not pidfile.exists(), "the foreground server left its pidfile"
    print("SIGTERM shutdown checks passed")


def check_dead_socket_removal(executable, root, python):
    """Case (е): a dead socket file is removed at startup, not refused."""
    state = private_directory(root, "dead-socket")
    socket_path = root / "dead-socket.sock"
    stale = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    stale.bind(str(socket_path))
    stale.close()
    try:
        probe = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            probe.connect(str(socket_path))
            raise AssertionError("the stale socket unexpectedly accepted a connection")
        except OSError:
            pass
        finally:
            probe.close()
        daemon = Daemon(executable, state, socket_path, python)
        daemon.start()
        try:
            with daemon.session() as client:
                assert TestSession(client).request("ping") == {}
        finally:
            daemon.stop()
        print("dead socket removal checks passed")
    finally:
        if socket_path.exists():
            socket_path.unlink()


def check_client_cli_transports(executable, root, python):
    """Case (ж): the CLI client drives unix:// sockets and stdio commands."""
    state = private_directory(root, "cli")
    socket_path = root / "cli.sock"
    daemon = Daemon(executable, state, socket_path, python)
    daemon.start()
    try:
        client_command = [sys.executable, "-B", str(CLIENT)]
        unix_listed = subprocess.check_output([
            *client_command, "tools/list", "--timeout", "120", "--server", daemon.uri()], timeout=30)
        stdio_state = private_directory(root, "cli-stdio")
        stdio_listed = subprocess.check_output([
            *client_command, "tools/list", "--timeout", "120", "--server", executable,
            "--state-dir", str(stdio_state), "--python", python], timeout=30)
        assert json.loads(unix_listed) == json.loads(stdio_listed)

        created = subprocess.check_output([
            *client_command, "tools/call",
            json.dumps({"name": "create_package",
                        "arguments": {"name": "cli", "language_version": "0.1.0.0.0"}}),
            "--timeout", "120", "--server", daemon.uri()], timeout=30)
        result = json.loads(created)
        assert not result.get("isError"), result
        workspace_id = result["structuredContent"]["workspace_id"]
        with daemon.session() as client:
            view = TestSession(client).call("inspect_workspace",
                                            {"workspace_id": workspace_id})
            assert view["package"] == "cli", view
        print("CLI unix:// and stdio transport checks passed")
    finally:
        daemon.stop()


def release_structure_declarations():
    """The declaration batch of the release session: a package version, a
    contracted structure whose invariant holds at the operation exit, and
    the name selection."""
    return [
        {"op": "set_version", "version": "1.0.0", "expected_version": None},
        {"op": "put_state_contract", "id": "vault_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "balance", "type": "I64"}]}}],
              "compatibility": "static"},
         "rules": [{"kind": "invariant",
                    "predicate": "self.balance >= 0 && self.balance <= 1000000000",
                    "check_boundary": "operation_exit"}]},
        {"op": "put_structure", "id": "vault",
         "declaration": {"name": "release.Vault",
                         "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": {"local": "vault_contract"},
         "representation_requirements": {}},
        {"op": "bind_structure", "name": "release.Vault",
         "structure": {"local": "vault"}, "expected_structure": None},
    ]


def release_structure_operations():
    """The class-surface batch of the release session: an explicit-receiver
    reader and a guarded mutator whose invariant holds at the operation
    exit. The declaration batch precedes this one so the authored receiver
    names resolve against the selected catalog."""
    return [
        {"op": "put_contract", "id": "open_contract",
         "rules": [{"kind": "requires", "predicate": "amount >= 0 && amount <= 1000000000"}]},
        {"op": "put_function", "id": "open",
         "signature": "(amount: I64) -> release.Vault",
         "canonical_body": "{ release::Vault { balance: amount } }",
         "provided_contract": {"local": "open_contract"}},
        {"op": "put_interface", "id": "open_api", "name": "release.Vault.open",
         "public_contract": {"local": "open_contract"}},
        {"op": "bind", "interface": {"local": "open_api"},
         "implementation": {"local": "open"}, "expected_implementation": None},
        {"op": "put_contract", "id": "read_contract", "rules": []},
        {"op": "put_function", "id": "read",
         "signature": "(self: &release.Vault) -> I64",
         "canonical_body": "{ self.balance }",
         "provided_contract": {"local": "read_contract"}},
        {"op": "put_interface", "id": "read_api", "name": "release.Vault.read",
         "public_contract": {"local": "read_contract"}},
        {"op": "bind", "interface": {"local": "read_api"},
         "implementation": {"local": "read"}, "expected_implementation": None},
        {"op": "put_contract", "id": "credit_contract",
         "rules": [{"kind": "requires", "predicate": "amount >= 0 && amount <= 1000"}]},
        {"op": "put_function", "id": "credit",
         "signature": "(self: &mut release.Vault, amount: I64) -> I64",
         "canonical_body": "{ if self.balance <= 999999000 { self.balance = self.balance + amount; } self.balance }",
         "provided_contract": {"local": "credit_contract"}},
        {"op": "put_interface", "id": "credit_api", "name": "release.Vault.credit",
         "public_contract": {"local": "credit_contract"}},
        {"op": "bind", "interface": {"local": "credit_api"},
         "implementation": {"local": "credit"}, "expected_implementation": None},
    ]


def check_release_session(executable, root, python):
    """C11 release evidence under the daemon: one long-lived server keeps
    the in-memory structure workspace across two independent client
    sessions (authoring session, then verification and commit session),
    and the committed package carries the verified proof cache."""
    state = private_directory(root, "release-session")
    socket_path = root / "release-session.sock"
    daemon = Daemon(executable, state, socket_path, python)
    daemon.start()
    try:
        with daemon.session() as client:
            session = TestSession(client)
            workspace = session.call("create_package",
                                     {"name": "release", "language_version": "1.5.8.0.0"})
            workspace_id = workspace["workspace_id"]
            declared = session.call("apply_change_set", apply_request(
                workspace_id, workspace["revision"], "declarations",
                release_structure_declarations()))
            applied = session.call("apply_change_set", apply_request(
                workspace_id, declared["revision"], "operations",
                release_structure_operations()))
        # The authoring client left; the daemon keeps the workspace and its
        # staged structure rows in memory.
        assert daemon.alive(), "the daemon exited when its client disconnected"

        with daemon.session() as client:
            session = TestSession(client)
            view = session.call("inspect_workspace", {"workspace_id": workspace_id})
            assert view["revision"] == applied["revision"], view
            assert view["structures"] == {"release.Vault": declared["identities"]["vault"]}, view
            verified = session.call("verify_workspace", {
                "workspace_id": workspace_id, "expected_revision": applied["revision"]})
            assert verified["report"]["ok"], verified
            entries = {row["impl_hash"]: row["evidence"]
                       for row in verified["report"]["report"]["state_checks"]["functions"]}
            assert entries.get(applied["identities"]["credit"]) == "fresh", entries
            assert entries.get(applied["identities"]["read"]) is None, entries
            committed = session.call("commit_workspace", {
                "workspace_id": workspace_id, "expected_revision": applied["revision"]})
            package = Path(committed["package_path"])
            runs = json.loads((package / "verification_runs.json").read_text())
            assert runs, "the committed package must carry its proof cache"
            structures = json.loads((package / "structures.json").read_text())
            assert len(structures) == 1, structures
        print("daemon release session (structures across two client sessions) passed")
    finally:
        daemon.stop()


def exercise(executable, root, python):
    check_full_cycle_and_shared_state(executable, root, python)
    check_parallel_sessions(executable, root, python)
    check_loud_refusals(executable, root, python)
    check_sigterm_shutdown(executable, root, python)
    check_dead_socket_removal(executable, root, python)
    check_client_cli_transports(executable, root, python)
    check_release_session(executable, root, python)
    print("MCP daemon socket transport checks passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--python", default="python3")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="llmlang-daemon-e2e-") as directory:
        exercise(args.executable.resolve(), Path(directory), args.python)


if __name__ == "__main__":
    main()

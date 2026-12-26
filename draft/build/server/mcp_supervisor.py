"""Stable stdio MCP endpoint for a shared LLMLang daemon (Linux).

The supervisor is the launcher's stdio MCP endpoint. Its lower leg is the
HTTP daemon that serves the supervisor's --state-dir through the bundled
client's daemon manager (ensure_daemon): the daemon is shared and detached,
so several supervisor processes and direct HTTP bridges work against one
catalog at the same time. Only the JSON state store is managed: the
supervisor passes --state-store json to every daemon and migration
it starts, and it refuses to adopt a live daemon whose endpoint does not
identify the JSON store, because the upgrade journal and the
--migrate-vN-copy tooling are defined on historical JSON catalogs. The
same file store uses Protobuf for unified data. No release transition has
been qualified for those catalogs.

upgrade_server coordinates a multi-client upgrade.

1. Inter-process arbitration: an exclusive flock on
   <control>/upgrade.lock (the control directory sits next to the state
   directory) serializes dances across supervisors. A second supervisor's
   upgrade attempt reports UpgradeInProgress while the lock is held, and
   its regular forwarded traffic reports UpgradeInProgress while the shared
   journal records a pending operation. Direct HTTP bridges observe the
   stopped daemon as connection errors surfaced as -32000.
2. Cross-client UnsavedWork guard: before anything stops, a migration route
   (a state format change) is refused with UnsavedWork when ANY workspace
   of the daemon is edited but uncommitted. Workspaces are discovered from
   the daemon's persisted catalog (state.json lists every live workspace
   because create, open, apply, verify, and commit persist the full state)
   and probed live through inspect_workspace, so clients that never passed
   through this supervisor are covered too. Same-format routes copy the
   catalog verbatim, so open workspaces survive them by construction and
   are not refused.
3. The dance: upgrade flock -> pending journal mark -> graceful daemon stop
   (SIGTERM through a verified pidfd, waiting for the catalog lock to release)
   -> state directory copy -> optional --migrate-vN-copy on the copy ->
   smoke check on a candidate daemon -> directory swap -> a fresh daemon
   through ensure_daemon. Other supervisors refresh their connection when
   the published endpoint changes. If a step fails, the previous directory
   and release are restored and their daemon restarted. A supervisor restart
   recovers an interrupted dance from the upgrade journal.
"""

import argparse
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import selectors
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import threading
import time
import uuid

from mcp_client import (MANAGED_DAEMONS, Client, DEFAULT_TIMEOUT, RpcError,
                        SUPPORTED_VERSIONS, connect_http, ensure_daemon,
                        endpoint_alive, endpoint_process_identified, endpoint_process_matches,
                        read_endpoint, validate_timeout)

# How long a starting supervisor waits for a foreign upgrade to release the
# upgrade lock before giving up. A dance includes migration and a smoke
# build, so the wait must cover a slow build.
UPGRADE_STARTUP_WAIT = 300
JSON_STORE_ARGS = ("--state-store", "json")


class _ReleaseTransport:
    def __init__(self, process, selector):
        self._process = process
        self._selector = selector
        self._pending = bytearray()

    def _wait(self, stream, event, deadline):
        self._selector.register(stream, event)
        try:
            wait = deadline - time.monotonic()
            if wait <= 0 or not self._selector.select(wait):
                raise TimeoutError("MCP stdio deadline exceeded")
        finally:
            self._selector.unregister(stream)

    def send(self, message, deadline):
        stream = self._process.stdin
        encoded = memoryview((json.dumps(message, allow_nan=False) + "\n").encode("utf-8"))
        while encoded:
            self._wait(stream, selectors.EVENT_WRITE, deadline)
            try:
                written = os.write(stream.fileno(), encoded)
            except BlockingIOError:
                continue
            encoded = encoded[written:]

    def receive(self, deadline):
        stream = self._process.stdout
        while b"\n" not in self._pending:
            self._wait(stream, selectors.EVENT_READ, deadline)
            data = os.read(stream.fileno(), 8192)
            if not data:
                raise EOFError("MCP server closed stdout")
            self._pending.extend(data)
        line, _, self._pending = self._pending.partition(b"\n")
        return json.loads(line.decode("utf-8"))

    def exchange(self, message, deadline):
        self.send(message, deadline)
        if "id" not in message:
            return None
        while True:
            response = self.receive(deadline)
            if not isinstance(response, dict) or response.get("jsonrpc") != "2.0":
                raise ValueError("Invalid MCP response")
            if "method" not in response:
                return response
            if "id" in response:
                reply = {"jsonrpc": "2.0", "id": response["id"]}
                if response["method"] == "ping":
                    reply["result"] = {}
                else:
                    reply["error"] = {"code": -32601, "message": "Method not found"}
                self.send(reply, deadline)


@contextmanager
def _connect_release(command, *, timeout=DEFAULT_TIMEOUT, env=None):
    """Launch a supervisor (or a legacy stdio release) over its private stdio connection."""
    validate_timeout(timeout)
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0, env=env) as process:
        try:
            os.set_blocking(process.stdin.fileno(), False)
            with selectors.DefaultSelector() as selector:
                yield Client(_ReleaseTransport(process, selector), timeout)
        finally:
            process.stdin.close()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()


def object_schema(fields):
    return {"type": "object", "properties": fields, "required": list(fields),
            "additionalProperties": False}


STRING = {"type": "string", "minLength": 1, "maxLength": 128}
UPGRADE_TOOL = {
    "name": "upgrade_server",
    "description": "Install an approved LLMLang release or poll an existing upgrade.",
    "inputSchema": {
        "type": "object",
        "oneOf": [
            object_schema({"version": STRING, "idempotency_key": STRING}),
            object_schema({"operation_id": STRING}),
        ],
    },
    "outputSchema": {"type": "object"},
}


class UpgradeError(RuntimeError):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


def domain(error):
    return {"code": error.code if isinstance(error, UpgradeError) else "UpgradeFailed",
            "message": str(error)}


def tool_result(value, *, is_error=False):
    result = {"content": [{"type": "text", "text": json.dumps(value)}], "isError": is_error}
    if is_error:
        result["_meta"] = {"llmlang/toolError": value}
    else:
        result["structuredContent"] = value
    return result


def sync_directory(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def write_journal(path, data):
    fd, temp = tempfile.mkstemp(dir=path.parent, prefix=".journal-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as output:
            json.dump(data, output)
            output.flush()
            os.fsync(output.fileno())
        os.replace(temp, path)
        sync_directory(path.parent)
    finally:
        Path(temp).unlink(missing_ok=True)


def require_owner(path, *, mode, kind):
    info = path.lstat()
    if info.st_uid != os.geteuid() or info.st_mode & mode or not kind(info.st_mode):
        raise UpgradeError("AccessDenied", f"Invalid type, owner or permissions for {path}")


def require_release_catalog(root):
    # An older daemon could silently open an empty state.json beside the
    # current unified state. Even same-format release metadata only covers
    # the historical profile until a unified release route is qualified.
    if any((root / name).exists() for name in ("state.pb", "pending.pb")):
        raise UpgradeError("UnsupportedUpgrade", "No released upgrade route for a unified catalog")


def prepare_copy(root, candidate):
    for directory, subdirectories, files in os.walk(root):
        for name in subdirectories + files:
            path = Path(directory) / name
            mode = path.lstat().st_mode
            if not (stat.S_ISREG(mode) or stat.S_ISDIR(mode)):
                raise UpgradeError("InvalidState", f"Unsupported state entry {path}")
    shutil.copytree(root, candidate)


def sync_tree(root):
    for directory, _, files in os.walk(root, topdown=False):
        for name in files:
            with (Path(directory) / name).open("rb") as file:
                os.fsync(file.fileno())
        sync_directory(directory)


def release_command(release, root):
    binary = Path(release["binary"])
    if not binary.is_absolute():
        raise UpgradeError("InvalidRelease", "The release binary path must be absolute")
    if "backend" in release:
        raise UpgradeError("InvalidRelease", 'unsupported release field "backend"')
    return [str(binary), "--state-dir", str(root)]


def catalog_lock_released(state_dir):
    """Check that the server no longer owns the catalog's exclusive lock."""
    try:
        lock = (state_dir / "lock").open("rb")
    except FileNotFoundError:
        return True
    with lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return False
    return True


def stop_daemon(state_dir, *, timeout=30):
    """Signal the recorded daemon instance and wait for its catalog lock."""
    state_dir = Path(state_dir)
    deadline = time.monotonic() + timeout
    while not catalog_lock_released(state_dir):
        try:
            endpoint = read_endpoint(state_dir)
        except (FileNotFoundError, ValueError):
            endpoint = None
        if endpoint is not None and endpoint_alive(endpoint):
            if not endpoint_process_identified(endpoint):
                raise UpgradeError("InvalidState", "Stop the legacy daemon manually before upgrading this catalog")
            try:
                pidfd = os.pidfd_open(endpoint["pid"])
            except ProcessLookupError:
                pass
            except (AttributeError, OSError) as error:
                raise UpgradeError("InvalidState", f"Cannot open the daemon pidfd: {error}") from None
            else:
                try:
                    # Check after opening: every subsequent signal targets this handle,
                    # even if the numeric PID is reassigned after the check.
                    if endpoint_process_matches(endpoint):
                        stop_daemon_process(state_dir, endpoint, pidfd, deadline)
                        return
                finally:
                    os.close(pidfd)
        if time.monotonic() >= deadline:
            raise TimeoutError(f"Catalog lock remained held without a verified daemon endpoint for {state_dir}")
        time.sleep(0.05)


def stop_daemon_process(state_dir, endpoint, pidfd, deadline):
    def send_signal(number):
        try:
            signal.pidfd_send_signal(pidfd, number)
        except ProcessLookupError:
            pass

    send_signal(signal.SIGTERM)
    killed = False
    with selectors.DefaultSelector() as selector:
        selector.register(pidfd, selectors.EVENT_READ)
        while True:
            child = MANAGED_DAEMONS.get(endpoint["pid"])
            if child is not None:
                child.poll()
            exited = bool(selector.select(0))
            if catalog_lock_released(state_dir) and (exited or not (state_dir / "endpoint").exists()):
                break
            if time.monotonic() >= deadline:
                if killed or exited:
                    raise TimeoutError(f"Daemon {endpoint['pid']} did not release the catalog lock")
                send_signal(signal.SIGKILL)
                killed = True
                deadline = time.monotonic() + 10
            time.sleep(0.05)


class Supervisor:
    def __init__(self, root, config):
        self.root = root
        self.releases = config["releases"]
        self.initial_version = config["initial_version"]
        self.control = root.with_name(f".{root.name}.upgrade")
        self.control.mkdir(mode=0o700, exist_ok=True)
        require_owner(self.control, mode=0o077, kind=stat.S_ISDIR)
        self.path = self.control / "journal.json"
        self.lock = threading.Lock()
        self.child = None
        self.connection = None
        self.endpoint = None
        self.worker = None
        self.session = "new"
        self.tools = [UPGRADE_TOOL]
        self.local_upgrade_lock = threading.Lock()
        self.upgrade_lock = (self.control / "upgrade.lock").open("a")
        try:
            # Serialize startup against a foreign dance: recovering the
            # journal or starting a daemon behind an in-flight upgrade would
            # resurrect a state directory that the dance is about to move.
            self.acquire_upgrade(UPGRADE_STARTUP_WAIT)
            try:
                self.journal = self.load_journal()
                self.recover()
                self.start_child(self.journal["version"], self.root)
                if not self.path.exists():
                    self.save(self.journal)
            finally:
                self.release_upgrade()
        except BaseException:
            self.upgrade_lock.close()
            raise

    def load_journal(self):
        if self.path.exists():
            return json.loads(self.path.read_text())
        return {"version": self.initial_version, "operations": {}, "pending": None}

    def acquire_upgrade(self, wait):
        """Take the cross-process upgrade lock, waiting up to `wait` seconds."""
        deadline = time.monotonic() + wait
        busy = UpgradeError("UpgradeInProgress", "Another supervisor is upgrading this state directory")
        # flock treats repeated locks on one open file description as the same
        # lock. Serialize acquisition between this supervisor's two threads too.
        if not self.local_upgrade_lock.acquire(timeout=wait):
            raise busy
        try:
            while True:
                try:
                    fcntl.flock(self.upgrade_lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    return
                except BlockingIOError:
                    if time.monotonic() >= deadline:
                        raise busy from None
                    time.sleep(0.05)
        except BaseException:
            self.local_upgrade_lock.release()
            raise

    def release_upgrade(self):
        try:
            fcntl.flock(self.upgrade_lock, fcntl.LOCK_UN)
        finally:
            self.local_upgrade_lock.release()

    def command(self, version, root):
        return release_command(self.releases[version], root)

    def start_child(self, version, root):
        """Connect the supervisor to the shared daemon through the state dir.

        Reuses a live endpoint when one serves the state directory (the
        daemon is shared with other supervisors and direct bridges) and
        starts the release's binary as a detached daemon otherwise. The
        supervisor holds the upgrade lock across every daemon start it
        performs (startup recovery, a dance, and heal), so the manager's own
        lock check is bypassed here; every other client is kept out of a
        dance through that lock. An adopted or started daemon must serve the
        JSON store: the supervisor refuses anything else.
        """
        binary = self.command(version, root)[0]
        url, token = ensure_daemon(root, binary, args=JSON_STORE_ARGS, respect_upgrade_lock=False)
        endpoint = self.require_json_daemon(root)
        if (endpoint["url"], endpoint["token"]) != (url, token):
            raise UpgradeError("ServerUnavailable", "The daemon endpoint changed during connection")
        try:
            running = Path(f"/proc/{endpoint['pid']}/exe").stat()
            configured = Path(binary).stat()
        except OSError as error:
            raise UpgradeError("InvalidRelease", f"Cannot verify the running daemon for {version}: {error}") from None
        if not os.path.samestat(running, configured):
            raise UpgradeError("InvalidRelease",
                               f"The running daemon does not match the configured executable for {version}")
        session = connect_http(url, token=token, timeout=DEFAULT_TIMEOUT)
        try:
            child = session.__enter__()
            child.request("ping")
            tools = child.request("tools/list")["tools"]
        except BaseException:
            session.__exit__(None, None, None)
            raise
        self.connection = session
        self.child = child
        self.endpoint = endpoint
        self.tools = [*[tool for tool in tools if tool["name"] != UPGRADE_TOOL["name"]], UPGRADE_TOOL]

    def require_json_daemon(self, root):
        """Refuse a live daemon the supervisor cannot manage.

        The upgrade journal and the --migrate-vN-copy tooling are defined on
        state.json catalogs, so every daemon this supervisor adopts must
        serve the JSON store. The endpoint file names the daemon's store;
        an endpoint without that field comes from a release that predates
        store identification, and its store cannot be verified.
        """
        try:
            endpoint = read_endpoint(root)
        except (OSError, ValueError) as error:
            raise UpgradeError(
                "InvalidState",
                "The daemon's endpoint file is unreadable, so its state store "
                f"cannot be identified: {error}",
            ) from None
        store = endpoint.get("store")
        if store is None:
            raise UpgradeError(
                "InvalidState",
                "The live daemon's endpoint predates store identification, so "
                "its state store cannot be verified. The supervisor requires a "
                "json-store daemon because its upgrade journal and the "
                "--migrate-vN-copy tooling are defined on state.json catalogs; "
                "stop the daemon and let the supervisor start its own.",
            )
        if store != "json":
            raise UpgradeError(
                "InvalidState",
                f"The live daemon serves the {store!r} state store. The "
                "supervisor requires a json-store daemon because its upgrade "
                "journal and the --migrate-vN-copy tooling are defined on "
                "state.json catalogs; stop the daemon and let the supervisor "
                "start its own.",
            )
        if not endpoint_process_identified(endpoint):
            raise UpgradeError(
                "InvalidState",
                "The daemon endpoint lacks process identity. Stop it manually and use a release "
                "that publishes the boot ID and process start time.",
            )
        return endpoint

    def endpoint_is_current(self):
        if self.child is None:
            return False
        try:
            endpoint = read_endpoint(self.root)
        except (OSError, ValueError):
            return False
        return endpoint == self.endpoint and endpoint_alive(endpoint)

    def stop_child(self):
        session = self.connection
        self.child = self.connection = None
        self.endpoint = None
        if session is not None:
            # Ends this supervisor's HTTP session; the shared daemon keeps
            # running for other clients.
            session.__exit__(None, None, None)

    def close(self):
        worker = self.worker
        if worker is not None:
            worker.join()
        self.stop_child()
        self.upgrade_lock.close()

    def save(self, journal):
        write_journal(self.path, journal)
        self.journal = journal

    def current_version(self):
        if self.worker is not None:
            return self.journal["version"]
        journal = self.load_journal()
        self.journal = journal
        return journal["version"]

    def pending_now(self):
        if self.worker is not None:
            return True
        try:
            journal = json.loads(self.path.read_text())
        except (OSError, ValueError):
            return False
        return isinstance(journal, dict) and journal.get("pending") is not None

    def operation_dir(self, identifier):
        return self.control / identifier

    def restore_previous(self, work):
        backup = work / "previous"
        if backup.exists():
            if self.root.exists():
                self.root.rename(work / "rejected")
            backup.rename(self.root)
            sync_directory(self.root.parent)
            sync_directory(work)

    def recover(self):
        pending = self.journal["pending"]
        if pending is not None:
            work = self.operation_dir(pending)
            # A crash while smoke testing can also orphan its detached daemon.
            stop_daemon(work / "candidate")
            # An interrupted dance can leave a live daemon serving the root,
            # for example a crash after the replacement daemon started but
            # before the journal recorded its outcome. Stop it before the
            # directories move back so no daemon serves a renamed directory.
            stop_daemon(self.root)
            self.restore_previous(work)
            if not self.root.is_dir():
                raise UpgradeError("RecoveryFailed", "The previous state directory is missing")
            self.finish(pending, "failed", error={
                "code": "UpgradeInterrupted", "message": "Recovered the previous state after interruption",
            })

    def finish(self, identifier, status, *, version=None, **details):
        active = version or self.journal["version"]
        operations = dict(self.journal["operations"])
        operations[identifier] = {**operations[identifier], "status": status,
                                  "version": active, **details}
        self.save({"version": active, "operations": operations, "pending": None})

    def unsaved_workspaces(self):
        """List workspaces of the shared daemon that are edited but uncommitted.

        Candidate ids come from the daemon's persisted catalog: every
        create, open, apply, verify, and commit persists the full state, so
        the file covers every client of the daemon, including direct HTTP
        bridges that bypass supervisors. Each candidate is probed through
        the live daemon because inspect_workspace reports the current
        committed state. A workspace that disappeared from the daemon is
        skipped. The daemon's MCP API has no workspace enumeration, so ids
        that never reached the persisted catalog cannot be seen here; such a
        workspace is at most one in-flight request old, and a format
        migration still refuses it on its own terms.
        """
        try:
            catalog = json.loads((self.root / "state.json").read_text())
        except (OSError, ValueError):
            catalog = {}
        unsaved = []
        for identifier in sorted(catalog.get("workspaces", {})):
            reply = self.child.call_tool("inspect_workspace", {"workspace_id": identifier})
            if reply.get("isError"):
                continue
            value = reply.get("structuredContent", {})
            if value.get("state") == "open" and value.get("revision"):
                unsaved.append(identifier)
        return unsaved

    def upgrade(self, args):
        if not isinstance(args, dict):
            raise UpgradeError("InvalidArguments", "Expected an argument object")
        if not all(isinstance(item, str) and 0 < len(item) <= 128 for item in args.values()):
            raise UpgradeError("InvalidArguments", "Invalid upgrade argument value")
        with self.lock:
            self.journal = journal = self.load_journal()
            operations = journal["operations"]
            if args.keys() == {"operation_id"}:
                operation = operations.get(args["operation_id"])
                if not operation:
                    raise UpgradeError("MissingReference", "Unknown upgrade operation")
                return self.public_status(operation)
            if args.keys() != {"version", "idempotency_key"}:
                raise UpgradeError("InvalidArguments", "Supply version and idempotency_key or operation_id")
            version, key = args["version"], args["idempotency_key"]
            if repeated := self.retry_status(operations, version, key):
                return repeated
            if journal["pending"] is not None:
                raise UpgradeError("UpgradeInProgress", "Another upgrade is running")
            self.acquire_upgrade(0)
            started = False
            try:
                # Re-read under the lock: another supervisor may have
                # completed a dance since the first read.
                self.journal = journal = self.load_journal()
                operations = journal["operations"]
                if repeated := self.retry_status(operations, version, key):
                    return repeated
                if journal["pending"] is not None:
                    raise UpgradeError("UpgradeInProgress", "Another upgrade is running")
                current = journal["version"]
                if version not in self.releases:
                    raise UpgradeError("UnknownRelease", "The release is absent from the approved catalog")
                route = self.releases[current]["state_format"], self.releases[version]["state_format"]
                supported_routes = {
                    (6, 7), (7, 7), (6, 8), (7, 8), (8, 8), (6, 9), (7, 9), (8, 9), (9, 9),
                    (6, 10), (7, 10), (8, 10), (9, 10), (10, 10),
                    (6, 11), (7, 11), (8, 11), (9, 11), (10, 11), (11, 11),
                    (6, 12), (7, 12), (8, 12), (9, 12), (10, 12), (11, 12), (12, 12),
                }
                if version != current and route not in supported_routes:
                    raise UpgradeError("UnsupportedUpgrade", "Unsupported server state format transition")
                if version == current:
                    identifier = uuid.uuid4().hex
                    record = {"operation_id": identifier, "status": "running", "version": current,
                              "requested_version": version, "idempotency_key": key}
                    self.save({**journal, "pending": identifier,
                               "operations": {**operations, identifier: record}})
                    self.finish(identifier, "succeeded", snapshot_ids={})
                    return self.public_status(self.journal["operations"][identifier])
                require_release_catalog(self.root)
                if route[0] != route[1]:
                    if not self.endpoint_is_current():
                        self.stop_child()
                        self.start_child(current, self.root)
                    unsaved = self.unsaved_workspaces()
                    if unsaved:
                        raise UpgradeError(
                            "UnsavedWork",
                            "Uncommitted workspaces block the upgrade: " + ", ".join(unsaved),
                        )
                identifier = uuid.uuid4().hex
                record = {"operation_id": identifier, "status": "running", "version": current,
                          "requested_version": version, "idempotency_key": key}
                self.save({**journal, "pending": identifier,
                           "operations": {**operations, identifier: record}})
                worker = threading.Thread(target=self.run_upgrade, args=(identifier, version, route))
                worker.start()
                self.worker = worker
                started = True
                return self.public_status(record)
            finally:
                # A started dance keeps the cross-process lock until its
                # worker releases it in run_upgrade; every synchronous exit
                # releases here.
                if not started:
                    self.release_upgrade()

    @staticmethod
    def public_status(operation):
        return {k: v for k, v in operation.items() if k != "idempotency_key"}

    def retry_status(self, operations, version, key):
        for operation in operations.values():
            if operation["idempotency_key"] == key:
                if operation["requested_version"] != version:
                    raise UpgradeError("Conflict", "Upgrade idempotency key already refers to another release")
                return self.public_status(operation)
        return None

    def run_upgrade(self, identifier, version, route):
        work = self.operation_dir(identifier)
        candidate = work / "candidate"
        try:
            work.mkdir(mode=0o700)
            self.stop_child()
            require_owner(self.root, mode=0o077, kind=stat.S_ISDIR)
            stop_daemon(self.root)
            prepare_copy(self.root, candidate)
            (candidate / "endpoint").unlink(missing_ok=True)
            result = self.prepare_release(version, candidate, route)
            sync_tree(candidate)
            self.root.rename(work / "previous")
            sync_directory(self.root.parent)
            sync_directory(work)
            candidate.rename(self.root)
            sync_directory(self.root.parent)
            sync_directory(work)
            self.start_child(version, self.root)
            with self.lock:
                self.finish(identifier, "succeeded", version=version,
                            snapshot_ids=result["snapshot_ids"],
                            smoke_snapshot_id=result.get("smoke_snapshot_id"),
                            backup_path=str(work / "previous"))
        except Exception as error:
            self.stop_child()
            try:
                stop_daemon(candidate)
                # A dance can fail after the replacement daemon already
                # serves the new directory; stop it before the directories
                # move back so no daemon serves a renamed directory. Other
                # managers cannot restart it meanwhile: they hold no upgrade
                # lock, and their managers refuse a locked state directory.
                stop_daemon(self.root)
                self.restore_previous(work)
                if not self.root.is_dir():
                    raise UpgradeError("RecoveryFailed", "The previous state directory is missing")
                self.start_child(self.journal["version"], self.root)
            except Exception as recovery:
                error = UpgradeError("RecoveryFailed", f"{error}. Previous server unavailable: {recovery}")
                with self.lock:
                    operations = dict(self.journal["operations"])
                    failed = {**operations[identifier], "status": "failed", "error": domain(error)}
                    self.save({**self.journal, "operations": {**operations, identifier: failed}})
                return
            with self.lock:
                self.finish(identifier, "failed", error=domain(error))
        finally:
            with self.lock:
                try:
                    self.release_upgrade()
                finally:
                    self.worker = None

    def prepare_release(self, version, candidate, route):
        # A direct HTTP client may have committed between preflight and stop.
        require_release_catalog(candidate)
        command = self.command(version, candidate)
        if route[0] != route[1]:
            migration = subprocess.run([*command, *JSON_STORE_ARGS, f"--migrate-v{route[0]}-copy"], stdin=subprocess.DEVNULL,
                                       capture_output=True, text=True, timeout=DEFAULT_TIMEOUT)
            if migration.returncode:
                raise UpgradeError("MigrationFailed", migration.stderr.strip() or "State conversion failed")
            result = json.loads(migration.stdout)
        else:
            state_path = candidate / "state.json"
            state = json.loads(state_path.read_text()) if state_path.exists() else {}
            result = {"snapshot_ids": {key: key for key in state.get("snapshots", {})}}
        # Smoke: boot a daemon on the candidate copy and exercise it over
        # MCP before the copy replaces the live directory.
        url, token = ensure_daemon(candidate, command[0], args=JSON_STORE_ARGS, respect_upgrade_lock=False)
        try:
            with connect_http(url, token=token) as child:
                child.request("ping")
                child.request("tools/list")
                if snapshot := result.get("smoke_snapshot_id"):
                    reply = child.call_tool("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64"})
                    if reply.get("isError"):
                        raise UpgradeError("SmokeBuildFailed", reply["content"][0]["text"])
                    if not Path(reply["structuredContent"]["artifact"]).is_file():
                        raise UpgradeError("SmokeBuildFailed", "The smoke build did not create an artifact")
        finally:
            stop_daemon(candidate)
        return result

    def unavailable(self, method, code):
        error = UpgradeError(code, "The package server is temporarily unavailable")
        if method == "tools/call":
            return tool_result(domain(error), is_error=True)
        raise RpcError({"code": -32000, "message": str(error), "data": domain(error)})

    def heal(self):
        """Restart the shared daemon after an outage outside an upgrade.

        Takes the upgrade lock so a concurrent dance (or another
        supervisor's heal) is never racing the restart, then reconnects
        through ensure_daemon. A failed attempt leaves the connection
        dropped, so the next request simply retries the heal. Returns False
        when an upgrade owns the lock, a dance is pending, the reconnect
        fails, or the state directory cannot be adopted (for example an
        endpoint that does not identify the JSON store).
        """
        try:
            self.acquire_upgrade(0)
        except UpgradeError:
            return False
        try:
            journal = self.load_journal()
            if journal["pending"] is not None:
                return False
            self.stop_child()
            self.start_child(journal["version"], self.root)
            return True
        except (OSError, ValueError, KeyError, RpcError, UpgradeError):
            return False
        finally:
            self.release_upgrade()

    def forward(self, method, params):
        """Restore the connection after an outage without replaying tool calls."""
        try:
            return self.child.request(method, **params)
        except OSError:
            pass
        # A transport error does not tell us whether the tool already ran.
        if method == "tools/call":
            if not self.pending_now():
                self.heal()
            error = UpgradeError("RequestOutcomeUnknown",
                                 "The daemon connection was lost and the tool outcome is unknown")
            return tool_result(domain(error), is_error=True)
        if self.pending_now():
            return self.unavailable(method, "UpgradeInProgress")
        if not self.heal():
            return self.unavailable(method, "ServerUnavailable")
        return self.child.request(method, **params)

    def dispatch(self, method, params):
        if method == "ping":
            return {}
        if method == "initialize" and self.session == "new":
            self.session = "initializing"
            requested = params.get("protocolVersion")
            result = {
                "protocolVersion": requested if requested in SUPPORTED_VERSIONS else SUPPORTED_VERSIONS[0],
                "serverInfo": {"name": "llmlang-supervisor", "version": self.current_version()},
                "capabilities": {"tools": {}, "resources": {}},
            }
            if self.child is not None:
                if "instructions" in self.child.server:
                    result["instructions"] = self.child.server["instructions"]
                if "prompts" in self.child.server.get("capabilities", {}):
                    result["capabilities"]["prompts"] = {}
            return result
        if self.session != "ready":
            raise RpcError({"code": -32600, "message": "Initialization required"})
        if method == "tools/call" and params.get("name") == "upgrade_server":
            try:
                return tool_result(self.upgrade(params.get("arguments", {})))
            except UpgradeError as error:
                return tool_result(domain(error), is_error=True)
        pending = self.pending_now()
        if pending:
            return self.unavailable(method, "UpgradeInProgress")
        if not self.endpoint_is_current():
            # A foreign upgrade can replace the daemon and change its schemas.
            if not self.heal():
                return self.unavailable(method, "ServerUnavailable")
        if method == "tools/list":
            return {"tools": self.tools}
        return self.forward(method, params)

    def handle(self, line):
        def response(request_id, **fields):
            return {"jsonrpc": "2.0", "id": request_id, **fields}

        try:
            request = json.loads(line)
        except ValueError:
            return response(None, error={"code": -32700, "message": "Parse error"})
        if (not isinstance(request, dict) or request.get("jsonrpc") != "2.0"
                or not isinstance(request.get("method"), str)):
            return response(None, error={"code": -32600, "message": "Invalid request"})
        method = request["method"]
        if "id" not in request:
            if method == "notifications/initialized" and self.session == "initializing":
                self.session = "ready"
            return None
        identifier = request["id"]
        params = request.get("params", {})
        if not isinstance(params, dict):
            return response(identifier, error={"code": -32602, "message": "Invalid params"})
        try:
            return response(identifier, result=self.dispatch(method, params))
        except RpcError as error:
            return response(identifier, error=error.error)
        except (OSError, EOFError, ValueError) as error:
            return response(identifier, error={"code": -32603, "message": str(error)})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", type=Path, required=True)
    parser.add_argument("--releases", type=Path, required=True)
    args = parser.parse_args()
    try:
        require_owner(args.releases, mode=0o022, kind=stat.S_ISREG)
        config = json.loads(args.releases.read_text())
        supervisor = Supervisor(args.state_dir.resolve(), config)
        try:
            for line in sys.stdin:
                reply = supervisor.handle(line)
                if reply is not None:
                    print(json.dumps(reply), flush=True)
        finally:
            supervisor.close()
    except (OSError, ValueError, KeyError, RuntimeError, EOFError) as error:
        print(f"llmlang-supervisor: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

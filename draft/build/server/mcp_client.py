"""Call llmlang-server over MCP, manage its daemon for a state directory,
or bridge a stdio client to the daemon's HTTP endpoint."""

import argparse
from contextlib import contextmanager, nullcontext, suppress
import ctypes
import fcntl
from functools import cache
import json
import math
import os
from pathlib import Path
import secrets
import subprocess
import sys
import threading
import time
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener


SUPPORTED_VERSIONS = ("2025-11-25",)
DEFAULT_TIMEOUT = 180

# How many times a manager whose cold-started daemon exited re-reads the
# endpoint file while a concurrent manager's winning daemon publishes it.
ENDPOINT_RACE_ATTEMPTS = 20

# Daemons this process started, keyed by pid. The reaper thread polls each
# handle so an exited daemon is reaped promptly and stops counting as alive
# for endpoint checks: a zombie still answers os.kill(pid, 0), and a manager
# that never spawns another subprocess would otherwise never reap it, making
# every later ensure_daemon reuse a dead endpoint.
MANAGED_DAEMONS = {}
_reaper_lock = threading.Lock()


def _reap_managed_daemons():
    while True:
        time.sleep(0.5)
        for pid, child in list(MANAGED_DAEMONS.items()):
            if child.poll() is not None:
                MANAGED_DAEMONS.pop(pid, None)


def track_daemon(child):
    """Register a started daemon and keep a reaper thread running for it."""
    MANAGED_DAEMONS[child.pid] = child
    with _reaper_lock:
        for thread in threading.enumerate():
            if thread.name == "llmlang-daemon-reaper":
                return
        threading.Thread(target=_reap_managed_daemons, name="llmlang-daemon-reaper",
                         daemon=True).start()


class RpcError(RuntimeError):
    """A JSON-RPC error, with the original code, message, and optional data."""

    def __init__(self, error):
        super().__init__(error["message"])
        self.error = error


class UpgradeInProgress(RuntimeError):
    """Another manager holds the state directory's cross-process upgrade lock.

    An upgrade dance stops the daemon, copies the state directory, and swaps
    directories under the lock, so ensure_daemon refuses to start a daemon
    against, or adopt an endpoint of, a state directory whose lock is held:
    such a daemon would race the directory swap or serve stale files.
    """


class NoRedirects(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class SessionLost(OSError):
    """The daemon reports this MCP session as unknown or expired (HTTP 404).

    The transport raises it to give exchange a chance to re-establish the
    session transparently; callers treat it like any other transport error.
    """


class HttpTransport:
    def __init__(self, url, token, *, state_dir=None):
        self._state_dir = state_dir
        self._initialize = None
        self._opener = build_opener(NoRedirects())
        self._set_endpoint(url, token)

    def _set_endpoint(self, url, token):
        parsed = urlsplit(url)
        if (parsed.scheme not in {"http", "https"} or not parsed.hostname
                or parsed.username is not None or parsed.fragment):
            raise ValueError("Expected an HTTP(S) MCP endpoint URL without credentials or fragment")
        if not token or any(not 33 <= ord(char) <= 126 for char in token):
            raise ValueError("Set LLMLANG_MCP_TOKEN to the daemon's bearer token")
        self._url = url
        self._token = token
        self._headers = {
            "Authorization": f"Bearer {token}",
            "Accept": "application/json, text/event-stream",
        }

    def _refresh_endpoint(self):
        """Pick up a replacement daemon's URL and token before sending requests."""
        if self._state_dir is None:
            return
        try:
            endpoint = read_endpoint(self._state_dir)
        except FileNotFoundError:
            return  # The daemon may be between stop and restart.
        url, token = endpoint["url"], endpoint.get("token")
        if token is None:
            token = os.environ.get("LLMLANG_MCP_TOKEN")
        if (url, token) != (self._url, self._token):
            self._set_endpoint(url, token)

    def _open(self, method, data, deadline):
        remaining = None if deadline is None else deadline - time.monotonic()
        if remaining is not None and remaining <= 0:
            raise TimeoutError("MCP HTTP deadline exceeded")
        headers = self._headers.copy()
        if data is not None:
            headers["Content-Type"] = "application/json"
        request = Request(self._url, data=data, headers=headers, method=method)
        try:
            return self._opener.open(request, timeout=remaining)
        except HTTPError as error:
            error.close()
            detail = " (session may have expired)" if error.code == 404 and "Mcp-Session-Id" in headers else ""
            message = f"MCP HTTP {error.code} {error.reason}{detail}"
            if error.code == 404:
                raise SessionLost(message) from None
            raise OSError(message) from None

    def _post(self, message, deadline):
        data = json.dumps(message, allow_nan=False).encode("utf-8")
        with self._open("POST", data, deadline) as response:
            if "id" not in message and response.status == 202:
                return None
            if response.headers.get_content_type() != "application/json":
                raise ValueError("Expected a JSON response from the LLMLang daemon")
            reply = json.load(response)
            if message.get("method") == "initialize":
                session = response.headers.get("Mcp-Session-Id")
                result = reply.get("result") if isinstance(reply, dict) else None
                if isinstance(result, dict):
                    version = result.get("protocolVersion")
                    if version not in SUPPORTED_VERSIONS:
                        raise ValueError(f"Unsupported MCP protocol version: {version!r}")
                    if session:
                        self._headers["Mcp-Session-Id"] = session
                    self._headers["MCP-Protocol-Version"] = version
            return reply

    def _reinitialize(self, deadline):
        """Discard the lost session and run a complete initialize handshake.

        Session identity and the protocol version header reset fully; the new
        session id and negotiated version are captured from the response.
        """
        self._headers.pop("Mcp-Session-Id", None)
        self._headers.pop("MCP-Protocol-Version", None)
        reply = self._post(self._initialize, deadline)
        if not isinstance(reply, dict) or not isinstance(reply.get("result"), dict):
            raise OSError("LLMLang daemon did not accept MCP session initialization")
        try:
            self._post({"jsonrpc": "2.0", "method": "notifications/initialized"}, deadline)
        except (OSError, ValueError):
            self._headers.pop("Mcp-Session-Id", None)
            self._headers.pop("MCP-Protocol-Version", None)
            raise

    def exchange(self, message, deadline):
        self._refresh_endpoint()
        if message.get("method") == "initialize":
            reply = self._post(message, deadline)
            if isinstance(reply, dict) and isinstance(reply.get("result"), dict):
                self._initialize = message
            return reply
        if self._initialize is not None and "Mcp-Session-Id" not in self._headers:
            self._reinitialize(deadline)
            if message.get("method") == "notifications/initialized":
                return None
        try:
            return self._post(message, deadline)
        except SessionLost:
            if self._initialize is None:
                raise
            self._refresh_endpoint()
            self._reinitialize(deadline)
            if "id" not in message:
                return None  # Notifications have no reply to wait for; do not repeat them.
            return self._post(message, deadline)  # A repeated 404 propagates as a normal error.

    def close(self):
        if "Mcp-Session-Id" in self._headers:
            with suppress(OSError):
                self._open("DELETE", None, time.monotonic() + 2).close()


class Client:
    def __init__(self, transport, timeout):
        self._transport = transport
        self._timeout = timeout
        self._next_id = 1
        self.server = self.request(
            "initialize", protocolVersion=SUPPORTED_VERSIONS[0], capabilities={},
            clientInfo={"name": "llmlang-python", "version": "1.0.0"},
        )
        version = self.server.get("protocolVersion")
        if version not in SUPPORTED_VERSIONS:
            raise ValueError(f"Unsupported MCP protocol version: {version!r}")
        self._exchange({"method": "notifications/initialized"})

    def _exchange(self, message):
        deadline = None if self._timeout is None else time.monotonic() + self._timeout
        return self._transport.exchange({"jsonrpc": "2.0", **message}, deadline)

    def request(self, method, /, **params):
        """Send an MCP request and return its complete result object."""
        request_id = self._next_id
        self._next_id += 1
        response = self._exchange({"id": request_id, "method": method, "params": params})
        if not isinstance(response, dict) or response.get("jsonrpc") != "2.0":
            raise ValueError("Invalid MCP response")
        if type(response.get("id")) is not int or response["id"] != request_id:
            raise ValueError(f"Unexpected MCP response ID: {response.get('id')!r}")
        if "error" in response:
            raise RpcError(response["error"])
        if "result" not in response:
            raise ValueError("Missing MCP response result")
        return response["result"]

    def call_tool(self, name, arguments):
        """Call a tool by its advertised name, retaining MCP content and errors."""
        return self.request("tools/call", name=name, arguments=arguments)


def validate_timeout(timeout):
    if not math.isfinite(timeout) or timeout <= 0:
        raise ValueError("Request timeout must be a positive, finite number")


@contextmanager
def connect_http(url, *, token=None, timeout=DEFAULT_TIMEOUT):
    """Open a daemon session. Explicit timeout=None waits for the entire response."""
    if timeout is not None:
        validate_timeout(timeout)
    transport = HttpTransport(url, os.environ.get("LLMLANG_MCP_TOKEN") if token is None else token)
    try:
        yield Client(transport, timeout)
    finally:
        transport.close()


def read_endpoint(state_dir):
    """Read the daemon's endpoint file from a server state directory.

    Args:
        state_dir: path of the server state directory holding `endpoint`.

    Returns:
        The endpoint object: a dict with a nonempty "url" string, a "pid"
        integer above zero, and a "token" that is a string or None. A "store"
        string naming the daemon's state store ("memory", "json", or
        "sqlite") is present on endpoints published by releases that identify
        the store; the field may be absent on older endpoint files, and any
        caller that needs it must treat a missing value as unknown. Linux
        endpoints identify the process instance with "boot_id" and
        "process_start_ticks". macOS endpoints use "darwin_process_start_us".

    Raises:
        FileNotFoundError: the endpoint file does not exist.
        ValueError: the file holds no valid JSON or misses the expected
            fields.
    """
    path = Path(state_dir) / "endpoint"
    endpoint = json.loads(path.read_bytes())
    if (not isinstance(endpoint, dict)
            or not isinstance(endpoint.get("url"), str) or not endpoint["url"]
            or type(endpoint.get("pid")) is not int or endpoint["pid"] < 1
            or not (endpoint.get("token") is None or isinstance(endpoint.get("token"), str))
            or not (endpoint.get("store") is None
                    or (isinstance(endpoint.get("store"), str) and endpoint["store"]))):
        raise ValueError(f"Malformed daemon endpoint file: {path}")
    if ("process_start_ticks" in endpoint and
            (type(endpoint["process_start_ticks"]) is not int or endpoint["process_start_ticks"] < 0)):
        raise ValueError(f"Malformed daemon endpoint file: {path}")
    if "boot_id" in endpoint and (not isinstance(endpoint["boot_id"], str) or not endpoint["boot_id"]):
        raise ValueError(f"Malformed daemon endpoint file: {path}")
    if ("darwin_process_start_us" in endpoint and
            (type(endpoint["darwin_process_start_us"]) is not int or endpoint["darwin_process_start_us"] <= 0)):
        raise ValueError(f"Malformed daemon endpoint file: {path}")
    return endpoint


def endpoint_process_identified(endpoint):
    return "process_start_ticks" in endpoint and "boot_id" in endpoint


def endpoint_process_matches(endpoint):
    """Match the Linux process incarnation recorded at daemon startup."""
    try:
        boot_id = Path("/proc/sys/kernel/random/boot_id").read_text().strip()
        fields = Path(f"/proc/{endpoint['pid']}/stat").read_bytes().rpartition(b") ")[2].split()
        # The suffix starts at field 3 (state); starttime is field 22.
        return (boot_id == endpoint["boot_id"] and int(fields[19]) == endpoint["process_start_ticks"]
                and fields[0] not in {b"Z", b"X"})
    except (OSError, ValueError, IndexError):
        return False


class _DarwinBsdProcessInfo(ctypes.Structure):
    """The proc_bsdinfo record from Darwin's <sys/proc_info.h>."""

    _fields_ = [
        ("flags", ctypes.c_uint32),
        ("status", ctypes.c_uint32),
        ("exit_status", ctypes.c_uint32),
        ("pid", ctypes.c_uint32),
        ("parent_pid", ctypes.c_uint32),
        ("effective_uid", ctypes.c_uint32),
        ("effective_gid", ctypes.c_uint32),
        ("real_uid", ctypes.c_uint32),
        ("real_gid", ctypes.c_uint32),
        ("saved_uid", ctypes.c_uint32),
        ("saved_gid", ctypes.c_uint32),
        ("reserved", ctypes.c_uint32),
        ("command", ctypes.c_char * 16),
        ("name", ctypes.c_char * 32),
        ("file_count", ctypes.c_uint32),
        ("group_id", ctypes.c_uint32),
        ("job_control_count", ctypes.c_uint32),
        ("terminal_device", ctypes.c_uint32),
        ("terminal_group_id", ctypes.c_uint32),
        ("nice", ctypes.c_int32),
        ("start_seconds", ctypes.c_uint64),
        ("start_microseconds", ctypes.c_uint64),
    ]


@cache
def _darwin_proc_pidinfo():
    proc_pidinfo = ctypes.CDLL("/usr/lib/libSystem.B.dylib").proc_pidinfo
    proc_pidinfo.argtypes = (
        ctypes.c_int, ctypes.c_int, ctypes.c_uint64,
        ctypes.POINTER(_DarwinBsdProcessInfo), ctypes.c_int,
    )
    proc_pidinfo.restype = ctypes.c_int
    return proc_pidinfo


def _darwin_process_start_us(pid):
    if pid > 0x7fff_ffff:
        return None
    info = _DarwinBsdProcessInfo()
    size = ctypes.sizeof(info)
    proc_pidtbsdinfo = 3  # <sys/proc_info.h>
    zombie = 5  # SZOMB in <sys/proc.h>
    try:
        written = _darwin_proc_pidinfo()(pid, proc_pidtbsdinfo, 0, ctypes.byref(info), size)
    except (OSError, AttributeError):
        return None
    if written != size or info.pid != pid or info.status == zombie:
        return None
    return info.start_seconds * 1_000_000 + info.start_microseconds


def endpoint_alive(endpoint):
    """Report whether an endpoint object describes a live daemon process.

    Args:
        endpoint: dict as returned by read_endpoint (or any object).

    Returns:
        True when the object carries a URL and identifies a live daemon.
        macOS requires the recorded process start time. Legacy Linux
        endpoints fall back to a PID liveness check. No HTTP probe is made.

    Raises:
        Nothing; every problem is reported as False.
    """
    if not isinstance(endpoint, dict):
        return False
    pid = endpoint.get("pid")
    if type(pid) is not int or pid < 1 or not endpoint.get("url"):
        return False
    if sys.platform == "darwin":
        started = endpoint.get("darwin_process_start_us")
        return type(started) is int and started > 0 and started == _darwin_process_start_us(pid)
    if endpoint_process_identified(endpoint):
        return endpoint_process_matches(endpoint)
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        pass  # A live process this user cannot signal still serves the endpoint.
    except (OSError, OverflowError):
        return False
    # A detached daemon may be reparented to an init that does not reap it.
    # Linux still allows signal 0 for a zombie, even though it cannot serve MCP.
    try:
        process_stat = Path(f"/proc/{pid}/stat").read_bytes()
    except FileNotFoundError:
        return not sys.platform.startswith("linux") or not Path("/proc/self/stat").is_file()
    except OSError:
        return True
    _, _, fields = process_stat.rpartition(b") ")
    return not fields.startswith((b"Z ", b"X "))


def daemon_log_tail(path, limit=2048):
    """Return the tail of a daemon log file for inclusion in error messages.

    Args:
        path: path of the log file to read.
        limit: maximum number of trailing bytes to include.

    Returns:
        The decoded, whitespace-trimmed tail of the file, or the string
        "<no daemon log>" when the file cannot be read.

    Raises:
        Nothing.
    """
    try:
        with open(path, "rb") as log:
            log.seek(0, os.SEEK_END)
            log.seek(max(0, log.tell() - limit))
            return log.read().decode("utf-8", "replace").strip()
    except OSError:
        return "<no daemon log>"


def upgrade_lock_path(state_dir):
    """Return the path of a state directory's cross-process upgrade lock.

    The MCP supervisor keeps its control directory next to the state
    directory as `.<state-dir-name>.upgrade` (with the state directory resolved)
    and serializes its dances through `<control>/upgrade.lock`. Managers
    reuse the same path so every client arbitrates against the same lock.
    """
    state_dir = Path(state_dir).resolve()
    return state_dir.with_name(f".{state_dir.name}.upgrade") / "upgrade.lock"


@contextmanager
def hold_daemon_start_lock(state_dir):
    """Keep the supervisor from swapping the catalog during daemon discovery."""
    path = upgrade_lock_path(state_dir)
    try:
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    except PermissionError:
        # A service account may own its state directory under a parent such as
        # /var/lib where it cannot create a sibling supervisor control directory.
        # An existing control directory must still arbitrate discovery.
        try:
            path.parent.stat()
        except FileNotFoundError:
            yield
            return
        raise
    with open(path, "a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_SH | fcntl.LOCK_NB)
        except BlockingIOError:
            raise UpgradeInProgress(
                "another manager is upgrading this state directory; the daemon "
                "was neither started nor adopted because an upgrade dance owns "
                "the upgrade lock"
            ) from None
        yield


def ensure_daemon(state_dir, server_bin, *, args=(), respect_upgrade_lock=True):
    """Ensure a daemon serves the state directory and return its connection data.

    Args:
        state_dir: server state directory that holds the endpoint file.
        server_bin: path of the llmlang-server binary used to start a daemon
            when none is running.
        args: extra server command-line arguments inserted before
            --state-dir, for example --state-store. They apply only when a
            daemon must be started; an already live endpoint is reused
            whatever arguments it was started with.
        respect_upgrade_lock: raise UpgradeInProgress instead of starting or
            adopting a daemon when another manager holds the state
            directory's cross-process upgrade lock. Pass False only when the
            caller itself holds that lock, as the MCP supervisor does across
            every daemon start it performs.

    Returns:
        (url, token): the endpoint URL of a live daemon and its bearer token.

    Raises:
        ValueError: a daemon must be started but server_bin is empty, or the
            endpoint file is malformed.
        UpgradeInProgress: respect_upgrade_lock is set and the state
            directory's upgrade lock is held by another manager.
        TimeoutError: the started daemon published no endpoint file within
            15 seconds; the message ends with the tail of
            <state-dir>/server.log.
        OSError: the started daemon exited before publishing its endpoint
            and no concurrent manager's daemon took over the state
            directory; the message ends with the tail of
            <state-dir>/server.log.

    An already live endpoint is reused as is; a daemon this process started
    is reaped before the liveness check so an exited daemon reads as dead.
    macOS daemons that published a PID without a start time must be stopped
    before the manager can start a replacement for their state directory.
    The upgrade lock is held from discovery through endpoint publication, so
    a manager never adopts or starts a daemon during a dance. A started daemon
    runs detached in its own session and deliberately outlives this process;
    its output goes to <state-dir>/server.log. A background reaper thread
    keeps polling the process handles of daemons started here, because a
    zombie still answers os.kill(pid, 0) and a long-lived manager would
    otherwise reuse a dead endpoint forever. The bearer token is always
    freshly generated (secrets.token_urlsafe(32)) and passed to the daemon
    through its environment, so the manager knows the value without trusting
    an inherited LLMLANG_MCP_TOKEN. The token is never printed.

    Two managers can cold-start daemons for the same empty state directory
    at once. The server holds an exclusive lock per state directory, so the
    losing daemon exits reporting the directory as already in use, while the
    winner publishes its endpoint. When the started daemon exits, the
    endpoint file is re-read a bounded number of times to adopt the winner
    before the failure is reported.
    """
    state_dir = Path(state_dir).resolve()
    lock = hold_daemon_start_lock(state_dir) if respect_upgrade_lock else nullcontext()
    with lock:
        return _ensure_daemon(state_dir, server_bin, args)


def _ensure_daemon(state_dir, server_bin, args):
    try:
        endpoint = read_endpoint(state_dir)
    except (FileNotFoundError, ValueError):
        endpoint = None
    if endpoint is not None:
        child = MANAGED_DAEMONS.get(endpoint.get("pid"))
        if child is not None:
            child.poll()  # Reap first so a just-exited daemon reads as dead.
        if endpoint_alive(endpoint):
            return endpoint["url"], endpoint.get("token")

    if not server_bin:
        raise ValueError("a daemon must be started, but no server binary is set (--server PATH)")
    os.makedirs(state_dir, mode=0o700, exist_ok=True)
    log_path = state_dir / "server.log"
    token = secrets.token_urlsafe(32)
    command = [str(server_bin), "--daemon", "--listen", "127.0.0.1:0", *args,
               "--state-dir", str(state_dir)]
    environment = {**os.environ, "LLMLANG_MCP_TOKEN": token}
    with open(log_path, "ab") as log:
        child = subprocess.Popen(command, start_new_session=True, stdin=subprocess.DEVNULL,
                                 stdout=log, stderr=log, env=environment)
        track_daemon(child)
        deadline = time.monotonic() + 15
        while True:
            try:
                endpoint = read_endpoint(state_dir)
            except (FileNotFoundError, ValueError):
                endpoint = None
            if endpoint is not None and endpoint.get("pid") == child.pid and endpoint_alive(endpoint):
                # Do not wait for the child: the daemon outlives this manager
                # deliberately as a detached process.
                return endpoint["url"], endpoint.get("token")
            if child.poll() is not None:
                # A concurrent manager's daemon may have won the state
                # directory lock ("already in use") and published its own
                # endpoint. Re-read the endpoint a bounded number of times
                # to adopt the winner before reporting this child's exit.
                for _ in range(ENDPOINT_RACE_ATTEMPTS):
                    try:
                        endpoint = read_endpoint(state_dir)
                    except (FileNotFoundError, ValueError):
                        endpoint = None
                    if endpoint is not None and endpoint_alive(endpoint):
                        return endpoint["url"], endpoint.get("token")
                    time.sleep(0.1)
                raise OSError(
                    f"daemon exited with status {child.returncode}: {daemon_log_tail(log_path)}")
            if time.monotonic() >= deadline:
                child.kill()
                child.wait()
                raise TimeoutError(
                    f"daemon published no endpoint within 15s: {daemon_log_tail(log_path)}")
            time.sleep(0.05)


@contextmanager
def connect_state_dir(state_dir, server_bin, *, timeout=DEFAULT_TIMEOUT):
    """Ensure a daemon for the state directory and open an initialized session.

    Args:
        state_dir: server state directory that holds the endpoint file.
        server_bin: path of the llmlang-server binary, required when no
            daemon is running for this state directory yet.
        timeout: request timeout in seconds for every exchange.

    Yields:
        An initialized Client connected to the daemon over HTTP.

    Raises:
        Whatever ensure_daemon, connect_http, or the initialize handshake
        raise.

    A daemon started here runs detached and keeps serving after the block.
    """
    validate_timeout(timeout)
    state_dir = Path(state_dir).resolve()
    url, token = ensure_daemon(state_dir, server_bin)
    if token is None:
        token = os.environ.get("LLMLANG_MCP_TOKEN")
    transport = HttpTransport(url, token, state_dir=state_dir)
    try:
        yield Client(transport, timeout)
    finally:
        transport.close()


def _unique_fields(pairs):
    fields = {}
    for key, value in pairs:
        if key in fields:
            raise ValueError("Duplicate JSON key in MCP input")
        fields[key] = value
    return fields


def parse_mcp_input(raw):
    """Reject repeated names within each request object before any keys are lost."""
    return json.loads(raw, object_pairs_hook=_unique_fields)


def bridge(url, timeout, *, state_dir=None, server_bin=None):
    validate_timeout(timeout)
    token = None
    if state_dir is not None:
        state_dir = Path(state_dir).resolve()
        url, token = ensure_daemon(state_dir, server_bin)
    if token is None:
        token = os.environ.get("LLMLANG_MCP_TOKEN")
    transport = HttpTransport(url, token, state_dir=state_dir)
    try:
        for line in sys.stdin.buffer:
            try:
                message = parse_mcp_input(line.decode("utf-8"))
            except ValueError:
                reply = bridge_error(None, -32700, "Parse error")
            else:
                reply = forward(transport, message, timeout)
            if reply is not None:
                sys.stdout.buffer.write(json.dumps(reply).encode("utf-8") + b"\n")
                sys.stdout.buffer.flush()
    finally:
        transport.close()


def bridge_error(request_id, code, message):
    return {"jsonrpc": "2.0", "id": request_id, "error": {"code": code, "message": message}}


def forward(transport, message, timeout):
    if not isinstance(message, dict) or message.get("jsonrpc") != "2.0":
        return bridge_error(None, -32600, "Invalid Request")
    try:
        return transport.exchange(message, time.monotonic() + timeout)
    except (OSError, ValueError) as error:
        if "id" in message:
            return bridge_error(message["id"], -32000, str(error))
        print(f"mcp_client: {error}", file=sys.stderr)
        return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("method", nargs="?", help="MCP method, e.g. tools/list or tools/call")
    parser.add_argument("params", nargs="?", default="{}", help="JSON object or - for stdin")
    parser.add_argument("--timeout", type=float, default=DEFAULT_TIMEOUT, help="request timeout in seconds")
    parser.add_argument("--stdio", action="store_true", help="bridge stdin/stdout to the daemon")
    endpoint = parser.add_mutually_exclusive_group(required=True)
    endpoint.add_argument("--boolean-evidence", action="store_true",
                          help="offline sequence evidence, use capabilities or check -")
    endpoint.add_argument("--url", help="LLMLang daemon MCP endpoint URL")
    endpoint.add_argument("--state-dir", help="state directory whose daemon to ensure and use")
    parser.add_argument("--server", metavar="PATH",
                        help="llmlang-server binary used by --state-dir to start a daemon")
    args = parser.parse_args()
    if args.boolean_evidence:
        import boolean_evidence
        if args.stdio or args.server:
            parser.error("offline evidence does not use a server")
        if args.method == "capabilities" and args.params == "{}":
            print(json.dumps(boolean_evidence.CAPABILITIES))
            return 0
        if args.method != "check" or args.params != "-":
            parser.error("expected capabilities or check -")
        result = boolean_evidence.request(sys.stdin.buffer.read(65537))
        print(json.dumps(result))
        return int(result["status"] not in ("unsat", "sat"))
    if args.stdio:
        if args.method is not None:
            parser.error("--stdio takes no MCP method")
    elif args.method is None:
        parser.error("an MCP method is required unless using --stdio")
    try:
        if args.stdio:
            bridge(args.url, args.timeout, state_dir=args.state_dir, server_bin=args.server)
            return 0
        params = parse_mcp_input(sys.stdin.read() if args.params == "-" else args.params)
        if not isinstance(params, dict):
            raise ValueError("MCP params must be a JSON object")
        if args.method == "initialize" and params:
            raise ValueError("initialize is automatic and takes no CLI params")
        if args.url:
            session = connect_http(args.url, timeout=args.timeout)
        else:
            session = connect_state_dir(args.state_dir, args.server, timeout=args.timeout)
        with session as client:
            result = client.server if args.method == "initialize" else client.request(args.method, **params)
        print(json.dumps(result, indent=2))
        return int(args.method == "tools/call" and result.get("isError", False))
    except RpcError as error:
        print(json.dumps(error.error), file=sys.stderr)
    except (EOFError, OSError, UpgradeInProgress, ValueError) as error:
        print(f"mcp_client: {error}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())

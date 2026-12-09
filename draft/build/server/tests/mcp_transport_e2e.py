"""Exercise the HTTP daemon, the client-side stdio bridge, and the state-dir client manager."""

from contextlib import contextmanager, suppress
import json
import os
from http.cookies import SimpleCookie
from pathlib import Path
import secrets
import selectors
import signal
import socket
import subprocess
import sys
import tempfile
import time
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen

SERVER_DIR = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SERVER_DIR))

from mcp_client import RpcError, connect_http, endpoint_alive, read_endpoint
from mcp_test_daemon import daemon

ENDPOINT_TIMEOUT = 15


def wait_endpoint(state, pid, *, process=None, timeout=ENDPOINT_TIMEOUT):
    """Poll a state directory until its endpoint file names the given pid."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            endpoint = read_endpoint(state)
        except (FileNotFoundError, ValueError):
            endpoint = None
        if endpoint is not None and endpoint.get("pid") == pid:
            return endpoint
        if process is not None and process.poll() is not None:
            raise AssertionError(
                f"Daemon {pid} exited with status {process.returncode} "
                f"before publishing its endpoint:\n{process.stderr.read()}")
        time.sleep(0.05)
    raise AssertionError(f"Daemon {pid} published no endpoint in {state} within {timeout}s")


def wait_gone(endpoint, timeout=10):
    """Wait for a detached daemon to stop, even if its parent has yet to reap it."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if not endpoint_alive(endpoint):
            return
        time.sleep(0.05)
    raise AssertionError(f"Daemon {endpoint['pid']} was still running after {timeout}s")


def wait_endpoint_gone(state, timeout=10):
    """Wait until the state directory's endpoint file disappears."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if not (Path(state) / "endpoint").exists():
            return
        time.sleep(0.05)
    raise AssertionError(f"Endpoint file still present in {state} after {timeout}s")


def exercise(executable, state):
    state_args = ["--state-dir", state]
    with daemon(executable, *state_args) as (url, token):
        # The endpoint file identifies the daemon's state store alongside the
        # connection details.
        endpoint = read_endpoint(state)
        assert endpoint["store"] == "memory", endpoint
        env = {**os.environ, "LLMLANG_MCP_TOKEN": token}
        headers = {
            "Authorization": f"Bearer {token}",
            "Accept": "application/json, text/event-stream",
            "Content-Type": "application/json",
        }

        def http(method, message=None, *, extra=None):
            data = json.dumps(message).encode() if message is not None else None
            request = Request(url, method=method, data=data,
                              headers=headers if extra is None else extra)
            try:
                with urlopen(request, timeout=5) as response:
                    return response.status, response.headers, response.read()
            except HTTPError as error:
                with error:
                    return error.code, error.headers, error.read()

        initialize = {
            "jsonrpc": "2.0", "id": "init", "method": "initialize",
            "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                       "clientInfo": {"name": "transport-e2e", "version": "1"}},
        }
        notice = {"jsonrpc": "2.0", "method": "notifications/initialized"}
        tools = {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}
        assert http("POST", initialize, extra={"Content-Type": "application/json"})[0] == 401
        assert http("POST", initialize, extra={**headers, "Origin": "https://example.test"})[0] == 403
        assert http("GET")[0] == 405
        assert http("POST", tools)[0] == 400
        status, response_headers, payload = http("POST", initialize)
        assert status == 200 and json.loads(payload)["result"]["protocolVersion"] == "2025-06-18"
        session = response_headers["Mcp-Session-Id"]
        session_headers = {**headers, "Mcp-Session-Id": session, "MCP-Protocol-Version": "2025-06-18"}
        assert json.loads(http("POST", tools, extra=session_headers)[2])["error"]["code"] == -32600
        assert http("POST", notice, extra={**session_headers, "MCP-Protocol-Version": "2025-11-25"})[0] == 400
        assert http("POST", notice, extra=session_headers)[0] == 202

        with connect_http(url, token=token, timeout=5) as client:
            assert client.server["protocolVersion"] == "2025-11-25"
            assert client.request("ping") == {}
            result = client.call_tool("create_package", {"name": "network", "language_version": "0.1.0.0.0"})
            workspace = result["structuredContent"]["workspace_id"]
            try:
                client.request("unrecognized")
            except RpcError as error:
                assert error.error["code"] == -32601
            else:
                raise AssertionError("Expected a JSON-RPC method error")
        assert "tools" in json.loads(http("POST", tools, extra=session_headers)[2])["result"]
        assert http("DELETE", extra=session_headers)[0] == 204
        assert http("POST", tools, extra=session_headers)[0] == 404

        command = [sys.executable, "-B", SERVER_DIR / "mcp_client.py", "--stdio", "--url", url]
        resource = f"llmlang://workspace/{workspace}"
        requests = [initialize, notice, {
            "jsonrpc": "2.0", "id": "read", "method": "resources/read", "params": {"uri": resource},
        }]
        output = subprocess.check_output(command, env=env, timeout=10, text=True,
                                         input="\n".join(map(json.dumps, requests)) + "\n")
        handshake, read = map(json.loads, output.splitlines())
        assert handshake["id"] == "init" and handshake["result"]["protocolVersion"] == "2025-06-18"
        assert read["id"] == "read" and read["result"]["contents"][0]["uri"] == resource

        cli = [sys.executable, "-B", SERVER_DIR / "mcp_client.py", "resources/read", "-", "--url", url]
        output = subprocess.check_output(cli, env=env, timeout=10, text=True,
                                         input=json.dumps({"uri": resource}))
        assert json.loads(output)["contents"][0]["uri"] == resource

    with daemon(executable, *state_args) as (url, token):
        with connect_http(url, token=token, timeout=5) as client:
            fresh = client.call_tool(
                "create_package", {"name": "fresh", "language_version": "0.1.0.0.0"}
            )["structuredContent"]
            assert fresh["workspace_id"] != workspace
            try:
                client.request("resources/read", uri=resource)
            except RpcError as error:
                assert error.error["data"]["code"] == "MissingReference", error.error
            else:
                raise AssertionError("Default memory store restored a workspace after restart")
    assert not (state / "state.json").exists()
    assert not (state / "state.sqlite3").exists()


def client_cli(*arguments, env):
    """Run the bundled client CLI and return its completed process."""
    command = [sys.executable, "-B", SERVER_DIR / "mcp_client.py", *arguments]
    return subprocess.run(command, env=env, capture_output=True, text=True, timeout=120)


@contextmanager
def managed_state(state):
    """Stop any detached daemon started by the test for this state directory."""
    try:
        yield
    finally:
        try:
            endpoint = read_endpoint(state)
        except FileNotFoundError:
            endpoint = None
        if endpoint is not None and endpoint_alive(endpoint):
            with suppress(ProcessLookupError):
                os.kill(endpoint["pid"], signal.SIGTERM)
            wait_endpoint_gone(state)
            wait_gone(endpoint)


def check_manager(executable, state):
    """The CLI starts, reuses, and replaces the detached daemon for a state dir."""
    # The manager generates and tracks its own token; deliberately provide none.
    env = {key: value for key, value in os.environ.items() if key != "LLMLANG_MCP_TOKEN"}
    ping = ["ping", "--state-dir", str(state), "--server", str(executable)]

    with managed_state(state):
        result = client_cli(*ping, env=env)
        assert result.returncode == 0, result.stderr
        first = read_endpoint(state)
        assert endpoint_alive(first), first
        if sys.platform == "darwin":
            # A live PID with a different process start time must not be adopted.
            stale = dict(first, darwin_process_start_us=first["darwin_process_start_us"] + 1)
            assert not endpoint_alive(stale), stale
            stale.pop("darwin_process_start_us")
            assert not endpoint_alive(stale), stale
        assert first["token"], first
        assert first["store"] == "memory", first
        assert first["token"] not in result.stdout + result.stderr, "The token must never be printed"
        assert json.loads(result.stdout) == {}, result.stdout

        result = client_cli(*ping, env=env)
        assert result.returncode == 0, result.stderr
        assert read_endpoint(state)["pid"] == first["pid"], "The second call must reuse the running daemon"

        os.kill(first["pid"], signal.SIGKILL)
        wait_gone(first)
        result = client_cli(*ping, env=env)
        assert result.returncode == 0, result.stderr
        second = read_endpoint(state)
        assert second["pid"] != first["pid"] and endpoint_alive(second), second
        assert json.loads(result.stdout) == {}, result.stdout

    # Older daemons publish no store field; the endpoint reader must accept
    # such a file and surface url, pid, and token unchanged.
    legacy = {"url": "http://127.0.0.1:9/mcp", "pid": os.getpid(), "token": None}
    (state / "endpoint").write_text(json.dumps(legacy))
    try:
        assert read_endpoint(state) == legacy
    finally:
        (state / "endpoint").unlink(missing_ok=True)


@contextmanager
def start_bridge(arguments, env):
    command = [sys.executable, "-B", SERVER_DIR / "mcp_client.py", "--stdio", *arguments]
    with subprocess.Popen(command, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, text=True) as bridge:
        try:
            yield bridge
            bridge.stdin.close()
            assert bridge.wait(timeout=10) == 0, bridge.stderr.read()
        finally:
            if bridge.poll() is None:
                bridge.kill()
                bridge.wait(timeout=10)


def bridge_message(bridge, message):
    bridge.stdin.write(json.dumps(message) + "\n")
    bridge.stdin.flush()
    if "id" not in message:
        return None
    with selectors.DefaultSelector() as selector:
        selector.register(bridge.stdout, selectors.EVENT_READ)
        assert selector.select(10), f"Bridge did not answer {message['method']}"
    response = bridge.stdout.readline()
    assert response, bridge.stderr.read() if bridge.poll() is not None else "Bridge closed stdout"
    return json.loads(response)


def initialize_bridge(bridge):
    handshake = bridge_message(bridge, {
        "jsonrpc": "2.0", "id": "init", "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "transport-e2e", "version": "1"}},
    })
    assert handshake["id"] == "init" and handshake["result"]["protocolVersion"] == "2025-06-18"
    bridge_message(bridge, {"jsonrpc": "2.0", "method": "notifications/initialized"})


def check_bridge_read(bridge, identifier):
    resource = "llmlang://doc/bootstrap.md"
    reply = bridge_message(bridge, {
        "jsonrpc": "2.0", "id": identifier, "method": "resources/read", "params": {"uri": resource},
    })
    assert reply["id"] == identifier and reply["result"]["contents"][0]["uri"] == resource, reply


def check_reconnect(executable, state):
    """A fixed-URL bridge re-initializes after a daemon restart."""
    env = {**os.environ, "LLMLANG_MCP_TOKEN": secrets.token_urlsafe(32)}
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    url = f"http://127.0.0.1:{port}/mcp"

    @contextmanager
    def start_daemon():
        command = [executable, "--daemon", "--listen", f"127.0.0.1:{port}", "--state-dir", state]
        with subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=subprocess.PIPE, text=True) as process:
            try:
                wait_endpoint(state, process.pid, process=process)
                yield
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait(timeout=10)

    with start_bridge(["--url", url], env) as bridge:
        with start_daemon():
            initialize_bridge(bridge)
            check_bridge_read(bridge, "first")
        # A replacement at the same URL returns HTTP 404 for the old session.
        with start_daemon():
            check_bridge_read(bridge, "second")
        # Closing the bridge also works after the daemon has gone away.


def check_managed_bridge_reconnect(executable, state):
    """A state-dir bridge follows the replacement daemon's URL and token."""
    env = {key: value for key, value in os.environ.items() if key != "LLMLANG_MCP_TOKEN"}
    with start_bridge(["--state-dir", str(state), "--server", str(executable)], env) as bridge:
        with managed_state(state):
            initialize_bridge(bridge)
            first = read_endpoint(state)
            check_bridge_read(bridge, "first")

        # Keep the old URL occupied so the replacement must publish a different URL.
        port = urlsplit(first["url"]).port
        with socket.socket() as reservation:
            reservation.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            reservation.bind(("127.0.0.1", port))
            reservation.listen()
            with daemon(executable, "--state-dir", state):
                replacement = read_endpoint(state)
                assert first["url"] != replacement["url"]
                assert first["token"] != replacement["token"]
                check_bridge_read(bridge, "second")


def check_persistent_restart(executable, state, store):
    args = ["--state-store", store, "--state-dir", state]
    with daemon(executable, *args) as (url, token), connect_http(url, token=token, timeout=5) as client:
        assert read_endpoint(state)["store"] == store
        created = client.call_tool(
            "create_package", {"name": "durable", "language_version": "0.1.0.0.0"}
        )["structuredContent"]
        workspace = created["workspace_id"]
        change = {
            "workspace_id": workspace,
            "expected_revision": created["revision"],
            "idempotency_key": "select-version",
            "operations": [{"op": "set_version", "version": "1.0.0", "expected_version": None}],
        }
        edited = client.call_tool("apply_change_set", change)["structuredContent"]
        assert edited["revision"] == created["revision"] + 1

    with daemon(executable, *args) as (url, token), connect_http(url, token=token, timeout=5) as client:
        resource = f"llmlang://workspace/{workspace}"
        read = client.request("resources/read", uri=resource)["contents"][0]
        assert read["uri"] == resource
        assert json.loads(read["text"])["version"] == "1.0.0"
        assert client.call_tool("apply_change_set", change)["structuredContent"] == edited
    assert (state / "state.json").exists() == (store == "json")
    assert (state / "state.sqlite3").exists() == (store == "sqlite")


def check_spg_webview(executable, state):
    packages = SERVER_DIR.parents[1] / "packages"
    with daemon(executable, "--state-dir", state) as (mcp_url, token):
        inspector_url = mcp_url.removesuffix("/mcp") + "/spg"

        def inspection_request(arguments, *, bearer=token, cookie=None, site=None):
            headers = {"Content-Type": "application/json"}
            if bearer is not None:
                headers["Authorization"] = f"Bearer {bearer}"
            if cookie is not None:
                headers["Cookie"] = cookie
            if site is not None:
                headers["Sec-Fetch-Site"] = site
            return Request(inspector_url + "/api", data=json.dumps(arguments).encode(),
                           headers=headers)

        def inspect(arguments, **auth):
            try:
                with urlopen(inspection_request(arguments, **auth), timeout=15) as response:
                    assert response.headers["Cache-Control"] == "no-store"
                    return response.status, json.load(response)
            except HTTPError as error:
                with error:
                    assert error.headers["Cache-Control"] == "no-store"
                    return error.code, error.read()

        with urlopen(inspector_url, timeout=5) as response:
            assert response.headers.get_content_type() == "text/html"
            assert response.headers["Content-Security-Policy"]

        assert inspect({}, bearer=None)[0] == 401
        assert inspect({}, bearer="invalid")[0] == 401
        with urlopen(inspection_request({}), timeout=5) as response:
            assert response.status == 200 and json.load(response) == {"packages": []}
            cookies = SimpleCookie(response.headers["Set-Cookie"])
        cookie, = cookies.values()
        assert cookie.value != token
        assert cookie["httponly"] and cookie["secure"] and cookie["samesite"] == "Strict"
        assert cookie["path"] == "/spg/api" and int(cookie["max-age"]) == 30 * 24 * 60 * 60
        cookie_header = f"{cookie.key}={cookie.value}"
        assert inspect({}, bearer=None, cookie=cookie_header, site="same-origin") == (200, {"packages": []})
        assert inspect({}, bearer="invalid", cookie=cookie_header)[0] == 401
        assert inspect({}, bearer=None, cookie=f"{cookie.key}=invalid")[0] == 401
        assert inspect({}, bearer=None, cookie=cookie_header, site="same-site")[0] == 401
        mcp_request = Request(mcp_url, data=b'{}',
                              headers={"Content-Type": "application/json", "Cookie": cookie_header})
        try:
            urlopen(mcp_request, timeout=5).close()
        except HTTPError as error:
            with error:
                assert error.code == 401
        else:
            raise AssertionError("MCP accepted an inspector cookie")

        with connect_http(mcp_url, token=token, timeout=15) as client:
            def call(name, arguments):
                result = client.call_tool(name, arguments)
                assert not result.get("isError"), result
                return result["structuredContent"]

            call("import_package", {"path": str(packages / "builtin")})
            imported = call("import_package", {"path": str(packages / "libm")})
            selection = {"snapshot_id": imported["snapshot_id"]}
            assert inspect({}) == (200, call("inspect_spg", {}))

            raw = call("inspect_spg", selection)
            assert inspect(selection) == (200, raw)
            raw_with_links = {**selection, "include_record_graph": True}
            view = call("inspect_spg", raw_with_links)
            assert inspect(raw_with_links) == (200, view)
            record_graph = view.pop("record_graph")
            assert view == raw
            assert inspect({**raw_with_links, "mode": "inline"})[0] == 400
            assert inspect({**raw_with_links, "table": "functions"})[0] == 400
            assert any(edge["relation"] == "Signature" for edge in record_graph["edges"])
            assert any(edge["relation"] == "Obligation" for edge in record_graph["edges"])
            interface_bindings = {
                (edge["source"]["key"], edge["target"]["key"])
                for edge in record_graph["edges"]
                if edge["source"]["table"] == "bindings" and edge["relation"] == "Interface"
            }
            assert interface_bindings == {
                (key, binding["interfaceHash"]) for key, binding in raw["tables"]["bindings"].items()
            }

            for name in ("syscalls", "darwin_io", "stdlib/0.9.42"):
                call("import_package", {"path": str(packages / name)})
            calculator = call("import_package", {
                "path": str(packages.parent / "examples" / "0003-calculator"),
            })
            snapshot = {"snapshot_id": calculator["snapshot_id"]}
            calculator_raw = call("inspect_spg", snapshot)
            assert inspect(snapshot) == (200, calculator_raw)
            graph = calculator_raw["call_graph"]
            names = {node["id"]: node["name"] for node in graph["nodes"]}
            assert {node["package"]: node["package_level"] for node in graph["nodes"]} == {
                "builtin": 0, "syscalls": 1, "stdlib": 2, "0003-calculator": 3,
            }
            edges = {(names[edge["caller"]], names[edge["callee"]]) for edge in graph["edges"]}
            assert ("0003-calculator.main", "stdlib.io.write_all") in edges
            assert ("stdlib.io.write_all", "stdlib.io.write") in edges
            assert ("stdlib.io.write", "syscalls.write") in edges
            assert "stdlib.io.read_exact" not in names.values()

            # Use the calculator to exercise a stable cross-package call.
            caller = next(edge["caller"] for edge in graph["edges"]
                          if names[edge["caller"]] == "0003-calculator.main"
                          and names[edge["callee"]] == "stdlib.io.write_all")
            inline = {**snapshot, "mode": "inline", "table": "functions", "key": caller}
            assert inspect(inline) == (200, call("inspect_spg", inline))
            assert inspect({**snapshot, "mode": "unknown"})[0] == 400
            assert inspect({**inline, "key": "missing"})[0] == 404

            workspace = call("open_workspace", snapshot)
            status, open_view = inspect({
                "workspace_id": workspace["workspace_id"], "include_record_graph": True,
            })
            assert status == 200 and open_view["call_graph"] == graph
            record_graph = open_view["record_graph"]
            external = record_graph["dependency_records"]
            assert external
            for edge in record_graph["edges"]:
                source, target = edge["source"], edge["target"]
                assert (source["key"] in open_view["tables"][source["table"]]
                        or source["key"] in external.get(source["table"], {}))
                if target["key"] not in open_view["tables"][target["table"]]:
                    dependency = external[target["table"]][target["key"]]
                    assert dependency["package"] in {"builtin", "syscalls", "darwin_io", "stdlib"}
                    assert dependency["row"]
            dependencies = external["functions"]
            assert any(names[key] == "builtin.syscall" for key in dependencies if key in names)
            for node in graph["nodes"]:
                key = node["id"]
                if node["package"] == "0003-calculator":
                    assert key in open_view["tables"]["functions"]
                else:
                    assert dependencies[key]["package"] == node["package"]
                    assert dependencies[key]["row"]["implHash"] == key


def check_store_options(executable, root):
    def run(*args, store=None):
        env = os.environ.copy()
        env.pop("LLMLANG_STATE_STORE", None)
        if store is not None:
            env["LLMLANG_STATE_STORE"] = store
        return subprocess.run([executable, "--daemon", "--listen", "127.0.0.1:0", *args],
                              stdin=subprocess.DEVNULL, env=env,
                              capture_output=True, text=True, timeout=5)

    for store in ("json", "sqlite"):
        missing_path = run("--state-store", store)
        assert missing_path.returncode == 2 and "--state-dir" in missing_path.stderr, missing_path

    invalid_store = run(store="unknown")
    assert invalid_store.returncode == 2 and "state store must be" in invalid_store.stderr, invalid_store
    env = {**os.environ, "LLMLANG_STATE_STORE": "sqlite"}
    env_selected = root / "env-store"
    with daemon(executable, "--state-dir", env_selected, env=env) as (url, token):
        with connect_http(url, token=token, timeout=5) as client:
            assert client.request("ping") == {}
    assert (env_selected / "state.sqlite3").read_bytes().startswith(b"SQLite format 3\0")
    with daemon(executable, "--state-store", "memory", env=env) as (url, token):
        with connect_http(url, token=token, timeout=5) as client:
            assert client.request("ping") == {}

    for created, selected in (("json", "sqlite"), ("sqlite", "json")):
        mismatch = run("--state-store", selected, "--state-dir", root / created)
        assert mismatch.returncode == 1 and "different state store" in mismatch.stderr, mismatch


if __name__ == "__main__":
    os.environ.pop("LLMLANG_STATE_STORE", None)
    executable = Path(sys.argv[1]).resolve()
    with daemon(executable) as (url, token), connect_http(url, token=token, timeout=5) as client:
        assert client.request("ping") == {}
    with tempfile.TemporaryDirectory(prefix="llmlang-mcp-transports-") as directory:
        root = Path(directory)
        exercise(executable, root / "memory")
        for store in ("json", "sqlite"):
            check_persistent_restart(executable, root / store, store)
        check_spg_webview(executable, root / "spg")
        check_store_options(executable, root)
        check_manager(executable, root / "manager-state")
        check_reconnect(executable, root / "reconnect-state")
        check_managed_bridge_reconnect(executable, root / "managed-bridge-state")
    print("MCP HTTP daemon, client bridge, state-dir manager, and SPG webview checks passed")

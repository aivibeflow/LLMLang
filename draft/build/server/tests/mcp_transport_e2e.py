"""Exercise the HTTP daemon and the client-side stdio bridge."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from urllib.error import HTTPError
from urllib.request import Request, urlopen

SERVER_DIR = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SERVER_DIR))

from mcp_client import RpcError, connect_http
from mcp_test_daemon import daemon


def exercise(executable, state):
    state_args = ["--state-dir", state]
    with daemon(executable, *state_args) as (url, token):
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


def check_persistent_restart(executable, state, store):
    args = ["--state-store", store, "--state-dir", state]
    with daemon(executable, *args) as (url, token), connect_http(url, token=token, timeout=5) as client:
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
        check_store_options(executable, root)
    print("MCP HTTP daemon and client bridge checks passed")

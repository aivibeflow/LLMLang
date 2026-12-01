"""Exercise the HTTP daemon, the stdio bridge, and the compatibility process."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import secrets
import selectors
import subprocess
import sys
import tempfile
from urllib.error import HTTPError
from urllib.request import Request, urlopen

SERVER_DIR = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SERVER_DIR))

from mcp_client import RpcError, connect, connect_http


@contextmanager
def daemon(executable, state, env):
    command = [executable, "--daemon", "--listen", "127.0.0.1:0", "--state-dir", state]
    with subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as process:
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(process.stderr, selectors.EVENT_READ)
                assert selector.select(10), "Daemon did not report readiness"
                startup = process.stderr.readline().strip()
            prefix = "llmlang-server: listening on "
            assert startup.startswith(prefix), startup
            yield startup.removeprefix(prefix)
        finally:
            process.terminate()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                raise
        assert process.returncode == 0, process.stderr.read()
        assert process.stdout.read() == ""


def exercise(executable, state):
    token = secrets.token_urlsafe(32)
    env = {**os.environ, "LLMLANG_MCP_TOKEN": token}
    headers = {
        "Authorization": f"Bearer {token}",
        "Accept": "application/json, text/event-stream",
        "Content-Type": "application/json",
    }

    with daemon(executable, state, env) as url:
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

    for mode in ([], ["--stdio"]):
        with connect([executable, *mode, "--state-dir", state], timeout=5) as client:
            assert client.request("resources/read", uri=resource)["contents"][0]["uri"] == resource


def check_stdio_server_messages():
    # Emit a notification and a server request before completing initialize.
    script = """
import json

def send(message):
    print(json.dumps({"jsonrpc": "2.0", **message}), flush=True)

initialize = json.loads(input())
send({"method": "notifications/message"})
send({"id": "server-ping", "method": "ping"})
assert json.loads(input()) == {"jsonrpc": "2.0", "id": "server-ping", "result": {}}
send({"id": initialize["id"], "result": {"protocolVersion": "2025-11-25"}})
assert json.loads(input())["method"] == "notifications/initialized"
request = json.loads(input())
send({"id": request["id"], "result": {"method": request["method"]}})
"""
    with connect([sys.executable, "-c", script], timeout=5) as client:
        assert client.request("tools/list") == {"method": "tools/list"}


if __name__ == "__main__":
    check_stdio_server_messages()
    with tempfile.TemporaryDirectory(prefix="llmlang-mcp-transports-") as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory) / "state")
    print("MCP HTTP daemon and stdio compatibility checks passed")

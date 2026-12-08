"""Exercise the HTTP daemon and the client-side stdio bridge."""

import json
import os
from http.cookies import SimpleCookie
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
            external = record_graph["dependency_records"]
            assert external
            for edge in record_graph["edges"]:
                source, target = edge["source"], edge["target"]
                assert (source["key"] in raw["tables"][source["table"]]
                        or source["key"] in external.get(source["table"], {}))
                if target["key"] not in raw["tables"][target["table"]]:
                    dependency = external[target["table"]][target["key"]]
                    assert dependency["package"] == "builtin" and dependency["row"]
            graph = raw["call_graph"]
            external_nodes = {node["id"] for node in graph["nodes"] if node["package"] == "builtin"}
            assert {node["package"]: node["package_level"] for node in graph["nodes"]} == {
                "builtin": 0, "libm": 1,
            }
            cross_package_call = next(edge for edge in graph["edges"] if edge["callee"] in external_nodes)

            inline = {**selection, "mode": "inline", "table": "functions",
                      "key": cross_package_call["caller"]}
            assert inspect(inline) == (200, call("inspect_spg", inline))
            assert inspect({**selection, "mode": "unknown"})[0] == 400
            assert inspect({**inline, "key": "missing"})[0] == 404

            for name in ("syscalls", "stdlib"):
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
            workspace = call("open_workspace", snapshot)
            status, open_view = inspect({
                "workspace_id": workspace["workspace_id"], "include_record_graph": True,
            })
            assert status == 200 and open_view["call_graph"] == graph
            dependencies = open_view["record_graph"]["dependency_records"]["functions"]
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
    print("MCP HTTP daemon, client bridge, and SPG webview checks passed")

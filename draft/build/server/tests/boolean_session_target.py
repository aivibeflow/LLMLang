"""Development smoke test for the live, disposable MCP server."""

from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from mcp_client import connect_http
from mcp_test_daemon import daemon


def exercise(executable):
    with tempfile.TemporaryDirectory() as state, daemon(executable, "--state-dir", state) as endpoint:
        url, token = endpoint
        with connect_http(url, token=token) as client:
            def call(action, **params):
                reply = client.call_tool("boolean_session", dict(action=action, **params))
                assert reply["isError"] is False, reply
                return reply["structuredContent"]

            tools = client.request("tools/list")["tools"]
            assert sum(t["name"] == "boolean_session" for t in tools) == 1
            workspace = client.call_tool("create_package", {"name": "diagnostic",
                                                           "language_version": "2.5.8.1.1"})
            assert not workspace["isError"], workspace
            cap = call("capabilities")
            args = dict(profile=cap["profile"], evidence=cap["evidence"], rows=8)
            prefix = [{"declare": i} for i in range(1, 4)] + [{"assert": [3]}]
            commands = prefix + ["push", {"assert": [-3]}, "pop", {"check": []}]
            pending = call("start", commands=commands, **args)
            assert pending["status"] == "pending" and pending["rows"] == 4, pending
            other = call("start", wire=pending["wire"], **args)
            assert pending["cursor"] != other["cursor"]
            assert other["commands"] == commands and other["identity"] == pending["identity"]
            assert call("cancel", cursor=other["cursor"])["status"] == "cancelled"
            assert call("resume", cursor=other["cursor"]) == {"status": "stale"}
            result = call("resume", cursor=pending["cursor"])
            assert result["status"] == "sat" and result["model"] == [False, False, True], result
            assert call("resume", cursor=pending["cursor"]) == {"status": "stale"}
            unsat = call("start", commands=prefix+[{"check": [-3]}], **args)
            proof = call("resume", cursor=unsat["cursor"])
            assert proof["status"] == "unsat" and proof["false_indices"] == [0]*4+[1]*4, proof
            assert call("start", commands=commands, **dict(args, rows=4))["status"] == "limit"
            for bad in [prefix+["pop", {"check": []}], prefix+[{"check":[-128]}],
                        prefix+[{"assert": []}, {"check": []}], prefix+[{"check": [4]}],
                        prefix+[{"check": []}]*2]:
                assert call("start", commands=bad, **args) == {"status": "unsupported"}
            for bad in ["(exit)", "(assert b0)", "(declare-const b1 Int)",
                        pending["wire"]+"\n", pending["wire"].replace("b1", "b11")]:
                assert call("start", wire=bad, **args) == {"status": "unsupported"}
            assert call("start", commands=commands, **dict(args, evidence="trusted")) == {
                "status": "unsupported"}
            held = [call("start", commands=commands, **args)["cursor"] for _ in range(8)]
            assert call("start", commands=commands, **args) == {"status": "limit"}
            for cursor in held:
                assert call("cancel", cursor=cursor)["status"] == "cancelled"
            bad = client.call_tool("boolean_session", {"action":"capabilities", "extra":True})
            assert bad["isError"]
            check = client.call_tool("inspect_workspace", {
                "workspace_id":workspace["structuredContent"]["workspace_id"]})
            assert check["structuredContent"] == workspace["structuredContent"]
            assert client.request("ping") == {}
    print("Live Boolean session development checks passed")


if __name__ == "__main__":
    exercise(sys.argv[1])

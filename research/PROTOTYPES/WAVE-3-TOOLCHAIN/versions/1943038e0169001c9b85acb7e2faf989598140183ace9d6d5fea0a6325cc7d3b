"""Live development checks against native stdlib body obligations."""

import base64
from dataclasses import replace
import json
from pathlib import Path
import sys
import tempfile

from required_boolean_replay_target import PACKAGES, pins
from boolean_evidence import PROFILE, Query, Subject, Unsupported, inspect, PROOF
from boolean_replay import verify_replay
from mcp_client import connect_http
from mcp_test_daemon import daemon

SOURCE = (PACKAGES.parents[1] / "research/formal-verification/RT-33"
          / "BOOL-WIRE-REFINEMENT-01/service.json")

# Independently transcribed structure. Preserve the original wire's whitespace.
TYPED = {
    "first": Query(("yielded",), (
        ("or", ("and", "yielded", ("not", "yielded")),
         ("and", ("not", "yielded"), ("not", ("not", "yielded")))),)),
    "zip": Query(("left_yields", "right_yields"), (
        ("or", ("not", "true"), ("not", ("=", "left_yields", "left_yields")),
         ("and", "left_yields", "right_yields", ("not", "true"))),)),
}


def main(server):
    subjects = json.loads(SOURCE.read_bytes())["subjects"]
    current = {pin["run_id"]: pin for pin in pins()}
    with tempfile.TemporaryDirectory() as state, daemon(server, "--state-dir", state) as (url, token):
        with connect_http(url, token=token, timeout=240) as client:
            def call(tool, **args):
                result = client.call_tool(tool, args)
                assert result["isError"] is False, str(result)[:600]
                return result["structuredContent"]

            for package in ("builtin", "syscalls", "darwin_io", "stdlib"):
                imported = call("import_package", path=str(PACKAGES/package))
            ws = call("open_workspace", snapshot_id=imported["snapshot_id"])
            workspace, revision = ws["workspace_id"], ws["revision"]
            for name, typed in TYPED.items():
                data = subjects[name].copy()
                wire, expected = data.pop("wire"), bytes(data.pop("payload"))
                subject = Subject(**data.pop("manifest"), **data)
                pin = current[subject.run_id]
                stream = dict(profile=PROFILE, wire=wire, rows=1 << len(typed.names))

                def refuse(query, code):
                    reply = client.call_tool("verify_workspace", dict(
                        workspace_id=workspace, expected_revision=revision,
                        required_boolean_replay=dict(pin, query=query)))
                    assert reply["isError"] is True and "structuredContent" not in reply, str(reply)[:500]
                    assert json.loads(reply["content"][0]["text"])["code"] == code, str(reply)[:500]

                refuse(None, "InvalidArguments")
                refuse(dict(stream, profile="bool-clause/v1"), "UnsupportedProfile")
                refuse(dict(stream, wire=wire+" "), "RequiredEvidenceMissing")
                refuse(dict(stream, wire=wire+"(check-sat)"), "InvalidArguments")
                refuse(dict(stream, rows=257), "BooleanReplayLimit")
                args = client, workspace, revision, subject, wire
                assert verify_replay(*args, rows=stream["rows"]-1) == {
                    "status": "refused", "code": "BooleanReplayLimit"}
                assert verify_replay(*args, cancelled=lambda: True) == {"status": "cancelled"}
                for altered, other in [(subject, TYPED["zip" if name == "first" else "first"]),
                                       (replace(subject, verification_context_hash="0"*64), typed)]:
                    try:
                        verify_replay(client, workspace, revision, altered, wire, query=other)
                    except Unsupported:
                        continue
                    raise AssertionError("accepted mismatched inputs")
                for query in (typed, None):
                    result = verify_replay(*args, query=query, rows=stream["rows"])
                    assert result["status"] == "unsat" and result["pin"] == pin, result
                    payload = base64.b64decode(result["payload"], validate=True)
                    assert payload == expected and result["rows"] == len(payload)-64
                    damaged = payload[:-1] + b"\\xff"
                    assert inspect(typed, subject, subject, PROOF, damaged, wire=wire)["status"] == "invalid"
                print(name, pin["obligation_hash"], result["key"], "typed + wire checked", flush=True)


if __name__ == "__main__":
    main(sys.argv[1])

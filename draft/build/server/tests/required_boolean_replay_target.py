"""Development checks for the live preview gate on imported stdlib."""

import base64
import json
from pathlib import Path
import sys
import tempfile

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent))
from mcp_client import connect_http
from mcp_test_daemon import daemon

PACKAGES = here.parents[2] / "packages"
FORMAT = "llmlang-bool-enumeration/v1"


def pins():
    root = PACKAGES / "stdlib"
    obligations = {item["obligationHash"]: item["callerImplHash"]
                   for item in json.loads((root/"verification_obligations.json").read_text())
                   if "callerImplHash" in item}
    for run in json.loads((root/"verification_runs.json").read_text()):
        cert = run.get("certificate", {})
        if cert.get("format") == FORMAT:
            yield dict(format=FORMAT, run_id=run["runId"], obligation_hash=run["obligationHash"],
                       implementation_hash=obligations[run["obligationHash"]],
                       query_digest=base64.b64decode(cert["payload"], validate=True)[:64].decode())


def main(server):
    first, second = pins()
    with tempfile.TemporaryDirectory() as state, daemon(server, "--state-dir", state) as endpoint:
        url, token = endpoint
        with connect_http(url, token=token, timeout=180) as client:
            def call(tool, error=None, **args):
                result = client.call_tool(tool, args)
                if error:
                    assert result["isError"] and json.loads(result["content"][0]["text"])["code"] == error, str(result)[:600]
                    return
                assert not result["isError"], str(result)[:600]
                return result["structuredContent"]

            schemas = {t["name"]: t["inputSchema"]["properties"] for t in client.request("tools/list")["tools"]}
            assert "required_boolean_replay" in schemas["verify_workspace"]
            assert "required_boolean_replay" not in schemas["commit_workspace"]
            for package in ("builtin", "syscalls", "darwin_io", "stdlib"):
                imported = call("import_package", path=str(PACKAGES/package))
            ws = call("open_workspace", snapshot_id=imported["snapshot_id"])
            args = dict(workspace_id=ws["workspace_id"], expected_revision=ws["revision"])
            call("verify_workspace", "InvalidArguments", **args, required_boolean_replay=None)
            call("verify_workspace", "UnsupportedProfile", **args,
                 required_boolean_replay=dict(first, format="solver-only"))
            call("verify_workspace", "StaleRevision", **dict(args, expected_revision=ws["revision"]+1),
                 required_boolean_replay=first)
            call("verify_workspace", "RequiredEvidenceMissing", **args,
                 required_boolean_replay=dict(first, query_digest=second["query_digest"]))
            reply = call("verify_workspace", **args, required_boolean_replay=first)
            matches = [row for row in reply["report"]["report"]["sequence_checks"]
                       if row.get("verification_run_reuse", {}).get("run_id") == first["run_id"]]
            check, = matches
            assert check["certificate_evidence"]["query_digest"] == first["query_digest"]
            assert check["verification_run_reuse"]["certificate_rechecked"]
            assert not check["solver_check"]
            assert call("verify_workspace", **args)["report"]["ok"]
    print("Live required Boolean replay development checks passed")


if __name__ == "__main__":
    main(sys.argv[1])

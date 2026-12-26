"""Development checks on real MCP authoring, preview and publication."""

from pathlib import Path
import hashlib
import json
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from mcp_client import connect_http
from mcp_test_daemon import daemon
from stdlib_io_packages import next_declarations, NEXT_BODY, NEXT_SIGNATURE


def check(executable):
    with tempfile.TemporaryDirectory() as state, daemon(executable, "--state-dir", state) as endpoint:
        url, token = endpoint
        with connect_http(url, token=token, timeout=90) as client:
            def call(tool, args, error=None):
                reply = client.call_tool(tool, args)
                if error:
                    assert reply["isError"], (tool, "unexpected success")
                    result = json.loads(reply["content"][0]["text"])
                    assert result["code"] == error, (tool, str(result)[:600])
                    return result
                assert not reply["isError"], (tool, reply["content"][0]["text"][:600])
                return reply["structuredContent"]

            def create(version, body):
                ws = call("create_package", {"name":"stdlib","language_version":"2.5.8.1.1"})
                ops = [{"op":"set_version","version":version,"expected_version":None},
                       *next_declarations(body)]
                return change(dict(workspace_id=ws["workspace_id"], expected_revision=0), ops)

            def change(scope, ops):
                r = call("apply_change_set", dict(scope, operations=ops,
                                                  idempotency_key=str(scope["expected_revision"])))
                return dict(workspace_id=r["workspace_id"], expected_revision=r["revision"]), r["identities"]

            def preview(scope):
                inv = call("verify_workspace", dict(scope, event_inventory="inspect"))["event_inventory"]
                payload = {k:v for k,v in inv.items() if k != "digest"}
                raw = json.dumps(payload, sort_keys=True, separators=(",", ":")).encode()
                assert inv["digest"] == hashlib.sha256(raw).hexdigest()
                assert all(x["evidence"] == {"false_indices":[0,0]} for x in inv["items"])
                return inv

            scope, ids = create("dev", NEXT_BODY)
            call("verify_workspace", dict(scope, event_inventory=None), "InvalidArguments")
            initial = preview(scope)
            assert len(initial["items"]) == 2
            call("commit_workspace", dict(scope, event_inventory="inspect"), "InvalidArguments")
            call("commit_workspace", dict(scope, event_inventory="0"*64), "StaleEvidence")
            edits = [{"op":"put_function","id":"extra","signature":NEXT_SIGNATURE,
                      "provided_contract":ids["next_contract"],
                      "canonical_body":NEXT_BODY.replace("item", "other")}]
            changed, _ = change(scope, edits)
            call("commit_workspace", dict(scope, event_inventory=initial["digest"]), "StaleRevision")
            call("commit_workspace", dict(changed, event_inventory=initial["digest"]), "StaleEvidence")
            current = preview(changed)
            assert len(current["items"]) == 3
            assert current["digest"] != initial["digest"] and current["source"] != initial["source"]
            assert len({item["query_digest"] for item in current["items"]}) == 1
            inspected = call("inspect_spg", {"workspace_id": changed["workspace_id"]})
            rule, = inspected["tables"]["contract_rules"].values()
            assert rule["predicate"]["expression"] == current["items"][0]["predicate"]
            assert current["manifest"] == inspected["manifest"]
            committed = call("commit_workspace", dict(changed, event_inventory=current["digest"]))
            assert committed["event_inventory"] == current
            package = Path(committed["package_path"])
            assert json.loads((package/"package.json").read_text())["snapshot_id"] == committed["snapshot_id"]
            for table in ("functions", "interfaces", "contract_rules", "bindings"):
                projected = list(inspected["tables"][table].values())
                published = json.loads((package/(table+".json")).read_text())
                assert all(r in published for r in projected) and len(published) == len(projected), table
            broken, _ = create("bad", NEXT_BODY.replace("Some(item)", "None"))
            failure = call("verify_workspace", dict(broken, event_inventory="inspect"), "EventCounterexample")
            negative = failure["verification"]["event_inventory"]
            assert all(x["evidence"] == {"model":{"yielded":True}} for x in negative["items"])
            call("commit_workspace", dict(broken, event_inventory=negative["digest"]), "EventCounterexample")
            assert not Path(state, "packages", "stdlib", "bad").exists()
            mixed, _ = create("mixed", NEXT_BODY)
            mixed, _ = change(mixed, [{"op":"put_contract", "id":"scalar",
                                       "rules":[{"kind":"ensures","predicate":"result == 0"}]},
                                      {"op":"put_function", "id":"unrelated",
                                      "provided_contract":{"local":"scalar"},
                                      "signature":"() -> I32", "canonical_body":"{ return 0i32; }"}])
            call("verify_workspace", dict(mixed, event_inventory="inspect"), "UnsupportedProfile")
            call("commit_workspace", dict(mixed, event_inventory=current["digest"]), "UnsupportedProfile")
            plain, _ = create("plain", NEXT_BODY)
            assert "event_inventory" not in call("verify_workspace", plain)
            assert "event_inventory" not in call("commit_workspace", plain)
    print("Live event inventory development checks passed")


if __name__ == "__main__":
    check(sys.argv[1])

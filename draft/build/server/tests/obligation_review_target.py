"""Development MCP integration tests for exact reviewed commits."""
import json
from pathlib import Path
import sys
import tempfile

import mcp_e2e as m
from stdlib_io_packages import FIRST_BYTE, first_byte_declarations


def candidate(client, name, body):
    w = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    ops = [{"op": "set_version", "version": "1", "expected_version": None},
           *first_byte_declarations(name, body)]
    return m.scope(client.call("apply_change_set", m.apply_request(w["workspace_id"], 0, name, ops)))


def refuse(client, args, pin):
    failure = client.call("commit_workspace", args | {"required_obligations": pin}, succeeds=False)
    assert failure["code"] == "ObligationReviewFailed", failure


def test(exe, root):
    with m.server(exe, root, state_store="json") as client:
        args = candidate(client, "rank_dev", FIRST_BYTE)
        ordinary = client.call("verify_workspace", args)
        assert "obligation_review" not in ordinary
        refuse(client, args, None)
        first = client.call("verify_workspace", args | {"review_obligations": "remaining"})
        assert first["obligation_review"]["verified"]
        second = client.call("verify_workspace", args | {"review_obligations": "double_remaining"})
        review = second["obligation_review"]
        assert review["verified"]
        assert [a["role"] for a, b in zip(first["obligation_review"]["goals"], review["goals"])
                if a != b] == ["rank_domain", "rank_decrease"]
        pin = second["required_obligations"]
        refuse(client, args, first["required_obligations"])
        refuse(client, args, pin | {"ids": pin["ids"][:-1]})
        refuse(client, args, pin | {"ids": pin["ids"] * 2})
        refuse(client, args, pin | {"ids": pin["ids"][::-1]})
    m.stop_suite_daemon(root)
    path = root / "state.json"
    data = json.loads(path.read_bytes())
    workspace = data["workspaces"][args["workspace_id"]]
    stored = workspace["reports"][str(args["expected_revision"])]
    assert stored["obligation_review"]["goals"].pop(-2)["role"] == "rank_decrease"
    path.write_text(json.dumps(data))
    with m.server(exe, root, state_store="json") as client:
        refuse(client, args, pin)
        preview = client.call("verify_workspace", args | {"review_obligations": "remaining"})
        committed = client.call("commit_workspace", args | {"required_obligations": preview["required_obligations"]})
        assert committed["obligation_review"] == preview["obligation_review"]
        for name, body, sat in [
            ("stuck_dev", FIRST_BYTE.replace("index + 1", "index + 0"), {"preservation", "progress", "rank_decrease"}),
            ("wrong_dev", FIRST_BYTE.replace("Some(index)", "Some(index + 1)"), {"body"}),
        ]:
            bad = candidate(client, name, body)
            result = client.call("verify_workspace", bad | {"review_obligations": "remaining"})
            checks = result["obligation_review"]["goals"]
            assert {r["role"] for r in checks if r["status"] == "SAT"} == sat
            refuse(client, bad, result["required_obligations"])
            assert client.call("commit_workspace", bad, succeeds=False)["code"] == "VerificationFailed"


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        try:
            test(Path(sys.argv[1]).resolve(), Path(directory) / "catalog")
        finally:
            m.shutdown_suite_daemons()

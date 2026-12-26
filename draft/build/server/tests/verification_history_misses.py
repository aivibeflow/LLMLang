"""Trace one exact sequence obligation across admission boundaries via HTTP MCP."""
import argparse
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from byte_prefix_target import APPEND_BYTE_SIGNATURE, BODY, author
from mcp_e2e import read_object, scope, server, shutdown_suite_daemons
from package_certificates_target import body_check


def exercise(binary, root, baseline):
    journal = root / "journal.jsonl"
    rules = [{"kind": "ensures", "predicate": "append_initialized_byte(dst, prefix, byte)"}]
    observed = {}
    admitted = []

    def verify(client, args, phase, expected):
        reply = client.call("verify_workspace", args)
        stats = reply["cache_stats"]
        check = body_check(reply)
        assert reply["report"]["ok"]
        assert check["solver_check"] == (phase in {"cold", "import"})
        assert stats["verification_runs"]["lookups"] == {
            "hits": int(phase == "warm"), "misses": int(phase != "warm")}
        row = json.loads(journal.read_text().splitlines()[-1])
        assert row["operation"] == "verify_workspace" and row["cache_stats"] == stats
        if not baseline:
            assert row["history_misses"] == dict(zip(
                ("no_candidate", "unadmitted_candidate", "secondary_hits"), expected)), row
        if phase == "warm":
            admitted.append(check["verification_run_reuse"]["obligation_hash"])
        assert stats["direct_z3_checks_started"] == int(check["solver_check"])
        # The report also persists an aggregate body obligation. Use the
        # warm marker to select the exact rule obligation across all phases.
        prefix = f"llmlang://workspace/{args['workspace_id']}/object/"
        for run_id in reply["run_ids"]:
            run = read_object(client, prefix + "verification_runs/" + run_id)["row"]
            obligation = read_object(client, prefix + "verification_obligations/" + run["obligation_hash"])["row"]
            if obligation["kind"] == "body_conformance":
                assert obligation["caller_impl_hash"] == check["implementation_hash"]
                identity = (run["obligation_hash"], obligation["verification_context_hash"],
                            check["history_query_digest"], run["toolchain_digest"])
                observed.setdefault(run["obligation_hash"], {})[phase] = identity

    with patch.dict(os.environ, LLMLANG_CI_CACHE_JOURNAL=str(journal)):
        with server(binary, root / "owner") as c:
            args = author(c, "miss_probe", "1", APPEND_BYTE_SIGNATURE, BODY, rules)
            verify(c, args, "cold", (1, 0, 0))
            verify(c, args, "warm", (0, 0, 0))
            other = author(c, "miss_probe", "1", APPEND_BYTE_SIGNATURE, BODY, rules)
            verify(c, other, "receipt", (1, 0, 1))
            package = c.call("commit_workspace", args)
            assert package["cache_stats"]["verification_runs"]["local_rows"] == 1
        with server(binary, root / "consumer") as c:
            imported = c.call("import_package", {"path": package["package_path"]})
            assert imported["verification_status"] == "unchecked"
            workspace = c.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
            verify(c, scope(workspace), "import", (0, 1, 0))
    key, = admitted
    rows = observed[key]
    assert set(rows) == {"cold", "warm", "receipt", "import"} and len(set(rows.values())) == 1, rows
    print("obligation, context, query, toolchain", *rows["warm"])
    assert len(journal.read_text().splitlines()) == 5
    return rows["warm"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--baseline", action="store_true", help="accept journals predating miss detail")
    options = parser.parse_args()
    with TemporaryDirectory() as tmp:
        try:
            exercise(options.server.resolve(), Path(tmp), options.baseline)
        finally:
            shutdown_suite_daemons()

"""Recheck the shipped stdlib certificates against the live package and queries."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, published_verification_runs, scope, server, shutdown_suite_daemons


def test(executable, directory):
    packages = DRAFT / "packages"
    archived = {
        (obligation["callerImplHash"], run["certificate"]["payload"])
        for run, obligation in published_verification_runs(packages / "stdlib")
        if run.get("certificate", {}).get("format") == "llmlang-bool-enumeration/v1"
    }
    assert len(archived) >= 2, archived
    with server(executable, directory) as client:
        for name in ("builtin", "syscalls", "stdlib"):
            latest = client.call("import_package", {"path": str(packages / name)})
        workspace = client.call("open_workspace", {"snapshot_id": latest["snapshot_id"]})
        for source in ("generated", "replayed"):
            result = client.call("verify_workspace", scope(workspace))["report"]
            assert result["ok"], result["report"]["status"]
            matched = {
                (check["implementation_hash"], check["checked_certificate"]["payload"])
                for check in result["report"]["sequence_checks"]
                if check["status"] == "VERIFIED"
                and check.get("certificate_evidence", {}).get("source") == source
                and check.get("checked_certificate", {}).get("format") == "llmlang-bool-enumeration/v1"
            }
            assert archived <= matched, (archived, matched)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        try:
            test(args.server.resolve(), Path(directory))
        finally:
            shutdown_suite_daemons()

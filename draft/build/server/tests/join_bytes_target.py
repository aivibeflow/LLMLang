"""Verify byte copying and joining, including publication refusal."""

import argparse
from pathlib import Path
import tempfile

from libc_fixtures import publish_package
from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons
from run_timing import run, scenario
from stdlib_io_packages import COPY_BYTES_BODY, JOIN_BYTES_BODY, copy_bytes_declarations, join_bytes_declarations


BUILTIN = Path(__file__).resolve().parents[3] / "packages" / "builtin"


def check_byte_join(client, stdlib=None):
    builtin = client.call("import_package", {"path": str(BUILTIN)})
    if stdlib is None:
        stdlib = publish_package(client.call, "stdlib", {"builtin": builtin}, [
            *copy_bytes_declarations(), *join_bytes_declarations(),
        ])
    workspace = client.call("open_workspace", {"snapshot_id": stdlib["snapshot_id"]})
    report = client.call("verify_workspace", scope(workspace))["report"]
    assert report["ok"], report
    for predicate in ("appends_bytes_within_capacity", "joins_byte_sequences"):
        checks = [row for row in report["report"]["sequence_checks"]
                  if row["predicate"].startswith(predicate + "(")]
        assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in checks}, checks
        assert all(row["status"] == "VERIFIED" for row in checks), checks
    for version, predicate, declarations in (
        ("wrong-byte", "appends_bytes_within_capacity", [
            *copy_bytes_declarations(COPY_BYTES_BODY.replace("output, *byte", "output, 0u8")),
        ]),
        ("wrong-separator", "joins_byte_sequences", [
            *copy_bytes_declarations(),
            *join_bytes_declarations(JOIN_BYTES_BODY.replace("&mut output, separator", "&mut output, 0u8")),
        ]),
    ):
        mutant = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        updates = client.call("apply_change_set", apply_request(mutant["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": None},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            *declarations,
        ]))
        failure = client.call("commit_workspace", scope(updates), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        checks = [check for check in failure["verification"]["report"]["report"]["sequence_checks"]
                  if check["predicate"].startswith(predicate + "(")]
        assert checks and all(check["reason"] == "a verification condition has a countermodel"
                              for check in checks), checks


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    arguments = parser.parse_args()
    with tempfile.TemporaryDirectory() as work, run("byte-join-verification"):
        directory = Path(work)
        try:
            with server(arguments.server.resolve(), directory / "state") as client:
                scenario(check_byte_join, client)
        finally:
            shutdown_suite_daemons()

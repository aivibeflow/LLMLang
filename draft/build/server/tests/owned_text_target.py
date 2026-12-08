"""Exercise ordinary text ownership and UTF-8 append through package imports."""

import argparse
from pathlib import Path
import tempfile

from libc_fixtures import publish_package
from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons
from run_timing import run, scenario
from decimal_package import stdlib_decimal_declarations
from stdlib_io_packages import APPEND_TEXT_BODY, OWN_TEXT_BODY, PUSH_CHAR_BODY, copy_bytes_declarations, text_declarations


def check_owned_text(client, stdlib=None):
    builtin_path = Path(__file__).resolve().parents[3] / "packages" / "builtin"
    builtin = client.call("import_package", {"path": str(builtin_path)})
    if stdlib is None:
        stdlib = publish_package(client.call, "stdlib", {"builtin": builtin}, [
            *copy_bytes_declarations(), *text_declarations(), *stdlib_decimal_declarations(),
        ])
    workspace = client.call("open_workspace", {"snapshot_id": stdlib["snapshot_id"]})
    report = client.call("verify_workspace", scope(workspace))["report"]
    assert report["ok"], report
    for predicate in ("owns_utf8_copy", "appends_utf8", "appends_utf8_scalar"):
        checks = [row for row in report["report"]["sequence_checks"]
                  if row["predicate"].startswith(predicate + "(")]
        assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in checks}, checks
        assert all(row["status"] == "VERIFIED" for row in checks), checks
    for name, predicate, overrides in (
        ("empty-copy", "owns_utf8_copy", {"owned": OWN_TEXT_BODY.replace("text::bytes(value)", 'text::bytes("")')}),
        ("empty-append", "appends_utf8", {"appended": APPEND_TEXT_BODY.replace("text::bytes(other)", 'text::bytes("")')}),
        ("wrong-scalar", "appends_utf8_scalar", {"pushed": PUSH_CHAR_BODY.replace(
            "text::encode_scalar(other", "text::encode_scalar('a'")}),
    ):
        mutant = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        updates = client.call("apply_change_set", apply_request(mutant["workspace_id"], 0, name, [
            {"op": "set_version", "version": name, "expected_version": None},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            *copy_bytes_declarations(), *text_declarations(**overrides),
        ]))
        result = client.call("commit_workspace", scope(updates), succeeds=False)
        assert result["code"] == "VerificationFailed", result
        checks = [check for check in result["verification"]["report"]["report"]["sequence_checks"]
                  if check["predicate"].startswith(predicate + "(")]
        assert checks and all(check["reason"] == "a verification condition has a countermodel"
                              for check in checks), checks


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    arguments = parser.parse_args()
    with tempfile.TemporaryDirectory() as work, run("owned-text-verification"):
        root = Path(work)
        try:
            with server(arguments.server.resolve(), root / "state") as client:
                scenario(check_owned_text, client)
        finally:
            shutdown_suite_daemons()

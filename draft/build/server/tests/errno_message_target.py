"""Verify the shipped errno diagnostic and reject framing mutations."""

import argparse
import json
from pathlib import Path
import tempfile

from libc_errno_message import ERRNO_MESSAGE_BODY, ERRNO_MESSAGE_CONTRACT, errno_message_declarations
from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons
from run_timing import run, scenario


DRAFT = Path(__file__).resolve().parents[3]


def selected_providers(package, names):
    interfaces = {row["name"]: row["interfaceHash"]
                  for row in json.loads((package / "interfaces.json").read_text())}
    bindings = json.loads((package / "bindings.json").read_text())
    providers = {}
    for name in names:
        implementation, = (row["implHash"] for row in bindings if row["interfaceHash"] == interfaces[name])
        providers[name] = implementation
    return providers


def check_errno_message(client):
    packages = {}
    for name in ("builtin", "syscalls", "darwin_io"):
        packages[name] = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
    stdlib = DRAFT / "packages/stdlib/0.9.42"
    packages["stdlib"] = client.call("import_package", {"path": str(stdlib)})
    libc = client.call("import_package", {"path": str(DRAFT / "packages/libc")})
    formatter = selected_providers(DRAFT / "packages/libc", ("libc.errno_message",))["libc.errno_message"]
    interfaces = {
        "magnitude": "stdlib.unsigned_abs", "digits": "stdlib.decimal_digits",
        "trim": "stdlib.write_decimal_digits", "append": "stdlib.append_bytes",
    }
    providers = selected_providers(stdlib, interfaces.values())
    workspace = client.call("open_workspace", {"snapshot_id": libc["snapshot_id"]})
    report = client.call("verify_workspace", scope(workspace))["report"]
    assert report["ok"], report
    checks = [row for row in report["report"]["sequence_checks"]
              if row["predicate"] == ERRNO_MESSAGE_CONTRACT and row["implementation_hash"] == formatter]
    assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in checks}, checks
    for row in checks:
        assert row["status"] == "VERIFIED", row
        actual = row["framing_providers"]
        assert actual["magnitude"] == providers[interfaces["magnitude"]], row
        assert all(actual[role]["implementation_hash"] == providers[interfaces[role]]
                   for role in ("digits", "trim", "append")), row

    reject_incorrect_framing(client, packages["builtin"], packages["stdlib"])


def reject_incorrect_framing(client, builtin, stdlib):
    candidates = (
        ("wrong-sign", ERRNO_MESSAGE_BODY.replace("errno < 0", "errno <= 0")),
        ("wrong-suffix", ERRNO_MESSAGE_BODY.replace(r'b"))\n"', r'b")\n"')),
        ("short-capacity", ERRNO_MESSAGE_BODY.replace(" + slice::len(suffix)", "")),
    )
    for version, body in candidates:
        workspace = client.call("create_package", {"name": "libc", "language_version": "2.5.8.1.1"})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, version, [
            {"op": "set_version", "version": f"errno-{version}", "expected_version": None},
            *({"op": "pin_dependency", "name": name, "version": pin["version"], "expected_version": None}
              for name, pin in (("builtin", builtin), ("stdlib", stdlib))),
            *errno_message_declarations(body),
        ]))
        failure = client.call("commit_workspace", scope(edited), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        report = failure["verification"]["report"]["report"]
        rows = [row for row in report["sequence_checks"] if row["predicate"] == ERRNO_MESSAGE_CONTRACT]
        assert any(row["kind"] == "body_conformance" and
                   row.get("reason") == "a verification condition has a countermodel" for row in rows), rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work, run("errno-message-proof"):
        root = Path(work)
        try:
            with server(args.server.resolve(), root / "state") as client:
                scenario(check_errno_message, client)
        finally:
            shutdown_suite_daemons()

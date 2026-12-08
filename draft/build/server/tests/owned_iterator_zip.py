"""Verify an ordinary zip provider and build a typed package call."""

import argparse
from pathlib import Path
import tempfile

from libc_fixtures import export, publish_package
from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons
from run_timing import scenario
from stdlib_io_packages import ZIP_BODY, iter_declarations, next_declarations, zip_declarations


def check_zip(client):
    def author(label, body):
        workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        return scope(client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], label, [
                {"op": "set_version", "version": label, "expected_version": None},
                *next_declarations(),
                *iter_declarations(),
                *zip_declarations(body),
            ],
        )))

    correct = author("zip-ordered", ZIP_BODY)
    report = client.call("verify_workspace", correct)["report"]
    checks = [check for check in report["report"]["sequence_checks"]
              if check["predicate"] == "pairs_in_order(left, right)"]
    assert report["ok"] and len(checks) == 2, report
    assert all(check["status"] == "VERIFIED" for check in checks), checks
    stdlib = client.call("commit_workspace", correct)

    for label, body in (
        ("zip-wrong-order", ZIP_BODY.replace("&mut left", "&mut input")
         .replace("&mut right", "&mut left").replace("&mut input", "&mut right")),
        ("zip-missing-pair", ZIP_BODY.replace("Some((a, b))", "None")),
    ):
        failure = client.call("commit_workspace", author(label, body), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        checks = [check for check in failure["verification"]["report"]["report"]["sequence_checks"]
                  if check["predicate"] == "pairs_in_order(left, right)"]
        assert checks and all(check["reason"] == "a verification condition has a countermodel" for check in checks), checks

    # Instantiate the two element types independently across the package boundary.
    program = publish_package(client.call, "zipconsumer", {"stdlib": stdlib}, export(
        "zipconsumer.main", "() -> ExitStatus", """{
    let left = [1u8, 2u8];
    let right = [3u16];
    let mut pairs = stdlib::zip(stdlib::iter(left), right);
    if let Some((borrowed, owned)) = stdlib::next(pairs) {
        let _types: (&U8, U16) = (borrowed, owned);
    }
    0
}""",
    ))
    client.call("build_package", {"snapshot_id": program["snapshot_id"], "target": "linux-x86_64"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as state:
        try:
            with server(args.server.resolve(), state) as client:
                scenario(check_zip, client)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()

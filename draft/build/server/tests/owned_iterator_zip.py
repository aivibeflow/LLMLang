"""Verify an ordinary zip provider and execute it through a fresh package call."""

import argparse
from pathlib import Path
import subprocess
import tempfile

from libc_fixtures import export, publish_package
from mcp_e2e import apply_request, scope, server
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

    program = publish_package(client.call, "zipconsumer", {"stdlib": stdlib}, export(
        "zipconsumer.main", "() -> ExitStatus", """{
    let a = [1u8, 2u8];
    let b = [3u16];
    let mut pairs = stdlib::zip(stdlib::iter(a), b);
    if stdlib::next(pairs) != Some((&1u8, 3u16)) { return 1; }
    if stdlib::next(pairs) != None || stdlib::next(pairs) != None { return 2; }

    let mut left_pulls: U32 = 0;
    let mut right_pulls: U32 = 0;
    {
        let left = iterator::from_fn(|| {
            left_pulls = left_pulls + 1;
            if left_pulls <= 3 { Some(left_pulls) } else { None }
        });
        let right = iterator::from_fn(|| {
            right_pulls = right_pulls + 1;
            if right_pulls == 2 { None } else { Some(right_pulls + 10) }
        });
        let mut pairs = stdlib::zip(left, right);
        if stdlib::next(pairs) != Some((1u32, 11u32)) { return 3; }
        if stdlib::next(pairs) != None { return 4; }
        if stdlib::next(pairs) != Some((3u32, 13u32)) { return 5; }
        if stdlib::next(pairs) != None { return 6; }
    }
    if left_pulls == 4 && right_pulls == 3 { 0 } else { 7 }
}""",
    ))
    output = client.call("build_package", {
        "snapshot_id": program["snapshot_id"], "target": "linux-x86_64",
    })
    result = subprocess.run([output["artifact"]], capture_output=True, timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, b"", b""), result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as state, server(args.server.resolve(), state) as client:
        scenario(check_zip, client)


if __name__ == "__main__":
    main()

"""Verify an ordinary filter provider and exercise its observable pull order."""

import argparse
from pathlib import Path
import subprocess
import tempfile

from mcp_e2e import apply_request, scope, server
from libc_fixtures import export, publish_package
from run_timing import scenario, step
from stdlib_io_packages import FILTER_BODY, filter_declarations, iter_declarations, next_declarations


PREDICATE = "filters_in_order(value, predicate)"


def check_filter(client, executable, root):
    def author(label, body):
        workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        return scope(client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], label, [
                {"op": "set_version", "version": label, "expected_version": None},
                *next_declarations(),
                *iter_declarations(),
                *filter_declarations(body),
            ],
        )))

    correct = author("filter-ordered", FILTER_BODY)
    report = client.call("verify_workspace", correct)["report"]
    checks = [check for check in report["report"]["sequence_checks"] if check["predicate"] == PREDICATE]
    assert report["ok"] and len(checks) == 2, report
    assert all(check["status"] == "VERIFIED" for check in checks), checks
    stdlib = client.call("commit_workspace", correct)

    for label, body in (
        ("filter-inverts-match", FILTER_BODY.replace("if predicate", "if !predicate")),
        ("filter-drops-match", FILTER_BODY.replace("Some(item)", "None")),
        ("filter-calls-twice", FILTER_BODY.replace(
            "return Some(item);", "if predicate(&item) { return Some(item); }",
        )),
        ("filter-skips-predicate", FILTER_BODY.replace("predicate(&item)", "true")),
    ):
        rejected = client.call("commit_workspace", author(label, body), succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        checks = [check for check in rejected["verification"]["report"]["report"]["sequence_checks"]
                  if check["predicate"] == PREDICATE]
        assert len(checks) == 2, checks
        assert all(check["reason"] == "a verification condition has a countermodel"
                   for check in checks), checks

    with server(executable, root / "consumer") as fresh:
        loaded = fresh.call("import_package", {"path": stdlib["package_path"]})
        assert loaded["snapshot_id"] == stdlib["snapshot_id"], loaded
        assert loaded["verification_status"] == "unchecked", loaded
        check_consumer(fresh, loaded)


def check_consumer(client, stdlib):
    program = publish_package(client.call, "filterconsumer", {"stdlib": stdlib}, export(
        "filterconsumer.main", "() -> ExitStatus", """{
    let mut pulls: U32 = 0;
    let mut calls: Usize = 0;
    let mut observed = [0u32; 4];
    {
        let unused = stdlib::filter(
            iterator::from_fn(|| { pulls = pulls + 1; Some(0u32) }),
            |_| { calls = calls + 1; true }
        );
    }
    if pulls != 0 || calls != 0 { return 1; }
    {
        let input = iterator::from_fn(|| {
            pulls = pulls + 1;
            if pulls == 3 || pulls == 6 { None } else { Some(pulls) }
        });
        let mut selected = stdlib::filter(input, |item| {
            observed[calls] = *item;
            calls = calls + 1;
            *item % 2 == 0
        });
        if stdlib::next(selected) != Some(2u32) { return 2; }
        if stdlib::next(selected) != None { return 3; }
        if stdlib::next(selected) != Some(4u32) { return 4; }
        if stdlib::next(selected) != None { return 5; }
    }
    if pulls != 6 || calls != 4 || observed != [1u32, 2u32, 4u32, 5u32] { return 6; }

    let values = [5u8, 2u8, 4u8, 9u8];
    let mut borrowed = stdlib::filter(stdlib::iter(values), |item| **item % 2 == 0);
    if stdlib::next(borrowed) != Some(&2u8) || stdlib::next(borrowed) != Some(&4u8) { return 7; }
    if stdlib::next(borrowed) != None { return 8; }

    let mut index: U8 = 0;
    let pairs = iterator::from_fn(move || {
        index = index + 1;
        if index <= 2 { Some((index, index + 10)) } else { None }
    });
    let mut selected_pairs = stdlib::filter(pairs, |pair| pair.0 == 2);
    if stdlib::next(selected_pairs) != Some((2u8, 12u8)) { return 9; }
    if stdlib::next(selected_pairs) != None { return 10; }
    0
}""",
    ))
    output = client.call("build_package", {
        "snapshot_id": program["snapshot_id"], "target": "linux-x86_64",
    })
    with step("process", "filter observer trace"):
        result = subprocess.run([output["artifact"]], capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (0, b"", b""), result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    executable = args.server.resolve()
    with tempfile.TemporaryDirectory() as state:
        root = Path(state)
        with server(executable, root / "author") as client:
            scenario(check_filter, client, executable, root)


if __name__ == "__main__":
    main()

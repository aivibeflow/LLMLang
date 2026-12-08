"""Verify an ordinary filter provider and build a fresh package call."""

import argparse
from pathlib import Path
import tempfile

from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons
from libc_fixtures import export, publish_package
from run_timing import scenario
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

    # The consumer block shares the run's state directory: importing the
    # just-committed stdlib again is idempotent there, and the import result
    # always reports "unchecked" by contract, so no proof-free catalog is
    # needed.
    with server(executable, root) as fresh:
        loaded = fresh.call("import_package", {"path": stdlib["package_path"]})
        assert loaded["snapshot_id"] == stdlib["snapshot_id"], loaded
        assert loaded["verification_status"] == "unchecked", loaded
        check_consumer(fresh, loaded)


def check_consumer(client, stdlib):
    # Instantiate a tuple item and a borrowing mutable callback after import.
    program = publish_package(client.call, "filterconsumer", {"stdlib": stdlib}, export(
        "filterconsumer.main", "() -> ExitStatus", """{
    let mut index: U8 = 0;
    let pairs = iterator::from_fn(move || {
        index += 1;
        if index <= 2 { Some((index, index + 10)) } else { None }
    });
    let mut seen: U8 = 0;
    {
        let mut selected = stdlib::filter(pairs, |pair| {
            seen += 1;
            pair.0 == 2
        });
        let _pair: Option<(U8, U8)> = stdlib::next(selected);
    }
    let _observations = seen;
    0
}""",
    ))
    client.call("build_package", {"snapshot_id": program["snapshot_id"], "target": "linux-x86_64"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    executable = args.server.resolve()
    with tempfile.TemporaryDirectory() as state:
        root = Path(state)
        try:
            with server(executable, root / "author") as client:
                scenario(check_filter, client, executable, root)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()

"""Exercise verification receipts at the workspace MCP tools."""

import json
import os
from pathlib import Path
import shlex
from shutil import which
import tempfile
from unittest.mock import patch

from mcp_e2e import apply_request, constant, contract, create, first_operations, implementation, local, scope, server, shutdown_suite_daemons, stop_suite_daemon


def generations(journal, step=None):
    events = [json.loads(line) for line in journal.read_text().splitlines()]
    return sum(event["category"] == "generator" and (step is None or event["step"] == step)
               for event in events)


def check_scalar_verification_reuse(executable, root):
    actual = which(os.environ.get("Z3", "z3"))
    assert actual, "Z3 is required"
    wrapper = root / "selected-z3"
    journal = root / "verification-events.jsonl"
    journal.touch()
    script = f'#!/bin/sh\nexec {shlex.quote(actual)} "$@"\n'
    wrapper.write_text(script)
    wrapper.chmod(0o700)

    def count():
        events = [json.loads(line) for line in journal.read_text().splitlines()]
        return sum(event["category"] == "solver" and event["step"] == "Boogie and Z3" for event in events)

    def author(client, name, **inputs):
        workspace = create(client, name)
        return client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, "proof", first_operations(**inputs),
        ))

    with patch.dict(os.environ, {"Z3": str(wrapper), "LLMLANG_TIMING_JOURNAL": str(journal)}):
        with server(executable, root / "preview-first") as client:
            edit = author(client, "preview_first")
            before = generations(journal, "Boogie function obligations")
            tools = {tool["name"]: tool for tool in client.request("tools/list")["tools"]}
            verify_schema = tools["verify_workspace"]["outputSchema"]
            commit_schema = tools["commit_workspace"]["outputSchema"]
            assert verify_schema["properties"]["cache_stats"] == commit_schema["properties"]["cache_stats"]
            assert all("cache_stats" in schema["required"] for schema in (verify_schema, commit_schema))
            preview = client.call("verify_workspace", scope(edit))
            assert preview["report"]["ok"] and count() == 1, preview
            cold = preview["cache_stats"]
            assert cold["boogie_batches_started"] == 1, cold
            assert cold["generation"]["misses"] > 0 and cold["verdicts"]["misses"] > 0, cold
            assert cold["verdicts"]["hits"] == 0, cold
            assert cold["certificates"] == {"generated": 0, "replayed": 0}, cold
            assert generations(journal, "Boogie function obligations") == before + 2
            generated = generations(journal)
            commit = client.call("commit_workspace", scope(edit))
            assert count() == 1, "commit repeated proof search after preview"
            assert generations(journal) == generated, "commit regenerated obligations after preview"
            warm = commit["cache_stats"]
            assert warm["boogie_batches_started"] == 0, warm
            assert warm["generation"]["hits"] > 0 and warm["generation"]["misses"] == 0, warm
            assert warm["verdicts"]["hits"] > 0 and warm["verdicts"]["misses"] == 0, warm
            assert warm["certificates"] == cold["certificates"], warm

            before = generations(journal, "Boogie function obligations")
            changed = author(client, "changed_body", result=41)
            rejected = client.call("commit_workspace", scope(changed), succeeds=False)
            assert rejected["code"] == "VerificationFailed" and count() == 2, rejected
            assert rejected["verification"]["cache_stats"]["verdicts"]["misses"] > 0, rejected
            assert generations(journal, "Boogie function obligations") == before + 2

            before = generations(journal, "Boogie function obligations")
            changed = author(client, "changed_premise", promised=41)
            rejected = client.call("commit_workspace", scope(changed), succeeds=False)
            assert rejected["code"] == "VerificationFailed" and count() == 3, rejected
            assert generations(journal, "Boogie function obligations") == before + 2

        with server(executable, root / "commit-first") as client:
            edit = author(client, "commit_first")
            published = client.call("commit_workspace", scope(edit))
            assert count() == 4
            closed = client.call("verify_workspace", scope(edit), succeeds=False)
            assert closed["code"] == "Conflict", closed
            opened = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
            generated = generations(journal)
            assert client.call("verify_workspace", scope(opened))["report"]["ok"]
            assert count() == 4, "preview repeated proof search from the published snapshot"
            assert generations(journal) == generated

            wrapper.write_text(script + "# changed proof tool image\n")
            assert client.call("verify_workspace", scope(opened))["report"]["ok"]
            assert count() == 5, "verdict survived a change to the proof tool"
            assert generations(journal) == generated, "solver change invalidated generation"

        with server(executable, root / "import-history") as client:
            imported = client.call("import_package", {"path": commit["package_path"]})
            opened = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
            report = client.call("verify_workspace", scope(opened))["report"]
            assert report["ok"] and count() == 6 and not report["report"].get("reused_obligations"), report

        with server(executable, root / "generation-granularity") as client:
            edit = author(client, "independent_function")
            assert client.call("verify_workspace", scope(edit))["report"]["ok"]
            before = generations(journal, "Boogie function obligations")
            edit = client.call("apply_change_set", apply_request(edit["workspace_id"], edit["revision"], "unrelated", [
                contract("unrelated", 123), implementation("independent", constant(123), local("unrelated")),
            ]))
            report = client.call("verify_workspace", scope(edit))["report"]["report"]
            assert report["status"] == "VERIFIED" and report["reused_obligations"] == 4, report
            assert generations(journal, "Boogie function obligations") == before + 1

            before = generations(journal, "Boogie function obligations")
            workspace = client.call("create_package", {
                "name": "different_edition", "language_version": "0.2.1.0.0",
            })
            different_edition = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], 0, "new-semantics", first_operations(),
            ))
            report = client.call("verify_workspace", scope(different_edition))["report"]["report"]
            assert report["status"] == "VERIFIED" and not report.get("reused_obligations"), report
            assert generations(journal, "Boogie function obligations") == before + 2


    stages = {
        event["step"]
        for line in journal.read_text().splitlines()
        for event in [json.loads(line)]
        if event["category"] == "mcp-stage" and event["status"] == "passed"
    }
    # The successful commit, rejected commit, edit and fresh import above
    # should all publish stage samples through the daemon's timing journal.
    assert {
        "apply_change_set/apply operations",
        "apply_change_set/validate edited program",
        "apply_change_set/persist state",
        "commit_workspace/verify revision",
        "commit_workspace/record verification history",
        "commit_workspace/write package tables",
        "commit_workspace/publish package",
        "commit_workspace/persist rejected state",
        "import_package/load package tables",
        "import_package/check snapshot identity",
        "import_package/validate loaded program",
        "import_package/persist state",
    } <= stages, stages


def check_public_contract_rebind(executable, state):
    journal = state.with_suffix(".jsonl")
    journal.touch()
    with patch.dict(os.environ, {"LLMLANG_TIMING_JOURNAL": str(journal),
                                 "LLMLANG_TEST_FLOAT_ENV": "initial"}):
        with server(executable, state, state_store="json") as client:
            first = check_public_contract_rebind_with_client(client, journal)

        # The floating key binds the solver environment. Changing an inert
        # variable must invalidate verdicts even on a generation disk hit.
        for extra in ({}, {"LLMLANG_TEST_FLOAT_ENV": "changed"}, {}):
            stop_suite_daemon(state)
            journal.write_text("")
            with patch.dict(os.environ, extra), server(executable, state, state_store="json") as client:
                response = client.call("verify_workspace", scope(first))
                assert response["report"]["ok"], response
                stats = response["cache_stats"]
                assert stats["generation_disk"]["hits"] > 0, stats
                checks = sum(json.loads(event)["step"] == "Z3" for event in journal.read_text().splitlines())
                assert stats["direct_z3_checks_started"] == checks, stats
                assert checks == (15 if extra else 0), stats
                assert stats["boogie_batches_started"] == 0, stats
                assert stats["verdicts"]["hits"] == (0 if extra else 5), stats


def check_public_contract_rebind_with_client(client, journal):
    signature = "(value: F64) -> F64"
    only_one = "bits(value) == 0x3ff0000000000000"
    exact = "exact(result, value)"

    def author(version, body, provider_guarantee, public_guarantee=exact, target="x86_64"):
        workspace = client.call("create_package", {"name": "float_rebind", "language_version": "2.5.8.1.1"})

        def rules(guarantee):
            return [{"kind": "requires", "predicate": only_one},
                    {"kind": "ensures", "predicate": guarantee}]

        operations = [
            {"op": "set_version", "version": version, "expected_version": None},
            {"op": "put_contract", "id": "public", "rules": rules(public_guarantee)},
            {"op": "put_contract", "id": "provided", "rules": rules(provider_guarantee)},
            {"op": "put_contract", "id": "goal", "rules": rules(exact)},
            {"op": "put_function", "id": "provider", "signature": signature, "canonical_body": body,
             "provided_contract": local("provided"), "arch": target},
            {"op": "put_interface", "id": "provider_api", "name": "provider", "public_contract": local("public")},
            {"op": "bind", "interface": local("provider_api"), "implementation": local("provider"),
             "arch": target, "expected_implementation": None},
        ]
        first = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "provider", operations))
        result = client.call("apply_change_set", apply_request(workspace["workspace_id"], 1, "caller", [
            {"op": "put_function", "id": "caller", "signature": signature,
             "canonical_body": "{ provider(value) }", "provided_contract": first["identities"]["goal"], "arch": target},
        ]))
        result["identities"].update(first["identities"])
        return result

    def check(report, edit, name, kind):
        return next(row for row in report["report"]["floating_checks"] if row["kind"] == kind
                    and row["implementation_hash"] == edit["identities"][name])

    stronger = f"{exact} and ({only_one})"
    first = author("1", "{ value }", stronger)
    report = client.call("verify_workspace", scope(first))["report"]
    caller = check(report, first, "caller", "body_conformance")
    assert report["ok"] and caller.get("bound_premises") and not caller.get("reused"), report

    before = generations(journal, "floating public caller obligations")
    rebound = author("2", "{ 1.0f64 }", stronger, target="aarch64")
    report = client.call("verify_workspace", scope(rebound))["report"]
    caller = check(report, rebound, "caller", "body_conformance")
    assert report["ok"] and caller.get("reused"), report
    assert not check(report, rebound, "provider", "body_conformance").get("reused"), report
    assert check(report, rebound, "caller", "callee_precondition").get("reused"), report
    assert generations(journal, "floating public caller obligations") == before

    incompatible = author("3", "{ 1.0f64 }", "is_finite(result)")
    refused = client.call("commit_workspace", scope(incompatible), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    report = refused["verification"]["report"]
    assert check(report, incompatible, "provider", "public_refinement")["status"] == "REJECTED", report
    assert not check(report, incompatible, "caller", "body_conformance").get("reused"), report

    changed_premise = author("4", "{ 1.0f64 }", stronger, public_guarantee="is_finite(result)")
    report = client.call("verify_workspace", scope(changed_premise))["report"]
    assert not check(report, changed_premise, "caller", "body_conformance").get("reused"), report
    return first


if __name__ == "__main__":
    import sys

    with tempfile.TemporaryDirectory() as temp:
        state = Path(temp)
        try:
            check_scalar_verification_reuse(sys.argv[1], state)
            check_public_contract_rebind(sys.argv[1], state / "rebind")
        finally:
            shutdown_suite_daemons()

"""Check proof applicability when a pinned callee premise changes in the same workspace."""

import argparse
import json
import os
from pathlib import Path
import platform
import runpy
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CALLS = HERE.parent / "I64-CALL-ERROR-01/run.py"
BINDINGS = HERE.parent / "I64-BINDING-REUSE-01/run.py"
MODULE = runpy.run_path(str(CALLS))
BIND = runpy.run_path(str(BINDINGS))
SUPPORT = MODULE["SUPPORT"]
HIGH = MODULE["HIGH"]
local, scope, request, digest = (MODULE[key] for key in ("local", "scope", "request", "digest"))
ALL_ROLES = ["body", "provided_domain", "public_domain", "refinement"]
WITHOUT_BODY = ["provided_domain", "public_domain", "refinement"]
EXPECTED = {
    "cold": (3, 1, [], []),
    "warm": (0, 0, ALL_ROLES, ALL_ROLES),
    "unused_premise": (0, 0, ALL_ROLES, ALL_ROLES),
    "changed_premise": (2, 1, [], []),
    "repeat_changed_premise": (0, 1, WITHOUT_BODY, ALL_ROLES),
    "restored_premise": (0, 0, ALL_ROLES, ALL_ROLES),
}


def read_function(client, workspace, implementation):
    """Read the stored exact function before checking or replacing it."""
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{implementation}"
    return SUPPORT["read_object"](client, uri)


def rebind(client, workspace, key, ids, old, body):
    """Replace the caller while keeping the interface and its provided contract fixed."""
    original = read_function(client, workspace, old)
    return client.call("apply_change_set", request(workspace["workspace_id"], workspace["revision"], key, [
        {"op": "put_function", "id": "caller", "signature": "(n: I64) -> I64", "canonical_body": body,
         "provided_contract": ids["caller_goal"]},
        {"op": "bind", "interface": ids["api"], "implementation": local("caller"), "expected_implementation": old},
        {"op": "remove_object", "table": "functions", "identity": old, "expected_hash": original["content_hash"]},
    ]))


def preview(client, workspace, ids, caller, contract, expected, journal):
    """Read the caller and callee proof dispositions and independently count solver actions."""
    start = journal.stat().st_size
    verified = client.call("verify_workspace", scope(workspace))
    report = verified["report"]["report"]
    goal = ids["caller_goal"]
    which = {"caller": MODULE["alias_for"](report, caller, goal, goal),
             "callee": MODULE["alias_for"](report, ids["step"], contract, ids["provided"])}
    assert report["calls"] == [{"caller_impl_hash": caller, "callee_impl_hash": ids["step"],
                               "required_contract_hash": contract}]
    rows = {}
    for role, alias in which.items():
        check, = (row for row in report["checks"] if row["function"] == alias)
        rows[role] = {"alias": alias, "body": check["body"], "refinement": check["refinement"],
                      "reused": BIND["JOURNAL"]["reused_roles"](check),
                      "body_counterexamples": check.get("body_counterexamples", [])}
    assert report["status"] == expected, (expected, report)
    assert rows["callee"]["body"] == rows["callee"]["refinement"] == rows["caller"]["refinement"] == "verified"
    if expected == "UNKNOWN":
        assert rows["caller"]["body"] == "error"
        assert rows["caller"]["body_counterexamples"] == [{"kind": "body-postcondition", "status": "unconfirmed",
                                                           "arguments": {"n": HIGH - 1},
                                                           "observed_outcome": {"error": None, "value": HIGH}}]
    else:
        assert rows["caller"]["body"] == "verified" and not rows["caller"]["body_counterexamples"]
    assert verified["failures"] == []
    _, events = BIND["JOURNAL"]["checked_events"](journal, start)
    return {"revision": workspace["revision"], "status": expected, "checks": rows, "caller": caller,
            "required": contract, "boogie_sha256": report["boogie_source_sha256"], **events}


def experiment(client, journal):
    """Introduce an unused assumption, use it, then restore the original premise."""
    baseline, ids, body = MODULE["author"](client, "premise_reuse", HIGH, False, HIGH)
    initial, required = ids["caller"], ids["required"]

    def observe(at, caller, pin, status):
        """Measure one preview in the original workspace and its shared catalog."""
        return preview(client, at, ids, caller, pin, status, journal)

    rows = {"cold": observe(baseline, initial, required, "VERIFIED"),
            "warm": observe(baseline, initial, required, "VERIFIED")}
    dormant = client.call("apply_change_set", request(baseline["workspace_id"], baseline["revision"], "new_required", [
        MODULE["ERRORS"]["contract"]("weak", HIGH - 2, HIGH - 1),
    ]))
    weak = dormant["identities"]["weak"]
    assert weak != required
    rows["unused_premise"] = observe(dormant, initial, required, "VERIFIED")
    altered_body = body.replace(required, weak)
    assert altered_body.count(weak) == body.count(required) == 1
    changed = rebind(client, dormant, "use_required", ids, initial, altered_body)
    changed_caller = changed["identities"]["caller"]
    assert changed_caller != initial
    assert read_function(client, changed, changed_caller)["row"]["canonical_body"] == altered_body
    rows["changed_premise"] = observe(changed, changed_caller, weak, "UNKNOWN")
    rows["repeat_changed_premise"] = observe(changed, changed_caller, weak, "UNKNOWN")
    stale = client.call("commit_workspace", scope(dormant), succeeds=False)
    failure = client.call("commit_workspace", scope(changed), succeeds=False)
    assert stale["code"] == "StaleRevision" and failure["code"] == "VerificationFailed"
    restored = rebind(client, changed, "restore_required", ids, changed_caller, body)
    assert restored["identities"]["caller"] == initial
    rows["restored_premise"] = observe(restored, initial, required, "VERIFIED")
    package = Path(client.call("commit_workspace", scope(restored))["package_path"])
    bindings = json.loads((package / "bindings.json").read_text())
    binding, = (entry for entry in bindings if entry["interfaceHash"] == ids["api"])
    assert binding["implHash"] == initial
    for phase in ("warm", "unused_premise", "restored_premise"):
        assert rows[phase]["boogie_sha256"] == rows["cold"]["boogie_sha256"]
    assert rows["changed_premise"]["boogie_sha256"] != rows["cold"]["boogie_sha256"]
    assert rows.keys() == EXPECTED.keys()
    for phase, row in rows.items():
        actual = (row["generated_function_chunks"], row["solver_runs"], row["checks"]["caller"]["reused"],
                  row["checks"]["callee"]["reused"])
        assert actual == EXPECTED[phase], (phase, actual, EXPECTED[phase])
    return {"identities": ids, "order": list(rows), "phases": rows,
            "admission": {"old_revision": stale["code"], "weaker_premise": failure["code"], "restored_caller": initial}}


def main():
    """Capture stable verifier and journal observations across the premise changes."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-i64-call-premise-") as folder:
        work = Path(folder)
        journal = work / "journal.jsonl"
        journal.touch()
        env = {"BOOGIE": str(args.boogie), "Z3": str(args.z3), "LLMLANG_TIMING_JOURNAL": str(journal)}
        try:
            with patch.dict(os.environ, env), SUPPORT["server"](args.server, work / "catalog") as client:
                result = experiment(client, journal)
        finally:
            SUPPORT["shutdown_suite_daemons"]()
    print(json.dumps({"server_revision": SUPPORT["PIN"], "language_version": "2.5.8.1.1",
                      "python": platform.python_version(), **result,
                      "tools_sha256": {key: digest(getattr(args, key).read_bytes()) for key in ("server", "boogie", "z3")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes())
                                         for path in (Path(__file__), CALLS, BINDINGS, MODULE["ERROR_FIXTURE"],
                                                      MODULE["ERRORS"]["FIXTURE"], BIND["REUSE"])},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

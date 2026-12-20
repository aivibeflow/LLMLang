"""Check which verified procedures remain applicable across real workspace rebindings."""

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
FIXTURE = HERE.parent / "I64-PUBLIC-REFINEMENT-01/run.py"
REUSE = HERE.parent / "SCALAR-SPELLING-PROOF-REUSE-01/run.py"
SUPPORT = runpy.run_path(str(FIXTURE))
JOURNAL = runpy.run_path(str(REUSE))
digest = SUPPORT["digest"]
local = SUPPORT["local"]
apply_request = SUPPORT["apply_request"]
scope = SUPPORT["scope"]
PHASES = {
    "initial": (2, 1, [], []),
    "repeat_initial": (0, 0, ["body", "refinement"], []),
    "changed_body": (2, 1, [], [("body-postcondition", "confirmed-source")]),
    "repeat_changed_body": (0, 1, ["refinement"], [("body-postcondition", "confirmed-source")]),
    "changed_provided_contract": (2, 1, [], [("provider-guarantee", "confirmed-contract")]),
    "repeat_changed_provided_contract": (0, 1, ["body"], [("provider-guarantee", "confirmed-contract")]),
    "restored_with_bad_unbound_body": (0, 1, ["body", "refinement"], []),
    "restored_and_cleaned": (0, 0, ["body", "refinement"], []),
}


def replace(client, base, key, interface, previous, operations, replacement):
    """Change only the selected provider for the existing interface under CAS."""
    return client.call("apply_change_set", apply_request(base["workspace_id"], base["revision"], key, [
        *operations, {"op": "bind", "interface": interface, "implementation": replacement,
                      "expected_implementation": previous},
    ]))


def observe(client, work, binding, verdicts, journal):
    """Identify the exact public obligation, its verdicts and independently logged solver calls."""
    offset = journal.stat().st_size
    verified = client.call("verify_workspace", scope(work))
    report = verified["report"]["report"]
    alias, = (alias for alias, identity in report["identities"].items() if identity == binding)
    check, = (entry for entry in report["checks"] if entry["function"] == alias)
    assert (report["status"], check["body"], check["refinement"]) == verdicts, (verdicts, report["status"], check)
    _, events = JOURNAL["checked_events"](journal, offset)
    witnesses = sorted({
        (item["kind"], item["status"]) for field in ("body_counterexamples", "refinement_counterexamples")
        for item in check.get(field, [])
    })
    failed_implementations = sorted({item["function"]["impl_hash"] for item in verified["failures"]})
    return {"revision": work["revision"], "binding": binding, "alias": alias, "status": report["status"],
            "body": check["body"], "refinement": check["refinement"], "witnesses": witnesses,
            "failed_implementations": failed_implementations, "source_sha256": report["boogie_source_sha256"],
            "applicable": JOURNAL["reused_roles"](check), **events}


def experiment(client, journal):
    """Change the body, change the supplied contract, then restore the old exact binding."""
    cases = SUPPORT["CASES"]
    base = SUPPORT["author"](client, "binding_reuse", cases["wider_input"])
    ids = base["identities"]
    api, original, provided = (ids[key] for key in ("api", "f", "offered"))
    target = {"implementation_hash": original, "required_or_public_contract_hash": ids["required"],
              "provided_contract_hash": provided}
    accepted = ("VERIFIED", "verified", "verified")
    wrong_body = ("REJECTED", "error", "verified")
    weak_contract = ("REJECTED", "verified", "error")
    out = {"initial": observe(client, base, target, accepted, journal),
           "repeat_initial": observe(client, base, target, accepted, journal)}
    function = {"op": "put_function", "id": "new", "signature": "(n: I64) -> I64"}
    changed = replace(client, base, "wrong_body", api, original, [
        {**function, "canonical_body": cases["wrong_body"].body, "provided_contract": provided},
    ], local("new"))
    altered = changed["identities"]["new"]
    body_target = {**target, "implementation_hash": altered}
    assert altered != original
    out["changed_body"] = observe(client, changed, body_target, wrong_body, journal)
    out["repeat_changed_body"] = observe(client, changed, body_target, wrong_body, journal)
    stale = client.call("commit_workspace", scope(base), succeeds=False)
    assert stale["code"] == "StaleRevision", stale
    rejected = client.call("commit_workspace", scope(changed), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    weaker = replace(client, changed, "weaker_guarantee", api, altered, [
        {"op": "put_contract", "id": "weak", "rules": [
            {"kind": "requires", "predicate": "-3 <= n <= 3"},
            {"kind": "ensures", "predicate": cases["weaker_guarantee"].guarantee},
        ]},
        {**function, "canonical_body": cases["wider_input"].body, "provided_contract": local("weak")},
    ], local("new"))
    weak_impl, weak_pin = (weaker["identities"][key] for key in ("new", "weak"))
    assert weak_impl not in (original, altered) and weak_pin != provided
    weak_target = {**target, "implementation_hash": weak_impl, "provided_contract_hash": weak_pin}
    out["changed_provided_contract"] = observe(client, weaker, weak_target, weak_contract, journal)
    out["repeat_changed_provided_contract"] = observe(client, weaker, weak_target, weak_contract, journal)
    refused_weak = client.call("commit_workspace", scope(weaker), succeeds=False)
    assert refused_weak["code"] == "VerificationFailed", refused_weak
    restored = replace(client, weaker, "restore", api, weak_impl, [], original)
    out["restored_with_bad_unbound_body"] = observe(client, restored, target, ("REJECTED", "verified", "verified"),
                                                    journal)
    assert out["restored_with_bad_unbound_body"]["failed_implementations"] == [altered]
    refused_restored = client.call("commit_workspace", scope(restored), succeeds=False)
    assert refused_restored["code"] == "VerificationFailed", refused_restored
    removals = []
    for identity in (altered, weak_impl):
        uri = f"llmlang://workspace/{restored['workspace_id']}/object/functions/{identity}"
        record = SUPPORT["read_object"](client, uri)
        removals.append({"op": "remove_object", "table": "functions", "identity": identity,
                         "expected_hash": record["content_hash"]})
    cleaned = client.call("apply_change_set", apply_request(restored["workspace_id"], restored["revision"],
                                                            "remove_unbound_drafts", removals))
    out["restored_and_cleaned"] = observe(client, cleaned, target, accepted, journal)
    assert out["restored_and_cleaned"]["source_sha256"] == out["initial"]["source_sha256"]
    publication = client.call("commit_workspace", scope(cleaned))
    bindings = json.loads((Path(publication["package_path"]) / "bindings.json").read_text())
    binding, = (item for item in bindings if item["interfaceHash"] == api)
    assert binding["implHash"] == original
    assert list(out) == list(PHASES)
    for label, expected in PHASES.items():
        row = out[label]
        actual = tuple(row[key] for key in ("generated_function_chunks", "solver_runs", "applicable", "witnesses"))
        assert actual == expected, (label, actual, expected)
    return {"interface": api, "observations": out,
            "order": list(PHASES),
            "admission": {"old_revision": stale["code"], "changed_body": rejected["code"],
                          "changed_provided_contract": refused_weak["code"],
                          "restored_with_bad_unbound_body": refused_restored["code"],
                          "restored_implementation": original}}


def main():
    """Capture stable real Toolchain report and journal observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "boogie", "z3"):
        parser.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-i64-rebinding-") as directory:
        work = Path(directory)
        journal = work / "journal.jsonl"
        journal.touch()
        env = {"BOOGIE": str(args.boogie), "Z3": str(args.z3), "LLMLANG_TIMING_JOURNAL": str(journal)}
        try:
            with patch.dict(os.environ, env), SUPPORT["server"](args.server, work / "catalog") as client:
                result = experiment(client, journal)
        finally:
            SUPPORT["shutdown_suite_daemons"]()
    print(json.dumps({"server_revision": SUPPORT["PIN"], "language_version": "2.5.8.1.1",
                      "python": platform.python_version(),
                      "tools_sha256": {key: digest(getattr(args, key).read_bytes())
                                       for key in ("server", "boogie", "z3")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes())
                                         for path in (Path(__file__), FIXTURE, REUSE)}, **result},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

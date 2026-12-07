"""Check exact floating helper summaries and their proof boundaries."""

from fp8_widening_target import declare
from mcp_e2e import apply_request, scope


SIGNATURE = "(value: F64) -> F64"
EXACT = "exact(result, value)"
ONE = "bits(value) == 0x3ff0000000000000"
TWO = "bits(value) == 0x4000000000000000"


def rules(domain, result=EXACT):
    return [{"kind": "requires", "predicate": domain},
            {"kind": "ensures", "predicate": result}]


def author(client, name, invalid=False):
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    workspace_id = workspace["workspace_id"]
    helpers = [
        {"op": "set_version", "version": "1", "expected_version": None},
        *declare("identity", SIGNATURE, "{ value }", rules(ONE, f"{EXACT} and ({ONE})")),
    ]
    if invalid:
        helpers.extend(declare("wrong", SIGNATURE, "{ 0.0f64 }", rules(ONE)))
    else:
        helpers.extend(declare("weak", SIGNATURE, "{ value }", rules(ONE, "is_finite(result)")))
    first = client.call("apply_change_set", apply_request(workspace_id, 0, "helpers", helpers))

    def call(helper):
        implementation = first["identities"][helper]
        contract = first["identities"][f"{helper}_contract"]
        return f'{{ call("{implementation}", "{contract}", value) }}'

    if invalid:
        callers = [
            *declare("bad_precondition", SIGNATURE, call("identity"), rules(f"({ONE}) or ({TWO})")),
            *declare("bad_provider", SIGNATURE, call("wrong"), rules(ONE)),
            *declare("bad_input_cut", SIGNATURE, call("identity"),
                     rules(ONE, f"not ({ONE}) or (({TWO}) and {EXACT})")),
        ]
    else:
        callers = [
            *declare("summarized", SIGNATURE, call("identity"),
                     rules(ONE, f"not ({ONE}) or (({ONE}) and {EXACT})")),
            *declare("named_summary", SIGNATURE, "{ identity(value) }", rules(ONE)),
            *declare("inline_fallback", SIGNATURE, call("weak"), rules(ONE)),
        ]
    return first, client.call("apply_change_set", apply_request(workspace_id, 1, "callers", callers))


def check_floating_call_summaries(client):
    helpers, edit = author(client, "float_summary")
    report = client.call("verify_workspace", scope(edit))["report"]
    assert report["ok"], report
    floating = report["report"]["floating_checks"]
    checked = {row["implementation_hash"]: row for row in floating
               if row["kind"] == "body_conformance"}
    assert all(row["kind"] == "body_conformance" for row in floating[:len(checked)]), floating
    identity = helpers["identities"]["identity"]
    provided = helpers["identities"]["identity_contract"]
    for name in ("summarized", "named_summary"):
        caller = checked[edit["identities"][name]]
        assert caller["status"] == "VERIFIED" and caller["summarized_bodies"] == {identity: provided}, caller
        call_check, = [row for row in floating if row["kind"] == "callee_precondition"
                       and row["implementation_hash"] == edit["identities"][name]]
        assert call_check["status"] == "VERIFIED" and call_check["summarized_bodies"] == {identity: provided}, call_check
    fallback = checked[edit["identities"]["inline_fallback"]]
    assert fallback["status"] == "VERIFIED" and "summarized_bodies" not in fallback, fallback
    committed = client.call("commit_workspace", scope(edit))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    assert len(built["exports"]) == 5, built

    helpers, edit = author(client, "float_summary_invalid", invalid=True)
    report = client.call("verify_workspace", scope(edit))["report"]
    failed_precondition = next(row for row in report["report"]["floating_checks"]
                               if row["kind"] == "body_conformance"
                               and row["implementation_hash"] == edit["identities"]["bad_precondition"])
    assert failed_precondition["status"] == "REJECTED" and failed_precondition["failed"] == "callee-precondition", failed_precondition
    assert failed_precondition["counterexample"]["value"]["bits"] == "0x4000000000000000", failed_precondition
    refused = client.call("commit_workspace", scope(edit), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    failures = {(row["function"]["impl_hash"], row["kind"])
                for row in refused["verification"]["failures"]}
    assert (edit["identities"]["bad_precondition"], "callee-precondition") in failures, refused
    assert (helpers["identities"]["wrong"], "body-postcondition") in failures, refused
    assert (edit["identities"]["bad_provider"], "body-postcondition") in failures, refused
    input_cut = next(row["evidence"] for row in refused["verification"]["failures"]
                     if row["function"]["impl_hash"] == edit["identities"]["bad_input_cut"])
    assert input_cut["failed"] == "body-postcondition", input_cut
    assert input_cut["summary_attempt"]["summarized_bodies"] == {
        helpers["identities"]["identity"]: helpers["identities"]["identity_contract"]
    }, input_cut
    assert all(input_cut["counterexample"][name]["bits"] == "0x3ff0000000000000"
               for name in ("value", "result")), input_cut

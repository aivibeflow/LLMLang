"""Judge saved ordinary transcripts and independent countdown prototype outcomes."""

from hashlib import sha256
import gzip
import json
from pathlib import Path
import re
import struct
import sys

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
FIXTURE = json.loads((HERE / "fixtures.json").read_bytes())


def read(path):
    data = Path(path).read_bytes()
    return json.loads(gzip.decompress(data) if data.startswith(b"\x1f\x8b") else data)


def entries(case, tool):
    return [entry for entry in case["transcript"] if entry["tool"] == tool]


def report(entry):
    response = entry["response"]
    return response.get("verification", response)["report"]["report"]


def source_requests(entry):
    return {operation.get("id"): operation for operation in entry["request"]["operations"]
            if operation["op"] in ("put_function", "put_contract")}


def stored(entry):
    return entry["response"]["tables"]


def by_subject(tables, subject, kind):
    return [row for row in tables["verification_obligations"].values()
            if row["callerImplHash"] == subject and row["kind"] == kind]


def f64(number):
    return "0x" + struct.pack(">d", number).hex()


def selected(tables):
    applied, = {binding["implHash"] for binding in tables["bindings"].values()}
    return applied


def float_rows(entry, tables, *, cold=True):
    want = []
    functions = tables["functions"]
    admission = FIXTURE["admission"]
    subject = selected(tables)
    for id_function, function in functions.items():
        body = function["canonicalBody"]
        assert body in (admission["reference"]["canonicalBody"], admission["bad"]["canonicalBody"])
        rule_rows = [row for row in tables["contract_rules"].values()
                     if row["contractHash"] == function["providedContractHash"]]
        assert {(row["kind"], row["predicate"]["expression"]) for row in rule_rows} == {
            (rule["kind"], rule["predicate"]) for rule in admission["rules"]
        }
        actual_value = 1.0 if body == admission["reference"]["canonicalBody"] else 0.0
        verdict = "VERIFIED" if f64(actual_value) == f64(1.0) else "REJECTED"
        want.append((id_function, "body_conformance", verdict))
        if id_function == subject:
            want.append((id_function, "public_refinement", "VERIFIED"))
    rows = report(entry)["floating_checks"]
    found = [(row["implementation_hash"], row["kind"], row["status"]) for row in rows]
    assert sorted(found) == sorted(want)
    for row in rows:
        assert row["contract_hash"] == functions[row["implementation_hash"]]["providedContractHash"]
        if cold:
            assert not row.get("reused") and not row.get("verification_run_reuse")
        if row["status"] == "REJECTED":
            assert row["failed"] == "body-postcondition"
            assert row["counterexample"] == {"value": {"type": "F64", "bits": f64(1.0)},
                                             "result": {"type": "F64", "bits": f64(0.0)}}
    return sorted(want)


def wire(entry):
    """Compare normal request bodies ignoring only the changing timeout and protocol comment."""
    streams = []
    for stream in entry["solverStreams"]:
        streams += [re.sub(r"^\(set-option :timeout \d+\)\n", "", chunk.split("(check-sat)\n", 1)[0], flags=re.M)
                    for chunk in stream.split("(reset)\n")[1:] if "(check-sat)\n" in chunk]
    return streams


def audit_loop(data):
    output = {}
    fixture = FIXTURE["loop"]
    errors = {
        "reference": ("ValidationFailed", "expected a plain immutable local name"),
        "stutter": ("ValidationFailed", "expected a plain immutable local name"),
        "wrong_exit": ("ValidationFailed", "expected a plain immutable local name"),
        "explicit_rank": ("InvalidArguments", "unknown variant `decreases`"),
        "unrecognized_ensures": ("ValidationFailed", "invalid scalar contract expression"),
    }
    assert data.keys() == set(PROTOCOL["ordinaryLoop"]["order"])
    control_subject = {"explicit_rank": "reference", "unrecognized_ensures": "straight"}
    for arm, case in data.items():
        author, = entries(case, "apply_change_set")
        source = source_requests(author)
        canonical = fixture["bodies"][control_subject.get(arm, arm)]["canonicalBody"]
        assert source["subject"]["canonical_body"] == canonical
        assert source["subject"]["signature"] == fixture["signature"]
        extra = {"explicit_rank": [fixture["rankRule"]], "unrecognized_ensures": [fixture["opaqueRule"]]}
        assert source["contract"]["rules"] == fixture["functionalRules"] + extra.get(arm, [])
        if arm == "straight":
            assert not author["isError"]
            subject = author["response"]["identities"]["subject"]
            before, after = map(stored, entries(case, "inspect_spg"))
            assert before["functions"][subject]["canonicalBody"] == canonical
            verify, = entries(case, "verify_workspace")
            commit, = entries(case, "commit_workspace")
            roles = sorted(row["kind"] for row in after["verification_obligations"].values()
                           if row["callerImplHash"] == subject)
            assert roles == ["body_conformance", "public_refinement"], roles
            assert report(verify)["status"] == "VERIFIED" and not commit["isError"]
            output[arm] = {"author": "accepted", "gate": "published", "roles": roles}
            continue
        code, reason = errors[arm]
        assert author["isError"] and author["response"]["code"] == code and reason in author["response"]["message"]
        inspect, = entries(case, "inspect_workspace")
        assert inspect["response"]["revision"] == author["request"]["expected_revision"] == 0
        assert not any(entry["solverStreams"] for entry in case["transcript"])
        assert not entries(case, "verify_workspace") and not entries(case, "commit_workspace")
        output[arm] = {"author": code, "reason": reason, "revision": 0, "roles": []}
    return output


def compare_state_tables(before, after):
    for name, table in before.items():
        if name not in ("verification_obligations", "verification_runs"):
            assert table == after[name], name


def audit_admission(data):
    expected = set(PROTOCOL["ordinaryAdmission"]["order"])
    assert data.keys() == expected
    origin_tables = {}
    for label in ("reference_origin", "bad_origin", "retained_origin"):
        case = data[label]
        table, = map(stored, entries(case, "inspect_spg"))
        verify, = entries(case, "verify_workspace")
        float_rows(verify, table)
        origin_tables[label] = table
    origin_ref = origin_tables["reference_origin"]
    ref = selected(origin_ref)
    retired, = by_subject(origin_ref, ref, "body_conformance")
    ref_key = retired["obligationHash"]
    bad = selected(origin_tables["bad_origin"])
    assert bad != ref
    assert selected(origin_tables["retained_origin"]) == bad
    deletion = data["delete_api"]
    edit, = entries(deletion, "apply_change_set")
    assert edit["isError"] and edit["response"]["code"] == "InvalidArguments"
    assert "unknown variant `verification_obligations`" in edit["response"]["message"]
    remove, = edit["request"]["operations"]
    assert remove["identity"] == ref_key == deletion["resource"]["contents"]["key"]
    assert remove["expected_hash"] == deletion["resource"]["contents"]["content_hash"]
    inspect, = entries(deletion, "inspect_spg")
    assert stored(inspect) == origin_ref
    output = {"delete_api": "InvalidArguments"}
    captured = {}
    for label in ("reference_cold", "reference_omitted", "bad_omitted", "bad_stale", "retained_bad_cold",
                  "retained_bad_stale"):
        case = data[label]
        verify, = entries(case, "verify_workspace")
        commit, = entries(case, "commit_workspace")
        assert verify["request"] == commit["request"]
        before, after = map(stored, entries(case, "inspect_spg"))
        base = origin_tables[label.split("_")[0] + "_origin"]
        compare_state_tables(base, before)
        compare_state_tables(before, after)
        subject = selected(before)
        original_body, = by_subject(base, subject, "body_conformance")
        id_body = original_body["obligationHash"]
        assert case["fault"]["initialId"] == id_body
        removed = label not in ("reference_cold", "retained_bad_cold")
        assert (id_body not in before["verification_obligations"]) == removed
        assert (not any(run["obligationHash"] == id_body for run in before["verification_runs"].values())) == removed
        expected_input_obligations = set(base["verification_obligations"])
        if removed:
            expected_input_obligations.remove(id_body)
            assert case["fault"]["removed"]["id"] == id_body
        else:
            assert case["fault"]["removed"] is None
        if label == "bad_stale":
            expected_input_obligations.add(ref_key)
            assert before["verification_obligations"][ref_key] == retired
            assert before["functions"].get(ref) is None
            assert case["fault"]["added"]["id"] == ref_key
            assert all(e["isError"] and e["response"]["code"] == "ValidationFailed" and
                       "missing Caller target" in e["response"]["message"] for e in (verify, commit))
            assert before == after and not wire(verify)
            output[label] = {"entry": "dangling caller validation", "gate": "ValidationFailed"}
        else:
            assert label not in ("reference_cold", "reference_omitted") or subject == ref
            invoke = float_rows(verify, before)
            positive = subject == ref
            assert report(verify)["status"] == ("VERIFIED" if positive else "REJECTED")
            assert commit["isError"] == (not positive)
            if not positive:
                assert commit["response"]["code"] == "VerificationFailed"
                assert float_rows(commit, before, cold=False) == invoke
            regenerated, = by_subject(after, subject, "body_conformance")
            assert regenerated == original_body
            selected_runs = [item["status"] for item in after["verification_runs"].values()
                             if item["obligationHash"] == id_body]
            assert set(selected_runs) == {"VERIFIED" if positive else "REJECTED"}
            if label == "retained_bad_stale":
                old_body, = by_subject(before, ref, "body_conformance")
                old_id = old_body["obligationHash"]
                assert case["fault"]["added"]["retainedId"] == old_id != id_body
                for run_id in case["fault"]["added"]["runs"]:
                    assert before["verification_runs"][run_id]["status"] == "VERIFIED"
                    assert before["verification_runs"][run_id]["obligationHash"] == old_id
                    assert before["verification_runs"][run_id] == after["verification_runs"][run_id]
            captured[label] = wire(verify)
            assert captured[label]
            output[label] = {"entry": "ordinary verification", "body": id_body, "roles": invoke,
                             "removed": removed, "z3Queries": len(captured[label]),
                             "gate": "published" if positive else "VerificationFailed"}
        assert set(before["verification_obligations"]) == expected_input_obligations
    for healthy, omitted in (("reference_cold", "reference_omitted"), ("retained_bad_cold", "retained_bad_stale")):
        assert captured[healthy] == captured[omitted], (healthy, omitted)
        output[omitted]["sameWireAs"] = healthy
    return output


def audit_prototype(path):
    results = read(path)
    cases = {
        "reference": {}, "inverse": {"rank_decrease": 1}, "stutter": {"rank_decrease": 1},
        "wrong_exit": {"functional_exit": 0},
    }
    identities = {}
    for label, witnesses in cases.items():
        rows = results[label]["rows"]
        assert [row["role"] for row in rows] == FIXTURE["prototype"]["requiredRoles"]
        assert results[label]["status"] == ("refused_obligation" if witnesses else "admitted")
        for row in rows:
            witness = witnesses.get(row["role"])
            assert (row["witness"], row["status"]) == (witness, "refuted" if witness is not None else "verified")
        identities[label] = {row["identity"] for row in rows}
        assert len(identities[label]) == 4
    assert len(set.union(*identities.values())) == 16
    controls = {"omit": "refused_inventory", "duplicate": "refused_inventory", "stale_rank": "refused_inventory",
                "stale_body": "refused_inventory", "changed_verdict": "refused_evidence"}
    assert all(results[label] == {"status": status} for label, status in controls.items())
    assert results.keys() == set(cases) | controls.keys()


def main():
    data = read(sys.argv[1])
    assert data["integratedHead"] == PROTOCOL["integratedHead"]
    assert data["captureSha256"] == sha256((HERE / "capture.py").read_bytes()).hexdigest()
    assert data["fixtureSha256"] == sha256((HERE / "fixtures.json").read_bytes()).hexdigest()
    assert data["protocolSha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert all("captureError" not in case for section in ("loop", "admission") for case in data[section].values())
    result = {"loop": audit_loop(data["loop"]), "admission": audit_admission(data["admission"])}
    audit_prototype(sys.argv[2])
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

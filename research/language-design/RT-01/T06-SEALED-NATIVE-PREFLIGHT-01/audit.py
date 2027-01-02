"""Independently audit T06 native outcomes and protected case commitments."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import stat


HERE = Path(__file__).resolve().parent


def load(path):
    return json.loads(path.read_bytes())


def compact(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode()


def inclusive(bounds):
    return range(bounds[0], bounds[1] + 1)


def native(case, role, archive, *, candidate=False):
    axis = case["axis"] if candidate else "baseline"
    if "native_abi_refusal" in archive:
        assert axis == "changed_error" and archive["calls"] == 0
        assert "code" in archive["native_abi_refusal"]
        return 0
    interval = ((inclusive(case["u"]), inclusive(case["q"])) if role == "checkout"
                else (inclusive(case["gross"]),))
    inputs = list(product(*interval, (False, True)))
    answers, excluded = [], 0
    for sample in inputs:
        gross = sum(sample[0] for _ in range(sample[1])) if role == "checkout" else sample[0]
        member = sample[-1]
        if ((axis == "stronger_precondition" and gross == case["gross"][0]) or
                (axis == "changed_error" and gross == case["edge"] and member)):
            excluded += 1
            continue
        common = case["alternate_member"] if axis == "changed_result_domain" else case["member"]
        rebate = int(member) * common + (1 - int(member)) * case["ordinary"]
        answers.append(gross - rebate if role == "checkout" else rebate)
    assert len(answers) == archive["calls"] and excluded == archive["withheld"]
    assert sha256(compact(answers)).hexdigest() == archive["sha256"]
    return len(answers)


def case_audit(case, observations):
    role = "receipt" if case["topology"] == "two_direct" else "relay"
    expected_nodes = {"checkout", role}
    assert observations["provider_status"] == {"reference": "VERIFIED", "candidate": "VERIFIED"}
    pins = observations["provider_ids"]
    assert pins["reference"]["function"] != pins["candidate"]["function"]
    equal_contract = case["axis"] == "identical_guarantee"
    assert (pins["reference"]["contract"] == pins["candidate"]["contract"]) == equal_contract
    assert set(observations["frozen_body_refusals"]) == set(observations["diagnostics"]) == expected_nodes
    for refusal in observations["frozen_body_refusals"].values():
        assert refusal["code"] == "ValidationFailed" and "missing callee contract" in refusal["message"]
    calls = Counter()
    statuses = Counter()
    for node, provisional in observations["diagnostics"].items():
        edge = provisional["edge"]
        assert edge["callee_impl_hash"] == pins["candidate"]["function"]
        assert edge["required_contract_hash"] == pins["candidate"]["contract"]
        assert provisional["body_changed"] is True
        status = provisional["status"]
        statuses[status] += 1
        if equal_contract:
            assert status == "VERIFIED" and provisional["refusal"] is None
        else:
            axis = case["axis"]
            assert status == ("UNKNOWN" if axis == "weaker_guarantee" else "REJECTED")
            assert provisional["refusal"]["code"] == "VerificationFailed"
            witnesses = [item for check in provisional["report"]["report"]["checks"]
                         for item in check.get("body_counterexamples", ())]
            assert witnesses
            for witness in witnesses:
                arguments = witness["arguments"]
                gross = (sum(arguments["unit"] for _ in range(arguments["quantity"]))
                         if node == "checkout" else arguments["gross"])
                member = arguments["member"]
                assert case["gross"][0] <= gross <= case["gross"][1]
                outcome = witness["observed_outcome"]
                assert witness["status"] == ("unconfirmed" if axis == "weaker_guarantee" else "confirmed-source")
                if axis == "stronger_precondition":
                    assert gross == case["gross"][0] and witness["kind"] == "callee-precondition"
                if axis == "changed_error":
                    assert gross == case["edge"] and member and outcome == {"error": "DivisionByZero", "value": None}
                if axis in ("weaker_guarantee", "changed_result_domain"):
                    offered = case["alternate_member"] if axis == "changed_result_domain" else case["member"]
                    rebate = offered if member else case["ordinary"]
                    assert outcome["value"] == (gross - rebate if node == "checkout" else rebate)
            calls["incompatible_tentative_commits_refused"] += 1
    graph_nodes = {"pricing", "checkout", "receipt"} | ({"relay"} if role == "relay" else set())
    baseline = observations["baseline_native"]
    assert set(baseline) == graph_nodes
    for name, archive in baseline.items():
        calls["baseline_native_calls"] += native(case, name, archive)
    candidate = observations["candidate_native"]
    calls["candidate_native_calls"] += native(case, "pricing", candidate, candidate=True)
    if case["axis"] == "changed_error":
        calls["error_provider_abi_refusals"] += "native_abi_refusal" in candidate
        calls["error_provider_outcomes_withheld"] += candidate.get("withheld", 0)
    alternate = observations["identity_only_activation"]
    if equal_contract:
        assert alternate["provider_ids_unchanged"] is True
        assert set(alternate["frozen_clients"]) == graph_nodes - {"pricing"}
        assert set(alternate["native"]) == graph_nodes
        for name, archive in alternate["native"].items():
            assert archive["sha256"] == baseline[name]["sha256"]
            calls["identity_only_native_calls"] += native(case, name, archive)
        for node, activated in alternate["frozen_clients"].items():
            assert activated["dependency_version"] == "3"
            expected = pins["reference"]
            if node == "receipt" and role == "relay":
                former_relay = alternate["frozen_clients"]["relay"]
                expected = {"function": former_relay["edge"]["caller_impl_hash"], "contract": former_relay["caller_contract"]}
            edge = activated["edge"]
            assert (edge["callee_impl_hash"], edge["required_contract_hash"]) == (expected["function"], expected["contract"])
            call = f'call("{expected["function"]}", "{expected["contract"]}", gross, member)'
            source = ("{ let gross = unit * quantity; return gross - " + call + "; }"
                      if node == "checkout" else "{ return " + call + "; }")
            assert activated["caller_body_sha256"] == sha256(source.encode()).hexdigest()
            assert len(activated["caller_contract"]) == 64
        calls["identity_only_graphs"] += 1
        calls["identity_only_frozen_client_activations"] += len(alternate["frozen_clients"])
    else:
        assert alternate is None
    calls["distinct_provider_frozen_caller_refusals"] += len(expected_nodes)
    return calls, statuses


def public():
    ledger = load(HERE.parent / "T05-T06-PROVIDER-REPLAY-01" / "evidence.json")["results"]["native"]
    calls = sum(sample["cases"] for graph in ledger.values()
                for package in graph.values() for sample in package.values())
    assert calls == 1280180
    return {"prior_public_T05_T06_native_calls": calls, "prior_public_replayed_here": False}


def private(root):
    assert stat.S_IMODE(root.stat().st_mode) == 0o700
    manifest = load(root / "frozen.json")
    observations = load(root / "checked.json")
    commitments = load(HERE / "private-commitments.json")
    assert len(manifest) == len(observations) == commitments["cases"] == 10
    assert len({entry["id"] for entry in manifest}) == len({entry["salt"] for entry in manifest}) == 10
    openings, checks, dispositions = {}, Counter(), Counter()
    for entry in manifest:
        case = entry["case"]
        assert case["u"][0] > 2000 and case["gross"][0] > 40000
        counters, statuses = case_audit(case, observations[f'{case["axis"]}/{case["topology"]}'])
        checks.update(counters)
        dispositions.update(statuses)
        salt = bytes.fromhex(entry["salt"])
        assert len(salt) == 32
        payload = compact({k: v for k, v in entry.items() if k != "salt"})
        openings[entry["id"]] = sha256(b"llmlang-t06-case-v1\0" + salt + payload).hexdigest()
    assert openings == commitments["commitments"]
    assert checks["identity_only_graphs"] == 2 and checks["identity_only_frozen_client_activations"] == 5
    assert dispositions["VERIFIED"] == 4 and checks["incompatible_tentative_commits_refused"] == 16
    return {"sealed_cases_audited": len(observations), "private_commitments_opened": len(openings),
            "candidate_self_conformance_verified": len(observations),
            "rebound_diagnostic_verdicts": dispositions, "observations": checks,
            "public_input_overlap": {"quote": False, "receipt_or_provider": False}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=Path)
    args = parser.parse_args()
    result = public()
    if args.private_root:
        result |= private(args.private_root)
    print(json.dumps(result, indent=2, sort_keys=True))

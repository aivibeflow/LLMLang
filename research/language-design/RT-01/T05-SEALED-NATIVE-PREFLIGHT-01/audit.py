"""Independently audit the protected T05 graphs and public ancestry."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import stat


HERE = Path(__file__).resolve().parent


def read(path):
    return json.loads(path.read_bytes())


def integer_span(bound):
    return range(bound[0], bound[1] + 1)


def expected(role, gross, member, policy):
    benefit = ((gross // policy["divisor"]) if member and gross >= policy["member_floor"] else 0)
    paid_rebate = sorted((policy["ordinary"], min(policy["cap"], benefit)))[1]
    if role == "checkout":
        return gross - paid_rebate
    if role.startswith("provider") and policy["form"] == "decision":
        assert paid_rebate in (policy["ordinary"], policy["cap"])
        return paid_rebate == policy["cap"]
    if policy["form"] == "tag":
        return paid_rebate * 4 + (2 if paid_rebate > policy["ordinary"] else 1)
    return paid_rebate


def digest(row):
    return sha256(json.dumps(row, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode("ascii")).hexdigest()


def native(case, record):
    assert set(record["native"]) == {"provider_v1", "provider_v2", "checkout", "receipt"}
    total = 0
    for role, observed in record["native"].items():
        policy = case["prior"] if role == "provider_v1" else case["revised"]
        if role == "checkout":
            samples = ((sum(u for _ in range(q)), member)
                       for u, q, member in product(integer_span(case["u"]), integer_span(case["q"]), (False, True)))
        else:
            samples = product(integer_span(policy["gross"]), (False, True))
        answers = [expected(role, gross, member, policy) for gross, member in samples]
        assert observed["calls"] == len(answers)
        assert observed["sha256"] == digest(answers)
        assert re.fullmatch(r"[0-9a-f]{64}", observed["artifact_sha256"])
        total += len(answers)
    if record["shadow"]:
        assert record["shadow"]["has_required_external_edge"] is False
        assert record["shadow"]["sha256"] == record["native"]["checkout"]["sha256"]
        total += record["shadow"]["calls"]
    return total


def bind(case, record):
    assert record["missing_dependencies"] == {"checkout": "MissingDependency", "receipt": "MissingDependency"}
    old, current = record["providers"]["v1"], record["providers"]["v2"]
    assert old["function"] != current["function"] and old["contract"] != current["contract"]
    assert set(record["clients"]) == {"checkout", "receipt"}
    for role, client in record["clients"].items():
        args = "gross, member"
        helper, contract = re.search(r'call\("([0-9a-f]{64})", "([0-9a-f]{64})", ' + args + r'\)',
                                     client["body"]).groups()
        assert helper == current["function"] == client["call"]["callee_impl_hash"]
        assert contract == current["contract"] == client["call"]["required_contract_hash"]
        assert client["dependency_version"] == "2" and client["stale"]["code"] == "ValidationFailed"
        assert client["starter_published"] == (case["starter"] == "duplicate_local_policy")
        if role == "checkout":
            assert client["body"].startswith("{ let gross = unit * quantity;")
    return 2


def public():
    ledger = read(HERE.parent / "T05-T06-PROVIDER-REPLAY-01" / "evidence.json")["results"]["native"]
    prior_calls = sum(sample["cases"] for graph in ledger.values()
                      for package in graph.values() for sample in package.values())
    assert prior_calls == 1280180
    return {"prior_public_T05_T06_native_calls": prior_calls, "prior_public_replayed_here": False}


def private(root):
    assert stat.S_IMODE(root.stat().st_mode) == 0o700
    prepared = read(root / "frozen.json")
    observations = read(root / "checked.json")
    receipt = read(HERE / "private-commitments.json")
    assert len(prepared) == len(observations) == receipt["cases"] == 10
    assert len({row["salt"] for row in prepared}) == len({row["id"] for row in prepared}) == 10
    opened, calls, edges, shadows, decisions = {}, 0, 0, 0, 0
    for entry in prepared:
        case = entry["case"]
        assert case["u"][0] > 2000
        assert all(case[label]["gross"][0] > 40000 for label in ("prior", "revised"))
        observation = observations[f'{case["axis"]}/{case["starter"]}']
        assert observation["native"]["provider_v1"]["sha256"] != observation["native"]["provider_v2"]["sha256"]
        calls += native(case, observation)
        edges += bind(case, observation)
        shadows += observation["shadow"] is not None
        decisions += case["revised"]["form"] == "decision"
        salt = bytes.fromhex(entry["salt"])
        assert len(salt) == 32
        payload = json.dumps({k: v for k, v in entry.items() if k != "salt"},
                             sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode("ascii")
        opened[entry["id"]] = sha256(b"llmlang-t05-case-v1\0" + salt + payload).hexdigest()
    assert opened == receipt["commitments"] and shadows == 1 and decisions == 2
    alternate_source = read(root / "source-form-control.json")
    assert alternate_source["verification"]["report"]["status"] == "UNSUPPORTED"
    assert alternate_source["commit_refusal"]["code"] == "VerificationFailed"
    return {"native_two_client_graphs_audited": len(observations),
            "private_commitments_opened": len(opened), "exact_external_client_edges": edges,
            "missing_dependencies_refused": edges, "stale_binding_refused": edges,
            "confirmed_bool_provider_cells": decisions, "equivalent_local_shadow_controls": shadows,
            "cold_native_calls_including_shadow": calls,
            "short_circuit_source_refused_without_weakening": True,
            "public_input_overlap": {"quote": False, "provider_or_receipt": False}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=Path)
    args = parser.parse_args()
    result = public()
    if args.private_root:
        result |= private(args.private_root)
    print(json.dumps(result, indent=2, sort_keys=True))

"""Independently check T04 public ancestry and protected native case openings."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import stat


HERE = Path(__file__).resolve().parent


def load(path):
    return json.loads(path.read_bytes())


def inclusive(pair):
    return range(pair[0], pair[1] + 1)


def policy_value(gross, member, policy):
    ordinary = int(gross >= policy["threshold"]) * policy["amount"]
    quotient = divmod(gross + policy["rounding"], policy["divisor"])[0]
    discount = min(quotient, policy["cap"]) if member else 0
    if discount > ordinary or (discount > 0 and discount == ordinary and policy["prefer_member"]):
        return discount, 2
    return ordinary, int(ordinary > 0)


def audit_one(case, record):
    field = case["field"]
    assert [name for name in case["previous"] if case["previous"][name] != case["revised"][name]] == [field]
    witness = case["omission"]
    gross, member = witness["gross"], witness["member"]
    exact = policy_value(gross, member, case["revised"])
    omitted = policy_value(gross, member, case["previous"])
    assert exact != omitted
    correct_code, missing_code = (4 * amount + tag for amount, tag in (exact, omitted))
    assert missing_code == witness["old_code"]
    observed = record["native"]
    assert observed["direct_differences"] == [[gross, member, correct_code, missing_code]]
    assert observed["tie_masked_by_amount_only"] == (exact[0] == omitted[0]) == (field == "prefer_member")
    quote_inputs = list(product(inclusive(case["u"]), inclusive(case["q"]), (False, True)))
    expected_quote_diff = []
    for unit, quantity, owns_membership in quote_inputs:
        if sum(unit for _ in range(quantity)) == gross and owns_membership == member:
            expected_quote_diff.append([unit, quantity, owns_membership,
                                        4 * (gross - exact[0]) + exact[1],
                                        4 * (gross - omitted[0]) + omitted[1]])
    assert bool(expected_quote_diff) == (case["profile"] == "reachable")
    assert observed["quote_differences"] == expected_quote_diff
    assert observed["helper_calls_per_arm"] == 2 * len(inclusive(case["gross"]))
    assert observed["quote_calls_per_arm"] == len(quote_inputs)
    bindings = record["exact_bindings"]
    assert set(bindings) == {"quote", "omission_quote", "quote_probe", "omission_probe"}
    for quote, probe in (("quote", "quote_probe"), ("omission_quote", "omission_probe")):
        for name in (quote, probe):
            body = bindings[name]["source"]
            found, = re.findall(r'call\("([0-9a-f]{64})", "([0-9a-f]{64})", gross, member\)', body)
            assert found == tuple(bindings[name]["edge"][identity] for identity in (
                "callee_impl_hash", "required_contract_hash"))
        for identity in ("callee_impl_hash", "required_contract_hash"):
            assert bindings[quote]["edge"][identity] == bindings[probe]["edge"][identity]
    assert bindings["quote"]["edge"]["callee_impl_hash"] != bindings["omission_quote"]["edge"]["callee_impl_hash"]
    assert bindings["quote"]["edge"]["required_contract_hash"] != bindings["omission_quote"]["edge"]["required_contract_hash"]
    return {"helper_calls": 2 * observed["helper_calls_per_arm"],
            "quote_calls": 2 * observed["quote_calls_per_arm"],
            "quote_visible": bool(expected_quote_diff), "amount_masked": observed["tie_masked_by_amount_only"]}


def public():
    archived = load(HERE.parent / "T04-VARIANT-CALIBRATION-01" / "evidence.json")
    cases = len(archived["rows"])
    calls = cases * 2 * (archived["helper_inputs"] + archived["quote_inputs"])
    assert cases == 10 and calls == 3200840
    return {"prior_public_development_cells": cases, "prior_native_calls": calls,
            "prior_public_replayed_here": False}


def private(root):
    assert stat.S_IMODE(root.stat().st_mode) == 0o700
    protocol = load(HERE / "protocol.json")
    manifest = load(root / "frozen.json")
    observations = load(root / "checked.json")
    sealed = load(HERE / "private-commitments.json")
    assert len(manifest) == len(observations) == sealed["cases"] == 10
    assert len({entry["salt"] for entry in manifest}) == len({entry["id"] for entry in manifest}) == 10
    assert {(entry["case"]["field"], entry["case"]["profile"]) for entry in manifest} == {
        (field, profile) for field, profile in product(protocol["axes"], protocol["profiles"])}
    commitments, counts = {}, []
    for entry in manifest:
        case = entry["case"]
        assert case["u"][0] > 2000 and case["gross"][0] > 40000
        counts.append(audit_one(case, observations[f'{case["field"]}/{case["profile"]}']))
        salt = bytes.fromhex(entry["salt"])
        assert len(salt) == 32
        opening = json.dumps({k: v for k, v in entry.items() if k != "salt"},
                             sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode("ascii")
        commitments[entry["id"]] = sha256(b"llmlang-t04-case-v1\0" + salt + opening).hexdigest()
    assert commitments == sealed["commitments"]
    quote_visible = sum(item["quote_visible"] for item in counts)
    amount_masked = sum(item["amount_masked"] for item in counts)
    assert quote_visible == 5 and amount_masked == 2
    return {"sealed_native_cells_audited": len(counts), "private_commitments_opened": len(commitments),
            "exact_call_bindings_in_candidate_packages": 4 * len(counts),
            "private_native_calls_across_both_arms": {
                role: sum(item[role] for item in counts) for role in ("helper_calls", "quote_calls")},
            "quote_visible_omission_cells": quote_visible, "helper_only_omission_cells": len(counts) - quote_visible,
            "winner_changes_masked_by_amount_only": amount_masked,
            "public_input_overlap": {"quote": False, "direct_helper": False}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=Path)
    args = parser.parse_args()
    result = public()
    if args.private_root:
        result |= private(args.private_root)
    print(json.dumps(result, indent=2, sort_keys=True))

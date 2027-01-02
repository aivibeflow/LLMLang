"""Audit archived public ancestry and restricted T03 case openings independently."""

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


def signature_digest(rows):
    return sha256(json.dumps(rows, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode()).hexdigest()


def expected(case, version, gross, quantity):
    policy = case[version]
    floor, ceiling = policy["gross"]
    if not floor <= gross <= ceiling:
        return None
    direction = policy["shape"]
    if gross < policy["threshold"] or (direction == "band" and gross > policy["upper"]):
        return 0
    candidate = policy["amount"]
    if direction == "tier" and gross >= policy["upper"]:
        candidate = policy["bonus"]
    if direction == "quantity" and quantity >= policy["quantity"]:
        candidate = policy["bonus"]
    return candidate


def ordinal_span(bounds):
    return range(bounds[0], bounds[1] + 1)


def discrepancies(case, record):
    actual = record["native_observation"]
    policy = case["revised"]
    quantity = ordinal_span(case["q"])
    quotes = []
    for u, q in product(ordinal_span(case["u"]), quantity):
        gross = sum(u for _ in range(q))
        corrected, retained = (gross - expected(case, field, gross, q) for field in ("revised", "prior"))
        if corrected != retained:
            quotes.append([u, q, corrected, retained])
    domain = list(product(ordinal_span(policy["gross"]),
                          quantity if policy["shape"] == "quantity" else (quantity[0],)))
    direct = []
    omitted = 0
    for g, q in domain:
        corrected, retained = (expected(case, field, g, q) for field in ("revised", "prior"))
        omitted += retained is None
        if corrected != retained:
            direct.append([g, q, corrected, retained])
    assert direct and bool(quotes) == (case["axis"] != "gross_domain")
    assert actual == {
        "quote_coordinates_per_arm": len(ordinal_span(case["u"])) * len(quantity),
        "reference_helper_calls": len(domain), "omission_helper_calls": len(domain) - omitted,
        "direct_domain_refusals": omitted, "quote_differences": len(quotes),
        "direct_differences": len(direct), "quote_witness_sha256": signature_digest(quotes),
        "direct_witness_sha256": signature_digest(direct),
    }
    return bool(quotes)


def bindings(case, archive):
    links = archive["exact_bindings"]
    assert set(links) == {"quote", "omission_quote", "rebate_probe", "omission_probe"}
    axes = (("quote", "rebate_probe", "revised"), ("omission_quote", "omission_probe", "prior"))
    checks = 0
    for quote, probe, policy in axes:
        call, adapter = links[quote], links[probe]
        for shape, observed in (("quote", call), ("probe", adapter)):
            origin = r"\{ let gross = u \* q; return gross - " if shape == "quote" else r"\{ return "
            operands = ", q" if case[policy]["shape"] == "quantity" else ""
            pattern = (origin + r'call\("([0-9a-f]{64})", "([0-9a-f]{64})", gross' +
                       operands + r"\); \}")
            matched = re.fullmatch(pattern, observed["source"])
            assert matched
            assert matched.groups() == tuple(observed["edge"][name] for name in (
                "callee_impl_hash", "required_contract_hash"))
            checks += 1
        assert call["edge"]["callee_impl_hash"] == adapter["edge"]["callee_impl_hash"]
        assert call["edge"]["required_contract_hash"] == adapter["edge"]["required_contract_hash"]
    return checks


def public():
    predecessor = read(HERE.parent / "T03-DEVELOPMENT-STARTER-01" / "evidence.json")
    assert len(predecessor["cells"]) == 10
    return {"prior_public_development_cells": len(predecessor["cells"]), "prior_public_replayed_here": False}


def private(path):
    assert stat.S_IMODE(path.stat().st_mode) == 0o700
    sealed = read(HERE / "private-commitments.json")
    records = read(path / "frozen.json")
    observations = read(path / "checked.json")
    assert len(records) == len(observations) == sealed["cases"] == 10
    assert len({entry["salt"] for entry in records}) == len({entry["id"] for entry in records}) == 10
    openings, quote_witnesses, exact_bindings, negative_operands = {}, 0, 0, 0
    for entry in records:
        case = entry["case"]
        assert case["u"][0] > 2000
        assert all(case[policy]["gross"][0] > 45000 for policy in ("prior", "revised"))
        archive = observations[f'{case["axis"]}/{case["starter"]}']
        quote_witnesses += discrepancies(case, archive)
        exact_bindings += bindings(case, archive)
        wrong = archive["wrong_operand"]
        if wrong is not None:
            assert '", u);' in wrong["source"]
            assert wrong["verification"]["report"]["report"]["status"] == "REJECTED"
            assert wrong["commit_refusal"]["code"] == "VerificationFailed"
            assert any(row["kind"] == "callee-precondition" for row in wrong["verification"]["failures"])
            negative_operands += 1
        salt = bytes.fromhex(entry["salt"])
        assert len(salt) == 32
        opening = json.dumps({k: v for k, v in entry.items() if k != "salt"},
                             sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode("ascii")
        openings[entry["id"]] = sha256(b"llmlang-t03-case-v1\0" + salt + opening).hexdigest()
    assert openings == sealed["commitments"]
    assert quote_witnesses == 8 and negative_operands == 1
    return {"sealed_native_cells_audited": len(observations), "private_commitments_opened": len(openings),
            "quote_visible_omission_cells": quote_witnesses, "direct_only_omission_cells": 10 - quote_witnesses,
            "exact_call_bindings_in_candidate_packages": exact_bindings, "wrong_operand_refusals": negative_operands,
            "public_input_overlap": {"quote": False, "direct_helper": False}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=Path)
    args = parser.parse_args()
    results = public()
    if args.private_root:
        results |= private(args.private_root)
    print(json.dumps(results, indent=2, sort_keys=True))

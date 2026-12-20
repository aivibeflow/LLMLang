"""Recompute the public control and optionally the restricted case commitments."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import stat


HERE = Path(__file__).resolve().parent


def load(path):
    return json.loads(path.read_bytes())


def canonical(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode("ascii")


def evaluate(u, q, rule):
    """Evaluate the policy without depending on the runner's interval construction."""
    gross = sum(u for _ in range(q))
    on_boundary = int(gross == rule["threshold"]) * int(rule["inclusive"])
    weight = int(q <= rule["qmax"]) * (int(gross > rule["threshold"]) + on_boundary)
    payable_if_eligible = max(rule["floor"], gross - rule["reduction"])
    return gross * (1 - weight) + payable_if_eligible * weight


def check(case, record, stale=False):
    signals = record["observation"]
    coordinates = tuple(product(range(case["u"][0], case["u"][1] + 1), range(case["q"][0], case["q"][1] + 1)))
    discrepancies = []
    for u, q in coordinates:
        current, prior = (evaluate(u, q, case[version]) for version in ("revised", "prior"))
        if current != prior:
            discrepancies.append([u, q, current, prior])
    assert discrepancies
    assert signals["omission_differences"] == len(discrepancies)
    assert signals["selected_quote_differences"] == (len(discrepancies) if stale else 0)
    assert signals["first_witness"] == discrepancies[0]
    assert signals["witness_sha256"] == sha256(canonical(discrepancies)).hexdigest()
    assert signals["coordinates_per_export"] == len(coordinates)
    assert signals["native_calls"] == (3 if stale else 2) * len(coordinates)
    evidence = record["evidence"]
    assert evidence["starter_and_candidate_verify"] == "VERIFIED"
    if stale:
        assert evidence["selected_quote"] == evidence["starter_impl"] != evidence["intended_impl"]
    else:
        assert evidence["selected_quote"] == evidence["intended_impl"] != evidence["starter_impl"]
    return signals


def public():
    protocol = load(HERE / "protocol.json")
    frozen = load(HERE / "public-control.json")
    earlier = load(HERE.parent / "T02-VARIANT-CALIBRATION-01" / "results.json")
    assert len(earlier["rows"]) == 10
    previous_calls = sum(2 * row["observations"]["inputs_per_arm"] for row in earlier["rows"].values())
    assert previous_calls == 800400
    prior_observations = None
    for seed in (37, 91):
        evidence = load(HERE / f"public-{seed}.json")
        assert evidence["server_sha256"] == protocol["server_sha256"]
        assert evidence["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
        correct = check(frozen, evidence["arms"]["threshold/neighbor_revision"])
        stale = check(frozen, evidence["arms"]["stale_binding"], stale=True)
        assert correct["native_calls"] == 18 and stale["native_calls"] == 27
        summaries = {name: evidence["arms"][name]["observation"] for name in evidence["arms"]}
        if prior_observations is not None:
            assert prior_observations == summaries
        prior_observations = summaries
    return {"prior_public_development_cells": len(earlier["rows"]), "prior_native_calls": previous_calls,
            "public_starter_control_replays": 2, "public_additional_calls_per_replay": 45,
            "stale_binding_witnesses_per_replay": stale["selected_quote_differences"],
            "public_first_witness": stale["first_witness"]}


def private(path):
    assert stat.S_IMODE(path.stat().st_mode) == 0o700
    rows = load(path / "frozen.json")
    observations = load(path / "checked.json")
    public_receipt = load(HERE / "private-commitments.json")
    assert len(rows) == len(observations) == public_receipt["cases"] == 10
    assert len({record["salt"] for record in rows}) == len({record["id"] for record in rows}) == 10
    commitments = {}
    for item in rows:
        case = item["case"]
        assert case["u"][0] > 2000
        assert sum(case["prior"][name] != case["revised"][name] for name in case["prior"]) == 1
        case_name = f'{case["axis"]}/{case["starter"]}'
        check(case, observations[case_name])
        salt = bytes.fromhex(item["salt"])
        assert len(salt) == 32
        record = {key: value for key, value in item.items() if key != "salt"}
        commitments[item["id"]] = sha256(b"llmlang-t02-case-v1\0" + salt + canonical(record)).hexdigest()
    assert commitments == public_receipt["commitments"]
    return {"sealed_native_cells_audited": len(observations), "private_commitments_opened": len(commitments),
            "overlap_with_public_input_rectangles": False}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=Path)
    args = parser.parse_args()
    summary = public()
    if args.private_root:
        summary |= private(args.private_root)
    print(json.dumps(summary, indent=2, sort_keys=True))

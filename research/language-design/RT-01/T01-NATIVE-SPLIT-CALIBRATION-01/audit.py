"""Audit public accounting and, under local organizer custody, opening commitments."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import stat


HERE = Path(__file__).resolve().parent


def load(path):
    return json.loads(path.read_text())


def positive_count(low, high):
    return max(0, high - max(1, low) + 1)


def predicted(case):
    lo, hi = case["u"]
    first, last = case["q"]
    width, height = hi - lo + 1, last - first + 1
    domain, values = 0, 0
    axis = case["axis"]
    if axis == "unit_bounds":
        domain = height
    if axis == "minimum_lot":
        domain = width
    if axis == "signed_returns":
        values = positive_count(lo, hi) * max(0, -first)
    if axis == "pack_size":
        values = positive_count(lo, hi) * positive_count(first, last)
    if axis == "max_line":
        values = sum(max(0, hi - max(lo, case["cap"] // q + 1) + 1)
                     for q in range(first, last + 1))
    count = width * height
    return {"reference_calls": count, "omission_calls": count - domain,
            "domain_refusals": domain, "value_differences": values}


def audit_cell(case, result):
    observed = result["observation"]
    counts = predicted(case)
    for key, count in counts.items():
        assert observed[key] == count
    assert counts["domain_refusals"] + counts["value_differences"] > 0
    lo, hi = case["u"]
    first, last = case["q"]
    u, q, reference, omission = observed["first_witness"]
    assert lo <= u <= hi and first <= q <= last
    axis = case["axis"]
    if axis == "unit_bounds":
        assert u == hi and reference == u * q and omission is None
    if axis == "minimum_lot":
        assert q == first and reference == u * q and omission is None
    if axis == "signed_returns":
        assert q < 0 and reference == u * q and omission == -(u * q)
    if axis == "pack_size":
        assert reference == u * q * case["pack"] and omission == u * q
    if axis == "max_line":
        assert reference == case["cap"] < u * q == omission
    assert (result["starter"] is None) == (case["starter"] == "empty")
    if result["starter"]:
        assert result["starter"]["body"] == "{ return u * q + 1; }"
    for subject in result["subjects"].values():
        assert re.fullmatch(r"[0-9a-f]{64}", subject["implementation"])
        assert re.fullmatch(r"[0-9a-f]{64}", subject["contract"])
    return counts


def key(case):
    return f'{case["axis"]}/{case["starter"]}'


def public():
    protocol = load(HERE / "protocol.json")
    cases = load(HERE / "development.json")
    evidence = [load(HERE / f"public-{seed}.json") for seed in (37, 91)]
    splits = []
    for record in evidence:
        assert record["server_sha256"] == protocol["server_sha256"]
        assert record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
        assert set(record["cells"]) == {key(case) for case in cases}
        assert len(record["cells"]) == 10
        totals = Counter()
        for case in cases:
            totals.update(audit_cell(case, record["cells"][key(case)]))
        splits.append(totals)
    assert splits[0] == splits[1]
    artifact_digests_differing = 0
    for identifier in evidence[0]["cells"]:
        first, second = (sample["cells"][identifier] for sample in evidence)
        for record in (first, second):
            assert re.fullmatch(r"[0-9a-f]{64}", record["artifact_sha256"])
        artifact_digests_differing += first["artifact_sha256"] != second["artifact_sha256"]
        for label in ("observation", "subjects"):
            assert first[label] == second[label], (identifier, label)
        if first["starter"]:
            assert first["starter"]["implementation"] == second["starter"]["implementation"]
    return {"development_cells": len(cases), "replays": len(evidence),
            "counts_per_replay": splits[0], "artifact_digests_differing": artifact_digests_differing}


def private(path):
    assert stat.S_IMODE(path.stat().st_mode) == 0o700
    receipt = load(HERE / "private-commitments.json")
    records = load(path / "frozen.json")
    results = load(path / "checked.json")
    assert len(records) == len(results) == receipt["cases"] == 10
    assert len({record["salt"] for record in records}) == len({record["id"] for record in records}) == 10
    private_cases = [record["case"] for record in records]
    controls = load(HERE / "development.json")
    assert len({key(case) for case in private_cases} & {key(case) for case in controls}) == 10
    for confidential in private_cases:
        assert confidential["u"][0] > 2000
        for exposed in controls:
            assert confidential["u"][0] > exposed["u"][1] or exposed["u"][0] > confidential["u"][1]
    checked = {}
    for record in records:
        encoded = json.dumps({name: value for name, value in record.items() if name != "salt"},
                             separators=(",", ":"), sort_keys=True, ensure_ascii=True).encode("ascii")
        salt = bytes.fromhex(record["salt"])
        assert len(salt) == 32
        checked[record["id"]] = sha256(b"llmlang-t01-case-v1\0" + salt + encoded).hexdigest()
        audit_cell(record["case"], results[key(record["case"])])
    assert checked == receipt["commitments"]
    return {"private_commitments_opened": len(checked), "private_controls_audited": len(results),
            "overlap_with_base_or_development_input_rectangles": False}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=Path)
    arguments = parser.parse_args()
    audit = public()
    if arguments.private_root:
        audit |= private(arguments.private_root)
    print(json.dumps(audit, indent=2, sort_keys=True))

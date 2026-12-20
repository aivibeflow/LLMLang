"""Independently review three receipt scopes from the frozen Git tree."""

from collections import Counter, defaultdict
from hashlib import sha256
from itertools import product
import json
from pathlib import Path, PurePosixPath
from statistics import median
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())


def archived(path):
    """Read the exact published bytes instead of using an editable input."""
    return subprocess.check_output(["git", "show", f"{PROTOCOL['baseline']}:{path}"])


def review_t03(evidence):
    """Derive quote reachability and distinguish direct and structural domains."""
    quotes = tuple(product(range(2001), range(1, 21)))
    gross = {price * quantity for price, quantity in quotes}
    direct_extension = set(range(45_001)) - set(range(40_001))
    assert not gross.intersection(direct_extension)
    assert len(quotes) == 40_020 and max(gross) == 40_000
    groups = defaultdict(list)
    for label, row in evidence["cells"].items():
        variant, starter = label.split(":")
        assert row["quote_rows_per_arm"] == len(quotes) and row["max_public_gross"] == max(gross)
        for arm in ("inline", "stale_required"):
            assert row["structure_differences"][arm]["count"] == len(quotes)
            assert row["value_differences"][arm]["count"] == 0
        if variant == "1":
            direct = row["direct_nominal_differences"]
            assert row["reference_direct_inputs"] == len(direct_extension) + 40_001
            assert direct["count"] == len(direct_extension)
            assert direct["first"][0] == min(direct_extension) and direct["last"][0] == max(direct_extension)
            assert row["value_differences"]["missing_change"]["count"] == 0
        groups[variant].append({"starter": starter,
                                "direct_differences": row["direct_nominal_differences"]["count"],
                                "public_differences": row["value_differences"]["missing_change"]["count"]})
    assert set(groups) == set("12345")
    for number, pair in groups.items():
        assert {row["starter"] for row in pair} == {"extract_from_gross_only", "replace_legacy_exact_helper"}
        (direct, public), = {(row["direct_differences"], row["public_differences"]) for row in pair}
        assert direct > 0 and (public > 0) == (number != "1")
    return {"cells": groups, "public_inputs_per_arm": len(quotes), "max_public_gross": max(gross),
            "extension_interval": [min(direct_extension), max(direct_extension)]}


def review_certificate(evidence, artifact):
    """Recompute the matched cache counts and verify proof and query byte scope."""
    archive_dir = PurePosixPath(artifact).parent / "archived"
    phases = {"certificate_check", "encoding", "obligation_generation", "proof_unwrap", "solve_and_export"}
    paired = defaultdict(dict)
    timing = defaultdict(list)
    hashes = {}
    for row in evidence["samples"]:
        case, mode = row["case"], row["mode"]
        assert mode not in paired[case, row["block"]]
        paired[case, row["block"]][mode] = row["receipt"]
        receipt = row["receipt"]
        assert (receipt["solver"], receipt["checker"], receipt["checker_exit"]) == ("unsat", "valid", 0)
        assert row["hit"] == (mode == "warm")
        assert set(row["phases"]) == ({"lookup"} if row["hit"] else phases)
        if mode == "cold":
            wire = archived(archive_dir / (case + ".smt2"))
            proof = archived(archive_dir / (case + ".alethe"))
            hashes[case] = {"query_sha256": sha256(wire).hexdigest(), "proof_sha256": sha256(proof).hexdigest()}
            for key, value in hashes[case].items():
                assert receipt[key] == value
            assert row["artifact_bytes"]["wire"] == len(wire) == 115
            assert row["artifact_bytes"]["proof"] == len(proof) == 148
            timing[case].append(row["phases"]["certificate_check"]["wall_ns"])
    assert len(paired) == 12 and {len(rows) for rows in timing.values()} == {6}
    assert all(set(pair) == {"cold", "warm"} and pair["cold"] == pair["warm"] for pair in paired.values())
    control = evidence["controls"]["prior_overflow"]
    assert not control["eligible_for_receipt"] and control["stdout"] == "holey" and control["exit"] == 0
    for suffix, key in (("smt2", "wire_sha256"), ("alethe", "proof_sha256")):
        original = archived(archive_dir / ("prior_overflow." + suffix))
        assert sha256(original).hexdigest() == control[key]
    assert control["proof_bytes"] == len(original) == 5_207
    assert evidence["controls"]["swapped_positive_proof"]["stdout"] == "invalid"
    return {"complete_pairs": len(paired), "archive_identities": hashes,
            "cold_checker_median_ns": {case: median(values) for case, values in timing.items()},
            "full_overflow_checked_receipt": control["eligible_for_receipt"]}


def review_nominal(first, second):
    """Decode every nibble and independently evaluate the old and proposed owner predicates."""
    results = []
    for evidence in (first, second):
        caller, provider = evidence["caller"], evidence["provider"]
        assert caller["verification"] == provider["report"] == "NO_OBLIGATIONS"
        assert caller["build_verification"] == "unchecked"
        body = caller["canonicalBody"]
        first_admit, consume, second_admit = (body.index("let Some (owner) = region_admit"),
                                            body.index("open_consume (owner)"),
                                            body.index("let Some (replacement) = region_admit"))
        assert first_admit < consume < second_admit
        assert all(row["code"] == "InvalidArguments" for row in provider["refusals"].values())
        assert set(provider["refusals"]) == {"distinct-return", "parameterized-factory"}
        observations = []
        for row in caller["observations"]:
            mode, drift = row["mode"], row["drift"]
            amount = mode + 2
            source, destination = 9 - amount, 4 + amount + drift
            accepted = destination >= 7 and source + destination == 13
            expected = [9, 4, 9, source, destination, int(accepted)]
            expected.extend([source, destination, source] if accepted else [0, 0, 0])
            observed = [(row["packed"] >> (4 * i)) & 15 for i in range(9)]
            assert observed == row["observed"] == expected
            assert row["packed"] >> 36 == 0
            assert row["independent_predicates"] == {"floor_met": destination >= 7,
                                                       "sum_preserved": source + destination == 13}
            observations.append({"mode": mode, "drift": drift, "abi_fields": observed})
        results.append(observations)
    assert results[0] == results[1] and len(results[0]) == 4
    return {"both_seeds": len(results), "matching_abi_observations": sum(map(len, results)),
            "routes_per_seed": dict(Counter("admission" if r["abi_fields"][5] else "refusal" for r in results[0])),
            "observations": results[0]}


def main():
    """Run the three independent interpretations and retain every exact source digest."""
    paths = {item["id"]: item["artifact"] for item in PROTOCOL["subjects"]}
    paths["nominal-repeat"] = paths["nominal"].replace("-37.json", "-91.json")
    raw = {key: archived(path) for key, path in paths.items()}
    sources = {key: json.loads(data) for key, data in raw.items()}
    print(json.dumps({"baseline": PROTOCOL["baseline"],
                      "sources": {key: sha256(data).hexdigest() for key, data in raw.items()},
                      "t03": review_t03(sources["t03"]),
                      "certificate": review_certificate(sources["certificate"], paths["certificate"]),
                      "nominal": review_nominal(sources["nominal"], sources["nominal-repeat"])},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

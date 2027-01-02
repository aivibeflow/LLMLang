"""Check the initial SMT research capability manifest against pinned evidence."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def digest(data):
    return sha256(data).hexdigest()


def pointer(document, path):
    for part in path.split("/")[1:]:
        document = document[part.replace("~1", "/").replace("~0", "~")]
    return document


def verified_artifacts(manifest):
    artifacts = {}
    for name, entry in manifest["artifacts"].items():
        path = (HERE.parent / entry["path_from_rt33"]).resolve()
        require(path.is_relative_to(HERE.parent), f"artifact escapes RT-33: {name}")
        data = path.read_bytes()
        require(digest(data) == entry["sha256"], f"stale artifact bytes: {name}")
        artifacts[name] = json.loads(data)
    return artifacts


def validate_matrix(cohort, bv, division):
    """Check frozen cohort populations and exact finite arithmetic witnesses."""
    counts = {}
    for logic, cases in cohort["cases"].items():
        records = cases["independent_oracle_rows"] if logic == "QF_BV" else cases.values()
        labels = [case["expect"] for case in records]
        counts[logic] = dict(Counter(labels))
    require(counts == cohort["counts"], "frozen cohort counts differ")

    pairs = list(product(range(16), repeat=2))
    require(bv["concrete_pair_order"] == [list(pair) for pair in pairs], "four-bit fixtures differ")
    frozen = cohort["cases"]["QF_BV"]["independent_oracle_rows"]
    require([row["pair"] for row in frozen] == bv["concrete_pair_order"]
            and [row["outcomes"] for row in frozen] == bv["independent_math_oracle_rows"],
            "cohort four-bit outcomes differ")
    require(bv["outcome_order"] == ["signed_add", "unsigned_add", "signed_shift", "unsigned_shift"],
            "unexpected four-bit output order")

    def signed(word):
        return word - 16 if word >= 8 else word

    def bounded(value, minimum, maximum):
        return ["value", value % 16] if minimum <= value <= maximum else ["overflow"]

    for (left, right), expected in zip(pairs, bv["independent_math_oracle_rows"], strict=True):
        actual = [bounded(signed(left) + signed(right), -8, 7), bounded(left + right, 0, 15)]
        if right > 3:
            actual += [["invalid_count"], ["invalid_count"]]
        else:
            actual += [bounded(signed(left) * (2 ** right), -8, 7),
                       bounded(left * (2 ** right), 0, 15)]
        require(expected == actual, f"four-bit outcome differs on {(left, right)}")

    divisions = Counter()
    for (left, right), row in zip(product(range(-8, 8), repeat=2),
                                  division["oracle_rows"], strict=True):
        require((row["left"], row["right"]) == (left, right), "division fixture order differs")
        if right == 0:
            require(row["source"] == "divisionByZero" and row["euclidean"] is None
                    and row["smt_word"] == (1 if left < 0 else 15), "zero-divisor profile differs")
            divisions["divisionByZero"] += 1
        else:
            truncated = abs(left) // abs(right)
            if (left < 0) != (right < 0):
                truncated = -truncated
            require(row["smt_word"] == truncated % 16
                    and 0 <= left - row["euclidean"] * right < abs(right), "division value differs")
            outcome = truncated if -8 <= truncated <= 7 else "overflow"
            require(row["source"] == outcome, "division source guard differs")
            divisions["value" if isinstance(outcome, int) else outcome] += 1
    return {"frozen_queries": sum(sum(cases.values()) for cases in counts.values()),
            "four_bit_add_shift_outcomes": len(pairs) * len(bv["outcome_order"]),
            "division_outcomes": dict(divisions)}


def main():
    data = (HERE / "capabilities.json").read_bytes()
    manifest = json.loads(data)
    require(manifest["version"] == 1 and manifest["status"] == "research_only",
            "unexpected manifest edition")
    artifacts = verified_artifacts(manifest)
    profiles = {profile["id"]: profile for profile in manifest["profiles"]}
    require(len(profiles) == len(manifest["profiles"]) and all(profiles), "duplicate or empty profile")
    for profile in profiles.values():
        require(all(profile[field] for field in ("site", "sorts", "constructors", "closure", "bounds")),
                f"missing capability fields: {profile['id']}")
        require(profile["evidence"] and set(profile["evidence"]) <= set(artifacts),
                f"unresolved profile artifacts: {profile['id']}")

    verified_cases = {}
    for binding in manifest["observed_bindings"]:
        label = binding["id"]
        require(label not in verified_cases and binding["profile"] in profiles,
                f"duplicate or unknown scope: {label}")
        require(binding["artifact"] in profiles[binding["profile"]]["evidence"],
                f"case evidence not bound to its profile: {label}")
        actual = pointer(artifacts[binding["artifact"]], binding["pointer"])
        require(type(actual) is type(binding["expected"]) and actual == binding["expected"],
                f"case observation differs: {label}")
        verified_cases[label] = binding["boundary"]

    for engine in artifacts["projection"]["engines"].values():
        requests = engine["requests"]
        for request in requests.values():
            require(digest(request["wire"].encode()) == request["binding"]["wire_sha256"],
                    "projection wire correspondence differs")
        require(requests["grant"]["binding"]["wire_sha256"] ==
                requests["audit"]["binding"]["wire_sha256"]
                and requests["grant"]["projection"] != requests["audit"]["projection"],
                "expected same-wire control with distinct typed projections")
    for control in artifacts["scalar"]["refusal_controls"].values():
        if "wire" in control:
            require(digest(control["wire"].encode()) == control["sha256"],
                    "scalar refusal wire differs")
    for control in artifacts["array"]["sort_controls"].values():
        require(digest(control["wire"].encode()) == control["sha256"], "array refusal wire differs")

    selection = manifest["experimental_certificate_selection"]
    require(selection["query_profile"] == "cnf_bool_3"
            and set(selection["evidence"]) <= set(profiles["cnf_bool_3"]["evidence"])
            and selection["maximum_proof_bytes"] == 4096 and selection["maximum_actions"] == 64
            and artifacts["lrat_soundness"]["runtime_positive_checks"] ==
                {"unit": "checked", "four": "checked", "implication": "checked"},
            "experimental starter evidence differs")
    require(profiles["scalar_affine_int"]["bounds"]["frozen_queries"] ==
            artifacts["scalar"]["bound_queries"]
            and profiles["typed_array_frame"]["bounds"]["frozen_queries"] ==
            len(artifacts["cohort"]["cases"]["QF_AX"])
            and profiles["checked_bv4"]["bounds"]["word_bits"] ==
            artifacts["bv"]["profile"]["word_bits"]
            and profiles["checked_bv4"]["bounds"]["ordered_pairs_per_matrix"] ==
            artifacts["bv"]["matrix_bound"]["ordered_pairs"],
            "declared bounds differ from observed evidence")
    populations = validate_matrix(artifacts["cohort"], artifacts["bv"], artifacts["division"])
    print(json.dumps({
        "manifest_sha256": digest(data), "verified_profiles": sorted(profiles),
        "verified_artifacts": len(artifacts), "verified_observed_bindings": verified_cases,
        "experimental_certificate_selection": selection["id"], **populations,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

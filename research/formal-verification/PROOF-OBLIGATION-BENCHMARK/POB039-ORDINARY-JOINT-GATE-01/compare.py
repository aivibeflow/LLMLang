"""Independently recompute joint-law and ordinary admission dispositions."""

import argparse
from collections import Counter
import json
from pathlib import Path

FIELDS = ("histogram", "joint_or", "joint_nonzero", "first_only", "marginals_only")


def verify_native(raw):
    """Check exact joint counts and orthogonal failure classes from native outputs."""
    rows = raw["roster"]
    assert len(rows) == 4 ** 4
    assert raw["column_order"] == list(FIELDS)
    histograms = Counter()
    admitted = 0
    independence_without_uniform = 0
    native_cells = 0
    tuples = set()
    control_subjects = {}
    for entry in rows:
        roster = tuple(entry["pairs"])
        assert len(roster) == 4 and all(n in (0, 1, 2, 3) for n in roster) and roster not in tuples
        tuples.add(roster)
        a, b, c, d = (roster.count(label) for label in range(4))
        balanced = a + b == c + d == a + c == b + d == 2
        # In a 2-by-2 contingency table the determinant is zero iff
        # the two normalized joint row vectors factor into the marginals.
        independent = a * d == b * c
        check = (a, b, c, d) == (1, 1, 1, 1)
        assert check == (balanced and independent)
        admitted += check
        independence_without_uniform += independent and not balanced
        expected_count = 4 - a
        first_count = c + d
        assert not check or (expected_count, first_count) == (3, 2)
        expected = [a + 8 * b + 64 * c + 512 * d, expected_count if check else -1,
                    expected_count if check else -1, first_count if check else -1,
                    expected_count if balanced else -1]
        for level in ("O0", "O3"):
            assert entry[f"observed_{level}"] == expected
            native_cells += len(expected)
        reported = entry["oracle"]
        assert reported == {"admitted": check, "uniform": balanced, "independent": independent,
                            "joint": [a, b, c, d], "marginals": [[a + b, c + d], [a + c, b + d]],
                            "or_count": expected_count, "native": expected}
        if balanced:
            histograms[tuple(reported["joint"])] += 1
        if roster in ((0, 1, 2, 3), (0, 0, 3, 3), (1, 1, 2, 2)):
            control_subjects["".join(map(str, roster))] = expected
    assert len(tuples) == 256
    for phase, requested in (("O0", False), ("O3", True)):
        record = raw["native"][phase]
        assert record["artifact_kind"] == "c_shared" and record["optimize"] is requested
    assert raw["native"]["O0"]["snapshot"] == raw["native"]["O3"]["snapshot"]
    assert raw["native"]["O0"]["archive"] != raw["native"]["O3"]["archive"]
    assert admitted == 24
    assert histograms == {(1, 1, 1, 1): 24, (2, 0, 0, 2): 6, (0, 2, 2, 0): 6}
    return {"ordered_rosters": len(tuples), "native_values": native_cells,
            "balanced_joint_histograms": [{"joint": list(key), "rosters": n, "or_count": 4 - key[0]}
                                         for key, n in sorted(histograms.items())],
            "independent_nonuniform": independence_without_uniform, "exact_product_rosters": admitted,
            "named_controls": control_subjects}


def proof_dispositions(data):
    """Compare ordinary false claims and reported proof scopes independently of stdout."""
    accepted = data["accepted"]
    assert (accepted["status"], accepted["commit"]) == ("VERIFIED", "published")
    scopes = {"published": accepted} | data["rejected"]
    for name, expected_joint in (("first_only", [1, 1, 1, 1]), ("marginals_only", [2, 0, 0, 2])):
        refusal = scopes[name]
        assert (refusal["status"], refusal["commit"]) == ("REJECTED", "VerificationFailed")
        observed = refusal["checks"][name]["confirmed_counterexample"]
        assert observed["marginals"] == [[2, 2], [2, 2]]
        assert observed["joint"] == expected_joint and observed["observed"] == 2
        subject, = [row for row in data["roster"] if row["pairs"] == observed["roster"]]
        assert subject["observed_O0"][FIELDS.index(name)] == 2
        original = accepted["scope"][name]["function"]
        stronger = refusal["scope"][name]["function"]
        assert original["canonicalBody"] == stronger["canonicalBody"]
        assert original["providedContractHash"] != stronger["providedContractHash"]
    return {name: {f"{status} {kind}": count for (status, kind), count in sorted(
        Counter((row["status"], row["obligation"]["kind"]) for row in scope["attempts"]).items())}
        for name, scope in scopes.items()}


def main():
    """Check both seed runs and keep their exact artifact IDs separate."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    first, second = (json.loads(path.read_text()) for path in (args.first, args.second))
    for field in ("baseline", "sources", "tool_sha256", "accepted", "rejected", "roster",
                  "body_record_sha256", "initial_body_record_sha256"):
        assert first[field] == second[field]
    assert (first["seed"], second["seed"]) == ("37", "91")
    finite = verify_native(first)
    assert finite == verify_native(second)
    proof = proof_dispositions(first)
    assert proof == proof_dispositions(second)
    print(json.dumps(finite | {"proof_attempts_per_seed": proof, "closed_vcg_08_c3": False},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

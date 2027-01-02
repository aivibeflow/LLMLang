"""Enumerate exact archive selection, candidate reuse and observation scopes."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
CANDIDATES = {"none": None, "A": "A_initial", "B": "B_clean"}
STRATEGIES = ("fresh", "archive_complete", "archive_omitting")


def selected_identity(row):
    """Bind the provisioned byte identity and the archive the compiler consumed."""
    staged = row["compiler"]["linked_static_archives"]
    library, = staged
    return row["input_archive"]["sha256"], library, staged[library]["sha256"]


def observe(reference, candidate):
    """Compare three explicitly distinct finite observation scopes."""
    return {"whole_elf": reference["output"]["elf"] == candidate["output"]["elf"],
            "all_sampled_abi": reference["values"] == candidate["values"],
            "negative_abi_only": reference["values"][0] == candidate["values"][0]}


def decision(reference, candidate, strategy):
    """Compare prospective rules without altering the ordinary Toolchain."""
    if "code" in reference:
        return "selected_input_missing", None
    if strategy == "fresh":
        return "fresh_build", None
    if candidate is None:
        return "fresh_build_needed", None
    if strategy == "archive_complete" and selected_identity(reference) != selected_identity(candidate):
        return "fresh_build_needed", None
    observations = observe(reference, candidate)
    return ("reuse_equal" if observations["whole_elf"] else "reuse_different"), observations


def main():
    """Read a fixed archive and check all finite model cells against independent counts."""
    raw = subprocess.check_output(["git", "show", f"{PROTOCOL['baseline']}:{PROTOCOL['fixture']}"])
    fixture = json.loads(raw)
    rows = fixture["rows"]
    expected_families = {"A_initial": "A", "A_repeat": "A", "A_restored": "A", "A_unselected_archive": "A",
                         "B_clean": "B", "B_warm": "B", "missing": "missing"}
    assert rows.keys() == expected_families.keys()
    assert fixture["inputs"] == [-53, 0, 61]
    unavailable = rows["missing"]
    assert unavailable["code"] == "BuildFailed" and not unavailable["compiler_started"]
    assert not unavailable["output_created"]
    assert fixture["compiler_calls"] == 6
    actions = set()
    for label, family in expected_families.items():
        if family == "missing":
            continue
        row = rows[label]
        reference = rows[CANDIDATES[family]]
        assert selected_identity(row) == selected_identity(reference)
        assert observe(reference, row) == {"whole_elf": True, "all_sampled_abi": True, "negative_abi_only": True}
        assert row["compiler"]["arguments"] == reference["compiler"]["arguments"]
        assert row["values"] == ([17, 11, 11] if family == "A" else [17, 29, 29])
        actions.add(row["projected_action_sha256"])
    assert len(actions) == 1
    a, b = rows["A_initial"], rows["B_clean"]
    assert selected_identity(a) != selected_identity(b)
    assert a["compiler"]["source"] == b["compiler"]["source"]
    assert a["compiler"]["arguments"] == b["compiler"]["arguments"]
    assert a["native_import"] == b["native_import"] and a["output"]["header"] == b["output"]["header"]
    assert a["output"]["elf"] != b["output"]["elf"]

    counts = {name: Counter() for name in STRATEGIES}
    cells = []
    for request, candidate, strategy in product(rows, CANDIDATES, STRATEGIES):
        candidate_row = rows[CANDIDATES[candidate]] if candidate != "none" else None
        outcome, observations = decision(rows[request], candidate_row, strategy)
        counts[strategy][outcome] += 1
        cells.append({"request": request, "selected_family": expected_families[request],
                      "candidate": candidate, "strategy": strategy, "decision": outcome,
                      "observations": observations})

    available = sum(family != "missing" for family in expected_families.values())
    blocked = (len(rows) - available) * len(CANDIDATES)
    expected_counts = {
        "fresh": {"selected_input_missing": blocked, "fresh_build": available * len(CANDIDATES)},
        "archive_complete": {"selected_input_missing": blocked, "reuse_equal": available,
                             "fresh_build_needed": 2 * available},
        "archive_omitting": {"selected_input_missing": blocked, "reuse_equal": available,
                             "reuse_different": available, "fresh_build_needed": available},
    }
    assert counts == expected_counts and len(cells) == 63
    wrong = [row for row in cells if row["decision"] == "reuse_different"]
    assert all(row["observations"] == {"whole_elf": False, "all_sampled_abi": False, "negative_abi_only": True}
               for row in wrong)
    print(json.dumps({"baseline": PROTOCOL["baseline"], "input_sha256": sha256(raw).hexdigest(),
                      "fixture_build_invocations": fixture["compiler_calls"], "scenario_counts": counts,
                      "wrong_reuses_hidden_by_negative_input": len(wrong),
                      "candidate_decisions": cells}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

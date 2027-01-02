"""Independently audit the process outcomes and exact cleanup selection."""

import argparse
from collections import Counter
import json
from pathlib import Path

OUTCOMES = {
    "baseline": {
        "0": (17, 0, [101, 201, 40, 109, 209]),
        "1": (101, 1, [102, 120, 109, 209]),
        "2": (101, 1, [101, 201, 109, 209]),
        "3": (-6, 2, [102, 120]),
    },
    "revised": {
        "0": (17, 0, [101, 201, 40, 109, 209]),
        "1": (17, 0, [102, 202, 40, 109, 209]),
        "2": (101, 1, [101, 201, 109, 209]),
        "3": (101, 1, [102, 202, 109, 209]),
    },
}


def audit(path):
    """Check the anchored trace table without reading construction or observer code."""
    data = json.loads(path.read_text())
    recorded = {}
    summary = {}
    for label, expected in OUTCOMES.items():
        row = data["revisions"][label]
        counts = Counter()
        assert set(row["observations"]) == set(expected)
        for mode, (code, overflows, disposal) in expected.items():
            cell = row["observations"][mode]
            assert cell["returncode"] == code
            assert cell["trace"][:3] == [10, 20, 60 if mode in {"2", "3"} else 31]
            assert cell["trace"][3:] == disposal
            assert cell["diagnostics"] == dict(overflow=overflows, aborting=int(code == -6),
                                                double_panic=int(code == -6))
            counts[code] += 1
        attempt, = row["verification_attempts"]
        assert attempt["status"] == "ASSUMED"
        assert row["verification_report"] == "ASSUMPTIONS_RECORDED"
        assert row["build_verification"] == row["reimport_verification"] == "unchecked"
        summary[label] = dict(counts)
        recorded[label] = (row["build"].pop("snapshot_id"), row["artifact"].pop("sha256"))
    assert recorded["baseline"][0] != recorded["revised"][0]
    assert recorded["baseline"][1] != recorded["revised"][1]
    before = data["revisions"]["baseline"]["subjects"]
    after = data["revisions"]["revised"]["subjects"]
    assert before["owner"] == after["owner"]
    assert before["selected_cleanup"]["interfaceHash"] == after["selected_cleanup"]["interfaceHash"]
    assert before["selected_cleanup"]["implHash"] != after["selected_cleanup"]["implHash"]
    for name in ("event", "inner", "main"):
        assert before["sources"][name] == after["sources"][name]
    old, new = before["sources"]["dispose"]["canonicalBody"], after["sources"]["dispose_revised"]["canonicalBody"]
    assert old.count("self.tag == 2i32") == 1 and old.replace("self.tag == 2i32", "self.tag == 7i32") == new
    return data, summary, recorded


def main():
    """Compare scoped records and keep per-build identities visible."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    first, counts, first_ids = audit(args.first)
    second, replay_counts, second_ids = audit(args.second)
    assert first == second and counts == replay_counts
    print(json.dumps({"per_replay_exit_counts": counts, "first_build_ids": first_ids,
                      "second_build_ids": second_ids, "checked_observations_per_replay": 8}, sort_keys=True))


if __name__ == "__main__":
    main()

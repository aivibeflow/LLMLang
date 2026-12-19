"""Compare what the four RT-02 views can distinguish on the frozen cases."""

import argparse
from collections import defaultdict
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile

BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
ROOT = Path(__file__).resolve().parents[4]
PROTOCOL = Path("research/language-design/RT-02/CONTROLLED-REVIEW-01")
ARMS = ("prompt", "formal", "reconstruction", "expanded")
EXPECTED = {"ELIGIBLE": 4, "DIFFERENT": 9, "UNKNOWN": 6}


def digest(data):
    return sha256(data).hexdigest()


def check_sources():
    paths = tuple(PROTOCOL / name for name in ("study.py", "protocol.json", "dry-run.json"))
    for path in paths:
        recorded = subprocess.check_output(["git", "show", f"{BASE}:{path}"], cwd=ROOT)
        if (ROOT / path).read_bytes() != recorded:
            raise ValueError(f"protocol input changed: {path}")
    return {path.as_posix(): digest((ROOT / path).read_bytes()) for path in paths}


def policy_permits(row):
    """Independent trace oracle derived from the retail policy card."""
    if row["scope"] != "retail":
        return True
    if row["reservation"] == "failed":
        return row["confirmation_s"] is None
    if row["reservation"] == "succeeded":
        when = row["confirmation_s"]
        return when is not None and 0 <= when <= 5
    raise ValueError("complete panel must supply a final reservation outcome")


def panel_differences(packet):
    panel = packet.get("candidate_scenarios", [])
    return [dict(row, expected_by_source=policy_permits(row)) for row in panel
            if row["permitted"] != policy_permits(row)]


def examine(directory):
    inputs = check_sources()
    subprocess.run([sys.executable, "-B", ROOT / PROTOCOL / "study.py", "build", directory],
                   cwd=ROOT, env=os.environ | {"LC_ALL": "C", "PYTHONHASHSEED": "1"},
                   check=True, timeout=90)
    if (directory / "dry-run.json").read_bytes() != (ROOT / PROTOCOL / "dry-run.json").read_bytes():
        raise ValueError("original validation does not reproduce")
    slots = json.loads((directory / "coordinator-key.json").read_bytes())["slots"]
    arms, duplicates = {}, {}
    cases = defaultdict(dict)
    for slot, assignment in slots.items():
        raw = (directory / "packets" / f"{slot}.json").read_bytes()
        assert digest(raw) == assignment["packet_sha256"]
        public = json.loads(raw)
        assert public.pop("slot") == slot
        canonical = json.dumps(public, sort_keys=True, ensure_ascii=False).encode()
        binding = (assignment["arm"], assignment["case"])
        case = {
            "signature": digest(canonical), "answer": assignment["answer"], "reason": assignment["reason"],
            "fixed_panel_available": bool(public.get("candidate_scenarios")),
            "fixed_panel_differences": panel_differences(public),
        }
        if binding in duplicates:
            assert case == duplicates[binding][0]
            duplicates[binding][1].add(assignment["role"])
            duplicates[binding][2] += 1
        else:
            duplicates[binding] = [case, {assignment["role"]}, 1]
        cases[assignment["arm"]][assignment["case"]] = case
    assert all(role == {"domain", "engineering"} and size == 4 for _, role, size in duplicates.values())

    for arm in ARMS:
        by_signature = defaultdict(list)
        for name, row in cases[arm].items():
            by_signature[row["signature"]].append(name)
        totals = {}
        for answer, expected in EXPECTED.items():
            names = sorted(name for name, row in cases[arm].items() if row["answer"] == answer)
            assert len(names) == expected
            pure = [name for name in names
                    if all(cases[arm][peer]["answer"] == answer
                           for peer in by_signature[cases[arm][name]["signature"]])]
            totals[answer] = {"total": expected, "unambiguous_by_view": len(pure), "ambiguous_cases": sorted(set(names) - set(pure))}
        arms[arm] = {"disposition_separation": totals, "unique_visible_views": len(by_signature),
                     "collisions": [
                         sorted(names) for names in by_signature.values() if len(names) > 1
                     ], "cases": dict(sorted(cases[arm].items()))}
    return {
        "checkout_baseline": BASE, "protocol_source_sha256": inputs,
        "python": platform.python_version(), "arm_count": len(ARMS),
        "fixed_cases_per_arm": sum(EXPECTED.values()), "allocated_packets_checked": len(slots),
        "participant_observations": 0, "coordinator_information_excluded": ["slot", "role", "case", "answer", "reason"],
        "results": arms,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    output = parser.parse_args().output.resolve()
    with tempfile.TemporaryDirectory(prefix="packets-", dir=output.parent) as scratch:
        evidence = examine(Path(scratch))
    output.write_text(json.dumps(evidence, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

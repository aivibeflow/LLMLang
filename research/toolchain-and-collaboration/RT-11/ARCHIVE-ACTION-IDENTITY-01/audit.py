"""Recompute scoped RT-11 archive action comparisons from an ordinary build receipt."""

import argparse
from hashlib import sha256
import json
import re
from pathlib import Path


def fingerprint(fields):
    """Identify the versioned, ordered candidate input representation."""
    return sha256(json.dumps(fields, separators=(",", ":"), sort_keys=True).encode()).hexdigest()


def audit(document):
    """Count real artifacts and prove both identity comparisons from stored fields."""
    cases = document["rows"]
    groups = {"A": ("A_initial", "A_repeat", "A_unselected_archive", "A_restored"),
              "B": ("B_warm", "B_clean")}
    expected = {"A": (17, 11, 11), "B": (17, 29, 29)}
    assert len(cases) == 7 and document["inputs"] == [-53, 0, 61]
    assert document["proof"]["status"] == "ASSUMPTIONS_RECORDED"
    assert document["proof"]["foreign_assumption"]["status"] == "ASSUMED"
    action_identities = {}
    established_outputs = {}
    counts = {"compiler_invocations": 0, "native_observations": 0, "missing_archive_refusals": 0}
    for variant, labels in groups.items():
        deliveries = []
        for label in labels:
            row = cases[label]
            assert row["verification"] == "unchecked" and row["optimizer"] is True
            assert tuple(row["values"]) == expected[variant]
            compiler = row["compiler"]
            deliveries.append(row["output"])
            counts["compiler_invocations"] += 1
            counts["native_observations"] += len(row["values"])
            base = {
                "request": document["request"], "compiler": document["tools"]["rustc"],
                "server": document["tools"]["server"], "source": compiler["source"],
                "command": compiler["arguments"], "import": row["native_import"],
            }
            projected = fingerprint(base)
            entry = {"installed_archive": row["input_archive"],
                     "staged_archives": compiler["linked_static_archives"]}
            exact = fingerprint(base | entry)
            assert row["archive_bound_action_sha256"] == exact
            assert row["projected_action_sha256"] == projected
            assert action_identities.setdefault(variant, (projected, exact)) == (projected, exact)
        established_outputs[variant] = deliveries[0]
        assert all(delivery == deliveries[0] for delivery in deliveries)
    missing = cases["missing"]
    assert missing["code"] == "BuildFailed" and missing["message"].startswith("missing C import archive")
    assert not missing["compiler_started"] and not missing["output_created"]
    counts["missing_archive_refusals"] += 1
    assert counts["compiler_invocations"] == document["compiler_calls"]
    projected, exact = zip(action_identities["A"], action_identities["B"], strict=True)
    assert projected[0] == projected[1] and exact[0] != exact[1]
    assert established_outputs["A"]["header"] == established_outputs["B"]["header"]
    assert established_outputs["A"]["elf"] != established_outputs["B"]["elf"]
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("--repeat", type=Path)
    args = parser.parse_args()
    evidence = json.loads(args.receipt.read_text())
    counts = audit(evidence)
    if args.repeat:
        repeated = json.loads(args.repeat.read_text())
        assert audit(repeated) == counts
        for run in (evidence, repeated):
            assert re.fullmatch("[0-9a-f]{64}", run.pop("provider_snapshot"))
        assert evidence == repeated
    print(json.dumps(counts, sort_keys=True))

"""Recompute matched outcomes from the raw ordinary and direct compiler observations."""

import argparse
import json
from pathlib import Path


ORDINARY_PAIRS = {
    "baseline_repeat": ("warm_baseline", "warm_baseline_repeat"),
    "baseline_to_edit": ("warm_baseline", "warm_edited"),
    "edited_repeat": ("warm_edited", "warm_edited_repeat"),
    "edited_fresh": ("warm_edited", "fresh_edited"),
}


def byte_surfaces(left, right):
    """Compare the delivered archive and extracted member payloads by role."""
    return {"archive": left["archive"] == right["archive"]} | {
        role: [row["sha256"] for row in left["members"] if row["role"] == role]
        == [row["sha256"] for row in right["members"] if row["role"] == role]
        for role in ("metadata", "native_code")
    }


def summarize(raw):
    """Extract counts, equality classes and observed captured state from one replay."""
    ordinary = raw["ordinary_builds"]
    negative, = [row for row in raw["initial_fixture_refusal"]["report"]["state_mutation_checks"]
                 if row["status"] == "REJECTED"]
    rows = {}
    for label, row in ordinary.items():
        verification = row["normal_build_verification"]
        rows[label] = {name: verification[name] for name in ("generation", "verdicts", "direct_z3_checks_started")} | {
            "checked_history_rows": sum(verification["verification_runs"][key] for key in ("local_rows", "package_rows")),
            "generated_or_replayed_certificates": sum(verification["certificates"].values()),
            "traced_rustc_invocations": len(row["compiler_journal"]),
            "incumbent": row["incumbent"],
            "build_status": row["ordinary_build_status"],
            "source_sha256": row["compiler"]["source_sha256"],
            "native_states": row["probe"]["states"],
        }
    pairs = {}
    for label, (before, after) in ORDINARY_PAIRS.items():
        left, right = ordinary[before], ordinary[after]
        pairs[label] = byte_surfaces(left, right) | {
            "emitted_source": left["compiler"]["source_sha256"] == right["compiler"]["source_sha256"],
            "linked_probe": left["probe"]["artifact"] == right["probe"]["artifact"],
        }
    controls = raw["path_controls"]
    return {"builds": rows, "ordinary_equalities": pairs, "path_equalities": {
        mode: byte_surfaces(controls[f"{mode}_left"], controls[f"{mode}_right"])
        for mode in ("physical", "remapped")
    }, "published_state_obligations": {
        version: len(row["published_state_obligations"]) for version, row in raw["versions"].items()
    }, "initial_fixture_refusal": {
        "kind": negative["rule_kind"], "before_upper": negative["before"]["upper"],
        "after_upper": negative["after"]["upper"],
    }}


def main():
    """Compare two hash-seed runs while allowing per-invocation physical path digests."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replays", type=Path, nargs="+")
    args = parser.parse_args()
    rows = [summarize(json.loads(path.read_text())) for path in args.replays]
    assert all(row == rows[0] for row in rows[1:]), rows
    print(json.dumps(rows[0], indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

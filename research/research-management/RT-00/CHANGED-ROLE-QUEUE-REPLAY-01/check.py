#!/usr/bin/env python3
"""Replay the historical 24-record traceability queue against exact Git objects."""

import argparse
import json
from pathlib import PurePosixPath
import subprocess
import sys

AUDIT = "548182a67afac67c0403c7bef5a7cd84cff821f0"
RECONCILIATION = "cd99cef56f51d4811b1b1b6010d7f3bfa768e08f"
MOUNTED = "35078012d728f21b054bc90e4715fd7ffc1104f7"
REFRESH = "6ea8f0891190b9c3029a879fd1f7fa61fb84d7b8"
CURRENT = "9681fe4440fd0113485a8b3e98f682af66f91681"
MOVES = [
    ("d37245f80ade33b2d4d5d0186381beadb75620df", "fe229c3215c42d8bded531d77bbef47761ac5770"),
    ("fe229c3215c42d8bded531d77bbef47761ac5770", "1a5972480c22f534dd00b1c99fd57e0db089e4d5"),
    ("2552e7fe8c41348fcaf0165ce77ab1f30c8bf917", "074bd058fe53d580dcdc0f8432e6d727f4412484"),
]
ORIGINAL = "research/RESEARCH-CORPUS-INVENTORY-2026-11-20.json"
MANIFEST = "research/research-management/RESEARCH-CORPUS-INVENTORY-2026-11-20.json"
OTHER_REVIEW = "research/research-management/RT-00/RT-00-B-11-CHANGED-ARTIFACT-ROLES-2026-11-24.json"
FILLED = {
    "RT-00-G-CURRENT-STATUS-AND-EXIT-REPORT-2026-11-21.md": (["PLAN.md §0.1"], [0]),
    "RT-07-SOURCE-OWNED-QUERY-ENVELOPE.md": (["RT-07", "Scenario 34"], [2]),
    "RT-24-GIT-REPLAY-SOURCE-CLOSURE.md": (["RT-24"], [4]),
}

# Each human review names a marker introduced after the thematic refresh.
# The runner checks the marker is present in the reviewed blob, and absent in its predecessor.
REVIEWED_CHANGES = {
    "LLMLang-CONCEPT.md": (
        "The accepted [native verification architecture]",
        "Concept overview with added references to accepted verification architecture decisions.",
    ),
    "SourceQueryEnvelope.lean": (
        "theorem sourceTypedEnvelope_parts",
        "Lean query-envelope module with added wire-name handling and a decomposition theorem.",
    ),
    "lakefile.lean": (
        "LogosValuationBinding, \x60LogosProgramBridge",
        "Lean package build configuration with additional library roots.",
    ),
    "binding_build_benchmark.py": (
        "def _timed_process(",
        "Prototype build benchmark driver with revised subprocess timing.",
    ),
    "README.md": (
        "The [baseline pin audit]",
        "Research entry index with additional audit and research navigation.",
    ),
    "RESEARCH-DEPENDENCY-MAP.md": (
        "### RT-38 X64 extension",
        "Research dependency register with additional dependency and evidence links.",
    ),
    "RESEARCH-SCENARIO-103-REAL-SOLVER-TIMEOUT-ISOLATION.md": (
        "now tests startup timeout, abrupt crash",
        "Scenario 103 evidence summary with an added bounded adversarial-worker recheck reference.",
    ),
    "RESEARCH-SCENARIO-118-ATOMIC-EXECUTION-RELATIONS.md": (
        "The [RMW and fence extension]",
        "Scenario 118 evidence summary with an added read-modify-write and fence extension reference.",
    ),
    "RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md": (
        "[x] **SCW-32",
        "Scenario 34 correspondence report with a scoped checklist update and supporting evidence links.",
    ),
    "RESEARCH-TAXONOMY.md": (
        "## Evidence updates for the active research plan",
        "Research taxonomy with additional routing to evidence for the active plan.",
    ),
    "RT-25-MEMORY-ALLOCATOR-COMPATIBILITY-AND-BENCHMARKING.md": (
        "[The TCMalloc churn benchmark]",
        "RT-25 research report with an added allocator workload and bounded evidence reference.",
    ),
    "RT-27-SPG-REPOSITORY-STORAGE-FORMAT-REQUIREMENTS.md": (
        "## Accepted decision baseline",
        "RT-27 requirements report with an added accepted decision baseline and open evaluation scope.",
    ),
}


def require(condition, context):
    """Abort replay whenever a required evidence relationship fails."""
    if not condition:
        raise SystemExit(f"Evidence mismatch: {context}")


def git(*args):
    """Read an exact repository object or Git tool detail."""
    return subprocess.check_output(["git", *args])


def git_text(*args):
    """Decode UTF-8 Git output for corpus metadata and marker checks."""
    return git(*args).decode("utf-8")


def tree(commit):
    """Enumerate real tracked research blobs and exact sizes without a checkout."""
    entries = {}
    for record in git_text("ls-tree", "-r", "-l", "-z", commit, "--", "research").split("\0"):
        if record:
            metadata, path = record.split("\t", 1)
            mode, object_type, blob, size = metadata.split()
            require(object_type == "blob", (commit, path, object_type))
            entries[path] = {"mode": mode, "blob": blob, "bytes": int(size)}
    return entries


def manifest(commit, path):
    """Read and index an exact historical manifest without silently dropping duplicate rows."""
    raw = json.loads(git("show", f"{commit}:{path}"))
    by_path = {row["path"]: row for row in raw["artifacts"]}
    require(len(by_path) == len(raw["artifacts"]), (commit, "duplicate manifest path"))
    return raw, by_path


def identity_matches(row, entry):
    """Compare recorded Git object identity and byte count, independently of role."""
    return (row["git_blob_sha"], row["size_bytes"]) == (entry["blob"], entry["bytes"])


def compare_index(records, entries):
    """Separate absent records, extra records and stale metadata on common paths."""
    return {
        "entries": len(entries),
        "records": len(records),
        "unlisted_entries": sorted(entries.keys() - records.keys()),
        "entries_absent_from_tree": sorted(records.keys() - entries.keys()),
        "stale_records": sorted(
            path for path in records.keys() & entries.keys()
            if not identity_matches(records[path], entries[path])
        ),
    }


def relocate(queue, move_trees):
    """Follow only unambiguous removals and new same-basename paths at each move."""
    paths = {path: path for path in queue}
    transitions = {path: [] for path in queue}
    for parent, child, before, after in move_trees:
        additions = after.keys() - before.keys()
        for original, old in paths.items():
            require(old in before, (parent, old))
            if old in after:
                continue
            candidates = sorted(
                path for path in additions
                if PurePosixPath(path).name == PurePosixPath(old).name
            )
            require(len(candidates) == 1, (child, old, candidates))
            new = candidates[0]
            paths[original] = new
            transitions[original].append({
                "parent": parent, "child": child,
                "before_path": old, "before_identity": before[old],
                "after_path": new, "after_identity": after[new],
            })
        require(len(set(paths.values())) == len(queue), (child, "non-injective move"))
    return paths, transitions


def check():
    """Reconstruct the queue, validate its disposition, and inspect later drift."""
    prior, prior_rows = manifest(AUDIT, ORIGINAL)
    _, named_label_rows = manifest(prior["revision"], ORIGINAL)
    audit_tree = tree(AUDIT)
    raw_audit_manifest = audit_tree.pop(ORIGINAL)
    comparison = compare_index(prior_rows, audit_tree)
    label_comparison = compare_index(named_label_rows, audit_tree)
    queue = comparison["stale_records"]
    require((len(queue), len(comparison["unlisted_entries"]), len(comparison["entries_absent_from_tree"]))
            == (24, 175, 0), "original reconciliation counts")
    require(label_comparison["stale_records"] == queue and
            len(label_comparison["unlisted_entries"]) == 176, "revision-label control")
    reconciled, reconciled_rows = manifest(RECONCILIATION, ORIGINAL)
    published_tree = tree(RECONCILIATION)
    original_followup = reconciled["current_tree_reconciliation"]
    require(sorted(original_followup["refreshed_existing_paths"]) == queue, "refreshed metadata paths")
    require(sorted(original_followup["stale_record_review"]["paths"]) == queue, "original review queue")
    require(original_followup["stale_record_review"]["count"] == 24, "original queue count")
    reconciliation_blob = git_text("rev-parse", f"{RECONCILIATION}:{ORIGINAL}").strip()
    mounted_tree = tree(MOUNTED)
    require(mounted_tree[MANIFEST]["blob"] == reconciliation_blob, "unchanged mounted manifest")
    move_trees = [(parent, child, tree(parent), tree(child)) for parent, child in MOVES]
    paths, transitions = relocate(queue, move_trees)
    refreshed, refreshed_rows = manifest(REFRESH, MANIFEST)
    refreshed_tree = tree(REFRESH)
    current, current_rows = manifest(CURRENT, MANIFEST)
    current_tree = tree(CURRENT)
    require(refreshed["previous_post_refresh_reconciliation"] == original_followup,
            "historical reconciliation preserved verbatim")
    new_followup = refreshed["current_tree_reconciliation"]
    require(new_followup["archived_manifest_git_blob"] == reconciliation_blob, "archive reference")
    require(sorted(new_followup["refreshed_existing_paths"]) == sorted(paths.values()),
            "thematic recheck matches move replay")
    other = json.loads(git("show", f"{CURRENT}:{OTHER_REVIEW}"))
    other_paths = {row["path"] for row in other["results"]}
    require(len(other_paths) == len(other["results"]) == 95, "separate B.11 cohort")
    records = []
    for original, moved in paths.items():
        older = prior_rows[original]
        corrected = reconciled_rows[original]
        review = refreshed_rows[moved]
        basename = PurePosixPath(moved).name
        require(identity_matches(corrected, published_tree[original]), ("original published correction", original))
        require((published_tree[original] != audit_tree[original]) == (original == "research/README.md"),
                ("publication-time metadata change", original))
        for field in ("category", "traceability", "plan_stages"):
            require(older[field] == corrected[field], ("original role preserved", original, field))
        require(identity_matches(review, mounted_tree[moved]), ("reviewed tree identity", moved))
        require(identity_matches(review, refreshed_tree[moved]), ("published tree identity", moved))
        require(review["category"] == corrected["category"], ("category rechecked", moved))
        require(review["role_recheck"] ==
                "Current title or module entry point, purpose and family reviewed. Claim reruns are tracked independently.",
                ("role review marker", moved))
        if basename in FILLED:
            expected_items, expected_stages = FILLED[basename]
            require(not corrected["traceability"]["items"], ("original empty traceability", original))
        else:
            expected_items = corrected["traceability"]["items"]
            expected_stages = corrected["plan_stages"]
        require(review["traceability"]["items"] == expected_items, ("thematic items", moved))
        require(review["plan_stages"] == expected_stages, ("thematic stages", moved))
        later = current_rows[moved]
        entry = current_tree[moved]
        changed = refreshed_tree[moved] != entry
        require(changed == (basename in REVIEWED_CHANGES), ("later content review coverage", moved))
        for field in ("category", "plan_stages", "role_recheck"):
            require(review[field] == later[field], ("later continuity", moved, field))
        for field in ("items", "confidence"):
            require(review["traceability"][field] == later["traceability"][field],
                    ("later traceability continuity", moved, field))
        observation = None
        if changed:
            marker, purpose = REVIEWED_CHANGES[basename]
            old_bytes = git_text("show", f"{REFRESH}:{moved}")
            new_bytes = git_text("show", f"{CURRENT}:{moved}")
            require(marker not in old_bytes and new_bytes.count(marker) == 1, ("review excerpt", moved))
            line = new_bytes[:new_bytes.index(marker)].count("\n") + 1
            observation = {"introduced_marker": marker, "line": line, "purpose_review": purpose}
        records.append({
            "original_path": original,
            "prior_record_identity": {"blob": older["git_blob_sha"], "bytes": older["size_bytes"]},
            "original_audit_tree_identity": audit_tree[original],
            "reconciliation_publication_tree_identity": published_tree[original],
            "move_edges": transitions[original],
            "reviewed_path": moved,
            "thematic_tree_identity": refreshed_tree[moved],
            "thematic_category": review["category"],
            "traceability_before": corrected["traceability"]["items"],
            "traceability_after": review["traceability"]["items"],
            "plan_stages_after": review["plan_stages"],
            "thematic_traceability_method": review["traceability"]["method"],
            "current_traceability_method": later["traceability"]["method"],
            "current_manifest_identity": {"blob": later["git_blob_sha"], "bytes": later["size_bytes"]},
            "current_tree_identity": entry,
            "current_manifest_metadata_matches_tree": identity_matches(later, entry),
            "changed_after_thematic_recheck": changed,
            "current_role_observation": observation,
            "in_separate_b11_review": moved in other_paths,
        })
    return {
        "schema": "llmlang.rt00.changed-role-queue-replay.v1",
        "runtime": {"git": git_text("--version").strip(), "python": sys.version.split()[0]},
        "sources": {
            "original_audit_tree": AUDIT,
            "manifest_in_audit_tree": raw_audit_manifest,
            "manifest_source_label": prior["revision"],
            "different_manifest_at_source_label": git_text("rev-parse", f"{prior['revision']}:{ORIGINAL}").strip(),
            "original_reconciliation": RECONCILIATION,
            "reconciled_manifest_blob": reconciliation_blob,
            "mounted_manifest_and_thematic_baseline": MOUNTED,
            "thematic_publication": REFRESH,
            "current_checkpoint": CURRENT,
            "current_manifest_label": current["revision"],
            "other_review_at_current_checkpoint": current_tree[OTHER_REVIEW]["blob"],
        },
        "original_comparison": {key: len(value) if isinstance(value, list) else value for key, value in comparison.items()},
        "source_label_control_comparison": {key: len(value) if isinstance(value, list) else value for key, value in label_comparison.items()},
        "historical_non_authoritative_note": original_followup["pending_traceability_review"],
        "counts": {
            "records": len(records),
            "move_edges": [sum(any(edge["child"] == child for edge in row["move_edges"]) for row in records)
                           for _, child in MOVES],
            "records_with_new_traceability": sum(not row["traceability_before"] for row in records),
            "later_changed": sum(row["changed_after_thematic_recheck"] for row in records),
            "later_identity_stale": sum(not row["current_manifest_metadata_matches_tree"] for row in records),
            "overlap_with_95_b11_rows": sum(row["in_separate_b11_review"] for row in records),
        },
        "records": records,
    }


def main():
    """Emit a deterministic JSON receipt or compare it with the stored receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", help="Path to an existing evidence receipt to compare")
    options = parser.parse_args()
    rendered = json.dumps(check(), indent=2, ensure_ascii=False) + "\n"
    if options.verify:
        with open(options.verify, encoding="utf-8") as source:
            require(source.read() == rendered, "stored receipt")
    else:
        print(rendered, end="")


if __name__ == "__main__":
    main()

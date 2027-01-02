"""Reconstruct package and conflict observations from the two archived receipts."""

import argparse
import json
from pathlib import Path

ROLES = {"ancestor": 42, "left": 43, "right": 44}


def summarize(data):
    """Check both tip orientations and recover the exact package relations."""
    assert data["producer_removed"] and data["conflict"]["refs_preserved"] and data["conflict"]["worktree_preserved"]
    assert data["gate_status"] == {role: "VERIFIED" for role in ROLES}
    artifacts = {label: row["artifact"] for label, row in data["histories"].items()}
    old_edge = artifacts["ancestor"]["edge"]
    commits = set()
    packages = {}
    for label, expected in ROLES.items():
        row = data["histories"][label]
        commits.add(row["generation"]["commit"])
        imported = data["cold_imports"][label]
        assert imported["import_status"] == "unchecked" and imported["observed"] == artifacts[label]
        assert imported["alias"] == {"alias": "provider", **{
            key: artifacts[label][key] for key in ("snapshot", "version", "selected", "edge")}}
        assert artifacts[label]["edge"] == old_edge
        assert artifacts[label]["selected_body"] == f"{{ return {expected}; }}"
        assert len(row["files"]) == 47
        runs = artifacts[label]["verification_runs"]
        packages[label] = {"selected_value": expected, "selected_provider": artifacts[label]["selected"],
                           "caller_body": artifacts[label]["caller_body"], "retained_edge": old_edge,
                           "members": len(row["files"]), "import": imported["import_status"],
                           "verification_rows": sorted([r["obligation"], r["remaining_record_sha256"]] for r in runs)}
    assert len(commits) == 3
    for key in ("snapshot", "selected"):
        assert len({artifact[key] for artifact in artifacts.values()}) == 3
    assert data["mapping_joins"] == {label: [label] for label in ROLES}
    for label, refusal in data["incompatible_retargets"].items():
        assert refusal["code"] == "VerificationFailed" and refusal["failure_kinds"] == ["provider-guarantee"]
        assert refusal["required_contract"] == old_edge["required_contract_hash"]
        assert refusal["attempted_callee"] == artifacts[label]["selected"]
        assert refusal["attempted_caller"] != old_edge["caller"]
    assert set(data["incompatible_retargets"]) == {"left", "right"}
    native = data["conflict"]
    blobs = native["mapping_blobs"]
    lr, rl, same = native["attempts"]
    assert [(r["ours"], r["theirs"], r["exit"]) for r in (lr, rl, same)] == [
        ("left", "right", 1), ("right", "left", 1), ("left", "left", 0)]
    assert same["stdout"].strip() == data["histories"]["left"]["generation"]["tree"]
    paths = []
    for attempt in (lr, rl):
        lines = attempt["stdout"].splitlines()
        raw_stages = {}
        conflicts = []
        for line in lines:
            if line.endswith("\tmapping.json"):
                _, oid, stage = line.split("\t", 1)[0].split()
                raw_stages[stage] = oid
            if line.startswith("CONFLICT (content): Merge conflict in "):
                conflicts.append(line.removeprefix("CONFLICT (content): Merge conflict in "))
        assert raw_stages == attempt["mapping_stages"]
        assert raw_stages == {"1": blobs["ancestor"], "2": blobs[attempt["ours"]], "3": blobs[attempt["theirs"]]}
        assert "mapping.json" in conflicts
        paths.append(sorted(conflicts))
    assert paths[0] == paths[1]
    return {"ordinary_cold_imports": len(packages),
            "tracked_blob_checks": sum(row["members"] for row in packages.values()),
            "crossed_mapping_refusals": sum(len(packages) - len(joins) for joins in data["mapping_joins"].values()),
            "native_content_conflicts_per_orientation": len(paths[0]), "native_conflicted_paths": paths[0],
            "ordinary_retarget_refusals": len(data["incompatible_retargets"]), "packages": packages}


def compare(first, second):
    """Check stable observations and locate file-level authoring differences."""
    initial = summarize(first)
    assert initial == summarize(second)
    assert (first["python_seed"], second["python_seed"]) == ("37", "91")
    for field in ("sources_sha256", "server", "archive", "incompatible_retargets", "python", "git"):
        assert first[field] == second[field]
    variations = {}
    for label in ROLES:
        a, b = (data["histories"][label] for data in (first, second))
        assert a["generation"]["commit"] != b["generation"]["commit"]
        assert a["artifact"]["snapshot"] != b["artifact"]["snapshot"]
        assert a["files"].keys() == b["files"].keys()
        variations[label] = sorted(name for name in a["files"] if a["files"][name] != b["files"][name])
    return initial | {"files_changed_between_authors": variations}


def main():
    """Emit a reproducible comparison of the raw ledgers."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(json.loads(args.first.read_text()), json.loads(args.second.read_text())),
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

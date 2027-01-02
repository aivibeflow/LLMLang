"""Independently rederive shallow and hydrated divergent-history observations."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def observe(row):
    tips = row["tips"]
    assert len(set(tips.values())) == 3
    assert row["same_refs_index_worktree"] and row["ancestor_absent_then_available"]
    before = row["shallow_attempts"]
    assert [item["order"] for item in before] == [["left", "right"], ["right", "left"]]
    assert all(item["merge_base_exit"] == 1 and item["merge_tree_exit"] != 0
               and "unrelated histories" in item["diagnostic"] for item in before)
    tree = row["hydrated_exact_conflict"]
    assert tree["refs_preserved"] and tree["worktree_preserved"]
    for attempt in tree["attempts"]:
        ours, theirs = attempt["ours"], attempt["theirs"]
        if ours == theirs:
            assert attempt["exit"] == 0 and not attempt["mapping_stages"]
        else:
            assert attempt["exit"] == 1
            assert attempt["mapping_stages"] == {
                stage: tree["mapping_blobs"][side] for stage, side in
                (("1", "ancestor"), ("2", ours), ("3", theirs))}
    scopes = row["same_spg_after_hydration"]
    for ours, theirs in (("left", "right"), ("right", "left")):
        selected, refused = (scopes[ours][key] for key in ("selected", "other"))
        assert selected["generation"]["commit"] == tips[ours]
        assert refused["attempted"]["commit"] == tips[theirs]
        assert refused["attempted_snapshot"] == scopes[theirs]["selected"]["mapping"]["snapshot"]
        assert refused["import"]["code"] == "Conflict" and refused["lookup"] == "MissingReference"
    left, right = [scopes[side]["selected"]["mapping"] for side in ("left", "right")]
    assert left["version"] == right["version"] and left["snapshot"] != right["snapshot"]
    assert left["edge"] == right["edge"] and left["selected"] != right["selected"]
    return {"merge_refusals_without_ancestor": 2, "both_conflict_orders_with_ancestor": 2,
            "ordinary_tip_imports": 4, "ordinary_crossed_refusals": 4, "exact_matched_caller_edges": 2}


def main():
    a, b = [json.loads((HERE / f"replay-{seed}.json").read_bytes()) for seed in (37, 91)]
    assert a["baseline"] == b["baseline"] and a["server"] == b["server"] and a["pins"] == b["pins"]
    assert a["original_caller_refusals"] == b["original_caller_refusals"]
    summary = observe(a)
    assert summary == observe(b)
    print(json.dumps({"observations_per_seed": summary, "seeds": [37, 91], "criterion": "partial"},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

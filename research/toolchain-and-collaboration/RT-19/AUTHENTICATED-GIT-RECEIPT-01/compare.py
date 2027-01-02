"""Recompute exact authenticated Git recovery and fresh Toolchain import comparisons."""

import argparse
from hashlib import sha256
import json
from pathlib import Path

from check import BRANCH, RECEIPT

HERE = Path(__file__).resolve().parent


def observations(row, bodies, phase):
    expected = "1.0.0" if phase == "old" else "2.0.0"
    for name, evidence in row.items():
        git, spg = evidence["git_source"], evidence["spg"]
        assert git["helper"] == spg["helper"] == bodies[f"{name}_{phase}"]["canonicalBody"]
        assert git["main"] == spg["main"] and spg["version"] == expected
        pins = {"dependency": expected} if name == "consumer" else {}
        assert git["dependencies"] == spg["manifest"]["dependencies"] == pins
    return {name: value["git_source"]["snapshot"] for name, value in row.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ledger", type=Path, default=HERE / "replay.json")
    parser.add_argument("--bodies", type=Path, default=HERE.parent / "TRACKED-IMPORT-RESTART-01/bodies.json")
    args = parser.parse_args()
    raw = json.loads(args.ledger.read_bytes())
    source = args.bodies.read_bytes()
    assert sha256(source).hexdigest() == raw["pins_sha256"][
        "research/toolchain-and-collaboration/RT-19/TRACKED-IMPORT-RESTART-01/bodies.json"]
    bodies = json.loads(source)
    assert set(raw["fixtures"]) == {"37", "91"}
    for seed, fixture in raw["fixtures"].items():
        histories = fixture["commits"]
        assert len(set(histories.values())) == 3
        left, right = (fixture["strategies"][name] for name in ("branch", "branch_and_receipt"))
        for route in (left, right):
            assert route["reply_exit"] != 0
            assert route["cut"] == {"role": "publisher", "event": "stock receive-pack returned before TCP close",
                                    "backend_exit": 0, "sent_response_bytes": 0}
            assert (route["retired_publisher"], route["observer_write_denied"]) == (401, 403)
            assert route["reader_stock_push_refused"]
        assert left["first_remote_refs"] == {BRANCH: histories["fresh"]}
        assert right["first_remote_refs"] == left["first_remote_refs"] | {RECEIPT: histories["fresh"]}
        assert left["final_remote_refs"] == {BRANCH: histories["moved"]}
        assert right["final_remote_refs"] == left["final_remote_refs"] | {RECEIPT: histories["fresh"]}
        assert left["exact_recovered_target"] is None and right["exact_recovered_target"] == histories["fresh"]
        before, after = [row["fresh_catalog_imports"] for row in (left, right)]
        assert set(before) == {"current"} and set(after) == {"current", "selected"}
        assert before["current"] == after["current"]
        assert set(observations(before["current"], bodies[seed], "old").values()).isdisjoint(
            observations(after["selected"], bodies[seed], "fresh").values())
    print(json.dumps({"fixtures": 2, "real_remote_lost_replies": 4, "retired_publishers_401": 4,
                      "observer_receive_pack_403_after_restart": 4, "reader_stock_push_refusals": 4, "branch_only_unresolved": 2,
                      "branch_receipt_exact_recovered_and_imported": 2, "current_git_tree_imports": 4},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

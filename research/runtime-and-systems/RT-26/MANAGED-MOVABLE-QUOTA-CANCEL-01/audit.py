"""Reconcile maintained fixture control, worker identity and logical quota traces."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
import re


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
ROWS = {
    "movable": ("A_SOURCE", "A_DEST", "B_DENIED", "A_DELIVERY", "A_DUPLICATE", "A_SETTLED",
                "B_OLD_DENIAL", "B_DELIVERY", "FINAL"),
    "pinned": ("A_SOURCE", "B_DENIED", "ACK", "B_DENIED_AGAIN", "A_SETTLED",
               "B_OLD_DENIAL", "B_DELIVERY", "FINAL"),
    "scope": ("A_SOURCE", "A_DEST", "OFFLOAD_UNAVAILABLE", "NEVER_STARTED", "FINAL"),
}


def parse(trace):
    events = {arm: {} for arm in ROWS}
    for index, raw in enumerate(trace):
        route, arm, step, worker, *numbers = raw.split(",")
        assert arm in events and step not in events[arm]
        assert re.fullmatch(r"ThreadId\([1-9][0-9]*\)", worker)
        values = tuple(map(int, numbers))
        assert len(values) == (5 if route == "RT26" else 1)
        events[arm][step] = {"index": index, "worker": worker, "values": values, "route": route}
    return events


def reconcile(rows, arm):
    task_rows = {step: data for step, data in rows.items() if data["route"] == "RT26"}
    providers = {step: data for step, data in rows.items() if data["route"] == "WORKER"}
    assert tuple(task_rows) == ROWS[arm]

    a_source = rows["A_SOURCE"]["worker"]
    if arm == "scope":
        assert not providers
        a_dest = rows["A_DEST"]["worker"]
        assert a_source != a_dest and all(rows[key]["worker"] == a_dest for key in (
            "OFFLOAD_UNAVAILABLE", "NEVER_STARTED"))
        assert rows["FINAL"]["worker"] not in (a_source, a_dest)
        assert all(entry["values"] == (0, 0, 0, 0, 0) for entry in task_rows.values())
        return {"provider_returned_bytes": 0, "delivered_bytes": 0, "delivered_operations": 0,
                "held_after_ack": None, "three_byte_capacity_denials": 0,
                "distinct_poll_workers": 2, "ordinary_offload_refused": True,
                "replayed_invocation_state": "NeverStarted"}

    assert tuple(providers) == ("A_BEGIN", "A_END", "B_BEGIN", "B_END")
    assert [record["values"][0] for record in providers.values()] == [0, 2, 0, 3]
    assert providers["A_BEGIN"]["worker"] == providers["A_END"]["worker"]
    assert providers["B_BEGIN"]["worker"] == providers["B_END"]["worker"]
    assert rows["B_DENIED"]["index"] < providers["A_END"]["index"] < rows["A_SETTLED"]["index"]
    assert rows["B_OLD_DENIAL"]["index"] < providers["B_BEGIN"]["index"] < rows["B_DELIVERY"]["index"]
    if arm == "movable":
        a_dest = rows["A_DEST"]["worker"]
        assert a_source != a_dest
        assert a_dest == rows["A_DELIVERY"]["worker"] == rows["A_DUPLICATE"]["worker"]
        assert a_dest == rows["B_DELIVERY"]["worker"]
        assert a_source == rows["B_DENIED"]["worker"] == rows["B_OLD_DENIAL"]["worker"]
        assert all(data["worker"] not in (a_source, a_dest) for data in providers.values())
    else:
        assert {entry["worker"] for entry in task_rows.values()} == {a_source}
        assert all(data["worker"] != a_source for data in providers.values())
        assert rows["B_DENIED"]["index"] < rows["ACK"]["index"] < rows["B_DENIED_AGAIN"]["index"] < providers["A_END"]["index"]

    spent, operations = 0, 0
    for step, entry in task_rows.items():
        held, provider_calls = 0, 0
        if step in ("B_DENIED", "ACK", "B_DENIED_AGAIN"):
            held, provider_calls = 3, 1
            assert 5 - held - spent < 3
        if step in ("A_DELIVERY", "B_DELIVERY"):
            event = "A_END" if step == "A_DELIVERY" else "B_END"
            spent += providers[event]["values"][0]
            operations += 1
        if step in ("A_DELIVERY", "A_DUPLICATE", "A_SETTLED", "B_OLD_DENIAL"):
            provider_calls = 1
            assert 5 - spent >= 3
        if step in ("B_DELIVERY", "FINAL"):
            provider_calls = 2
        assert entry["values"] == (held, spent, spent, operations, provider_calls), (arm, step, entry)
    return {"provider_returned_bytes": sum(providers[step]["values"][0] for step in ("A_END", "B_END")),
            "delivered_bytes": spent, "delivered_operations": operations,
            "held_after_ack": rows["ACK"]["values"][0] if arm == "pinned" else None,
            "three_byte_capacity_denials": 2 if arm == "pinned" else 1,
            "distinct_poll_workers": 1 if arm == "pinned" else 2, "ordinary_offload_refused": False,
            "replayed_invocation_state": "Denied(Capacity)"}


def contradict(events):
    """Make the observer reject each one-field falsifier independently."""
    early_refund = deepcopy(events["pinned"])
    fields = early_refund["ACK"]["values"]
    early_refund["ACK"]["values"] = (0, *fields[1:])
    wrong_worker = deepcopy(events["movable"])
    for step in ("A_BEGIN", "A_END"):
        wrong_worker[step]["worker"] = wrong_worker["A_DEST"]["worker"]
    double_delivery = deepcopy(events["movable"])
    fields = double_delivery["A_DUPLICATE"]["values"]
    double_delivery["A_DUPLICATE"]["values"] = (fields[0], 4, 4, 2, fields[4])
    for arm, changed in (("pinned", early_refund), ("movable", wrong_worker), ("movable", double_delivery)):
        try:
            reconcile(changed, arm)
        except AssertionError:
            continue
        raise AssertionError(f"accepted a contradictory {arm} trace")


def check_readout(path):
    result = json.loads(path.read_bytes())
    assert result["server_sha256"] == PROTOCOL["server_sha256"]
    assert result["source_baseline"] == PROTOCOL["baseline"]
    assert set(result["optimization"]) == {"0", "3"}
    options = {}
    for optimization, observed in result["optimization"].items():
        assert observed["fixture_exit"] == 0
        events = parse(observed["trace"])
        options[optimization] = {arm: reconcile(rows, arm) for arm, rows in events.items()}
        contradict(events)
    assert options["0"] == options["3"]
    return options["0"], result["package_identities"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replays", nargs="+", type=Path)
    args = parser.parse_args()
    replay_summary = [check_readout(path) for path in args.replays]
    assert all(pair == replay_summary[0] for pair in replay_summary)
    print(json.dumps({"per_run": replay_summary[0][0], "package_identities": replay_summary[0][1],
                      "replays": len(replay_summary), "optimization_levels_per_replay": 2,
                      "contradiction_controls_per_run": 3},
                     indent=2, sort_keys=True))

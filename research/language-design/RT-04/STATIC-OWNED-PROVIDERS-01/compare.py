"""Cross-check each archived receipt against an independent finite state oracle."""
import json
from pathlib import Path
import sys


def state(record, prefix):
    return tuple(record[".".join(prefix + [name])] for name in ("lower", "upper"))


def legal(pair):
    return 0 <= pair[0] <= pair[1] <= 2


def simulate(pair, writes):
    steps = []
    lower, upper = pair
    for field, value in writes:
        if field == "upper":
            upper = value
        else:
            lower = value
        steps.append((lower, upper))
    return steps


def compare(path):
    receipt = json.loads(path.read_text())
    for layout, cell in receipt["layouts"].items():
        prefix = [] if layout == "flat" else ["cell"]
        assert cell["published_copy_policy"] == ("copyable" if prefix else "forbidden")
        candidates = [(low, high) for low in range(3) for high in range(3) if legal((low, high))]
        assert len(candidates) == 6
        pilot = cell["pilot_failure"]
        suspected = [entry for entry in candidates if not all(map(legal, simulate(entry, [("upper", 1)])))]
        assert state(pilot["before"], prefix) in suspected == [(2, 2)]
        assert state(pilot["after"], prefix) == (2, 1)
        failed_order = cell["invalid_order"]["evidence"]
        invalid = [entry for entry in candidates
                   if not all(map(legal, simulate(entry, [("lower", 2), ("upper", 2)])))]
        before = state(failed_order["before"], prefix)
        assert before in invalid and state(failed_order["after"], prefix) == (2, before[1])
        assert cell["invalid_order"]["still_openable"] == cell["snapshots"][1]
        assert cell["invalid_order"]["published_files_unchanged"]
        assert cell["invalid_order"]["provider"] == cell["providers"][1]
        assert prefix + ["lower"] == failed_order["write"]
        assert cell["authored_owned_transition"]["status"] == "UNSUPPORTED"
        assert cell["authored_owned_transition"]["proof"]

        if prefix:
            denied = cell["embedded_move_only_refusals"]
            assert [case["body"] for case in denied] == ["pilot_v1", "v1", "v2"]
            for case in denied:
                assert case["status"] == "UNSUPPORTED"
                assert {row["kind"] for row in case["rows"]} == {"state_contract"}
                assert len(case["rows"]) == 5
        else:
            assert cell["embedded_move_only_refusals"] == []

        for index, writes in enumerate([[("upper", 2)], [("upper", 2), ("lower", 2)]]):
            assert all(all(map(legal, simulate(entry, writes))) for entry in candidates)
            expected_paths = [prefix + [name] for name, _ in writes]
            rows = cell["mutation_proofs"][index]
            assert all(row["status"] == "VERIFIED" and row["reads"] == [] for row in rows)
            assert {row["struct_impl_hash"] for row in rows} == {cell["structures"]["open"]}
            assert {row["implementation_hash"] for row in rows} == {cell["providers"][index]}
            exit_row, = [row for row in rows if row["check_boundary"] == "operation_exit"]
            assert exit_row["writes"] == expected_paths
            write = sorted((row for row in rows if row["check_boundary"] == "write"), key=lambda row: row["step"])
            assert [row["write"] for row in write] == expected_paths
            constructors = cell["construction_proofs"][index]
            assert {row["struct_impl_hash"] for row in constructors} == {
                cell["structures"]["open"], cell["structures"]["settled"]
            }
            assert all(row["status"] == "VERIFIED" for row in constructors)
            initial = (0, 0)
            endpoint = simulate(initial, writes)[-1]
            target = [*initial, *endpoint, int(endpoint == (2, 2))]
            matches = [row for row in cell["native"] if row["version"] == str(index + 1)]
            assert [(row["optimize"], row["observation"]) for row in matches] == [
                (False, target), (True, target)
            ]
        native_controls = cell["native"][2]
        assert native_controls["settled_receiver"]["codes"] == ["E0308"]
        if not prefix:
            assert native_controls["source_reuse"]["codes"] == ["E0382"]
        del cell["snapshots"], cell["invalid_order"]["still_openable"]
        for row in cell["native"]:
            del row["artifact_sha256"]
    return receipt


if __name__ == "__main__":
    first, second = map(Path, sys.argv[1:])
    assert compare(first) == compare(second), "The replay changed outside the recorded snapshot and library digests."
    print("Both orderings match the independent finite oracle, scope separation and exact refusal checks.")

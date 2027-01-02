"""Independently validate timing denominators and summarize paired observations."""

import argparse
import json
from pathlib import Path
from statistics import median


SCOPE = (
    "initial_start", "uninterrupted_commit", "recover_unpublished_start",
    "recover_published_start", "auth_before", "auth_after",
)
ALL_STEPS = set(SCOPE) | {"instrumented_pending_start", "instrumented_published_start"}
BACKENDS = ("json", "sqlite")


def analyze(raw):
    cases = raw["cases"]
    assert raw["failures"] == [] and raw["unit"] == "ns"
    assert raw["order_seed"] == 1904 and raw["expected_pairs"] == 5
    assert len(cases) == 12
    for row in cases:
        assert set(row["timing_ns"]) == ALL_STEPS
        assert all(type(value) is int and value > 0 for value in row["timing_ns"].values())
        assert row["expected_oracle_matched"]
        assert row["before_after_authorization_http_status"] == [401, 401]
        assert row["process_exit_status"] == [-9, -9]
        assert row["ordinary_files"] == 47 and row["ordinary_files_equal_to_recovered"] == 43
        assert row["early_defers_export"] and row["late_recovers_already_exported"]
        assert row["late_recovered_exact_bytes"] and row["stale_edit"] == "StaleRevision"
        assert row["competing_workspace"] == row["external_destination"] == "Conflict"
    groups = {}
    positions = []
    for pair in range(6):
        rows = sorted((x for x in cases if x["pair"] == pair), key=lambda x: x["position"])
        assert len(rows) == 2 and {x["backend"] for x in rows} == set(BACKENDS)
        assert [x["position"] for x in rows] == [0, 1]
        assert all(x["warmup"] == (pair == 0) for x in rows)
        if pair:
            positions.append(rows[0]["backend"])
            groups[pair] = {row["backend"]: row["timing_ns"] for row in rows}
        else:
            assert [row["backend"] for row in rows] == ["sqlite", "json"]
    assert positions.count("json") == 3 and positions.count("sqlite") == 2
    scopes = {}
    for name in SCOPE:
        json_values = [rows["json"][name] for rows in groups.values()]
        sqlite_values = [rows["sqlite"][name] for rows in groups.values()]
        delta = [s - j for s, j in zip(sqlite_values, json_values, strict=True)]
        scopes[name] = {
            "json": {"median": median(json_values), "min": min(json_values), "max": max(json_values)},
            "sqlite": {"median": median(sqlite_values), "min": min(sqlite_values), "max": max(sqlite_values)},
            "sqlite_minus_json": {"paired_median": median(delta), "min": min(delta), "max": max(delta)},
            "pairs_faster_json": sum(value > 0 for value in delta),
            "pairs_faster_sqlite": sum(value < 0 for value in delta),
            "paired_deltas_ns": delta,
        }
    return {
        "unit": "ns",
        "measured_cells": 10,
        "matched_pairs": 5,
        "warmup_cells": 2,
        "measured_process_exits": 20,
        "measured_401_count": 20,
        "measured_uninterrupted_commits": 10,
        "measured_backend_first": positions,
        "observed_spans": scopes,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    result = analyze(json.loads(args.raw.read_bytes()))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    assert __debug__
    main()

"""Independently recompute the tracked restart oracle and paired duration observations."""

import argparse
from collections import Counter
from hashlib import sha256
from html import escape
import json
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
ROUTES = ("http", "mcp-stdio")
STORES = ("json", "sqlite")
LABELS = {
    "initial_ready": "Empty daemon ready",
    "old_first": "First old imports",
    "old_repeat": "Repeated old imports",
    "external_checkout": "External Git checkout",
    "restart_ready": "Retained catalog ready",
    "workspace_recovery": "Read both workspaces",
    "authorized_stale": "Authorized stale refusal",
    "recovered_fresh": "Refresh imports after restart",
    "clean_fresh": "Fresh imports in empty process",
    "restart_frontend": "Reopened frontend",
}


def expect_semantics(fixture, bodies):
    """Reconstruct the checked Git and SPG identities and recovered snapshot scope."""
    old, fresh, row = (fixture[key] for key in ("git_old", "git_fresh", "shared_semantic_oracle"))
    assert not old["status"] and not fresh["status"]
    assert old["files"].keys() == fresh["files"].keys() and len(old["files"]) == 94
    assert old["head"] != fresh["head"] and old["tree"] != fresh["tree"]
    for phase, checkout in (("before", old), ("after", fresh)):
        assert row[f"git_{phase}"] == {key: checkout[key] for key in ("head", "tree")}
        for item in checkout["files"].values():
            assert bool(int(item["mode"], 8) & 0o100) == (item["git_mode"] == "100755")
    assert row["initial"] == row["warm"] and row["refreshed"] == row["clean_fresh"]
    expected = set()
    for phase, packages in (("1.0.0", row["initial"]), ("2.0.0", row["refreshed"])):
        for name, observed in packages.items():
            git, spg = observed["git_source"], observed["spg"]
            external = {"dependency": phase} if name == "consumer" else {}
            assert git["dependencies"] == spg["manifest"]["dependencies"] == external
            key = "old" if phase == "1.0.0" else "fresh"
            assert git["helper"] == spg["helper"] == bodies[f"{name}_{key}"]["canonicalBody"]
            assert git["main"] == spg["main"]
            expected.add((name, phase, git["snapshot"]))
    assert {(item["name"], item["version"], item["snapshot_id"]) for item in row["inventory"]} == expected
    for name in ("consumer", "dependency"):
        assert row["old_after_restart"][name] == row["initial"][name]["spg"]
        assert row["initial"][name]["git_source"]["snapshot"] != row["refreshed"][name]["git_source"]["snapshot"]
    left, right = (row["workspaces_before"][key] for key in ("edited", "sibling"))
    assert row["workspaces_before"] == row["workspaces_after"]
    assert left["revision"] == 1 and right["revision"] == 0 and left["base"] == right["base"]
    assert left["spg"]["helper"] == bodies["local_edit"]["canonicalBody"]
    assert right["spg"]["helper"] == bodies["consumer_old"]["canonicalBody"]
    assert row["stale"]["code"] == "StaleRevision" and row["stale"]["message"] == "current revision is 1"
    assert row["clean_absent"] == ["MissingReference", "MissingReference"]
    return row


def imported(rows, expected):
    """Sum only two exact matched import RPCs and check each returned snapshot."""
    calls = [row for row in rows if row["method"] == "import_package"]
    assert len(calls) == 2 and all(row["code"] is None and row["ns"] > 0 for row in calls)
    target = {item["git_source"]["snapshot"] for item in expected.values()}
    assert {call["snapshot_id"] for call in calls} == target
    return sum(row["ns"] for row in calls)


def extract(cell, semantic):
    """Derive metrics, persistent record checks and actual authorization dispositions."""
    clocks = cell["clocks"]
    record = cell["store_snapshots"]
    assert cell["three_distinct_daemon_processes"]
    assert set(cell["endpoint_modes"].values()) == {"0600"}
    assert record["before"]["canonical_state_sha256"] == record["on_restart"]["canonical_state_sha256"]
    assert [(record[key]["snapshots"], record[key]["workspaces"]) for key in ("before", "after", "clean")] == [(2, 2), (4, 2), (2, 0)]
    assert all(not row["pending"] for row in record.values())
    gates = cell["authorization"]
    assert {key: set(gates[key]) for key in gates} == {
        "initial": {"missing", "unrelated"}, "restarted": {"missing", "retired"}, "clean": {"missing", "different_daemon"}}
    assert all(item["status"] == 401 and item["elapsed_ns"] > 0 for stage in gates.values() for item in stage.values())
    stale, = [row for row in clocks["recovered_calls"] if row["method"] == "apply_change_set"]
    assert stale["code"] == "StaleRevision"
    missing = [row for row in clocks["clean_calls"] if row["code"]]
    assert [row["code"] for row in missing] == semantic["clean_absent"]
    result = {name: clocks[key] for name, key in (
        ("initial_ready", "initial_ready_ns"), ("external_checkout", "external_checkout_ns"),
        ("restart_ready", "restart_ready_ns"), ("workspace_recovery", "recover_both_workspaces_ns"),
        ("restart_frontend", "recovered_open_ns"))}
    for label, call_group, phase in (
        ("old_first", "initial_calls", "initial"), ("old_repeat", "warm_initial_calls", "initial"),
        ("recovered_fresh", "recovered_calls", "refreshed"), ("clean_fresh", "clean_calls", "refreshed"),
    ):
        result[label] = imported(clocks[call_group], semantic[phase])
    result["authorized_stale"] = stale["ns"]
    assert set(result) == set(LABELS) and min(result.values()) > 0
    return result


def describe(values):
    """Compute descriptive bounds with each actual paired sample retained."""
    return {"median_ns": median(values), "min_ns": min(values), "max_ns": max(values)}


def summarize(raw, bodies):
    """Aggregate matched cells within each frontend and retain full 401 counts."""
    results = {route: [] for route in ROUTES}
    storage = {store: Counter() for store in STORES}
    modes = Counter()
    assert set(raw["fixtures"]) == {"37", "91"}
    for fixture, rows in raw["fixtures"].items():
        semantic = expect_semantics(rows, bodies[fixture])
        assert len(rows["pairs"]) == 4
        for route in ROUTES:
            pairs = [pair for pair in rows["pairs"] if pair["route"] == route]
            assert [pair["repeat"] for pair in pairs] == [1, 2]
            assert {tuple(pair["order"]) for pair in pairs} == {STORES, STORES[::-1]}
            for pair in pairs:
                cells = {store: extract(pair["cells"][store], semantic) for store in STORES}
                results[route].append({"fixture": int(fixture), "repeat": pair["repeat"], "order": pair["order"], "times_ns": cells})
                for store in STORES:
                    state = pair["cells"][store]["store_snapshots"]
                    storage[store].update({key: value["file_bytes"] for key, value in state.items()})
                    modes.update((store + "_" + state["before"]["file_mode"],))
    spans = {}
    for route, data in results.items():
        spans[route] = {}
        for span in LABELS:
            left, right = [[sample["times_ns"][store][span] for sample in data] for store in STORES]
            paired = [r - l for l, r in zip(left, right, strict=True)]
            spans[route][span] = {"json": describe(left), "sqlite": describe(right), "sqlite_minus_json": describe(paired)}
    count = sum(len(pairs) for pairs in results.values()) * len(STORES)
    return {"matched_pairs": results, "summary_by_frontend": spans, "measured_store_cells": count,
            "ordinary_http_401_responses": 6 * count, "authorized_stale_refusals": count,
            "store_file_modes_before_restart": modes,
            "mean_file_bytes": {store: {key: total / (count / len(STORES)) for key, total in values.items()}
                                for store, values in storage.items()}}


def plot(result):
    """Plot all observed paired backend samples with local linear scales and units."""
    included = ("initial_ready", "restart_ready", "old_first", "old_repeat", "recovered_fresh", "clean_fresh")
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 592" role="img" aria-labelledby="t d">',
           '<title id="t">RT-19 tracked import and restart durations</title>',
           '<desc id="d">Matched JSON and SQLite durations in milliseconds, split by direct HTTP and independent MCP stdio.</desc>',
           '<rect width="960" height="592" fill="white"/>',
           '<g font-family="sans-serif" font-size="13" fill="#182a39">',
           '<text x="22" y="25">Four paired observations per frontend. JSON circles and SQLite squares. Duration in milliseconds.</text>']
    for index, route in enumerate(ROUTES):
        x0 = 19 + 480 * index
        svg.append(f'<text x="{x0}" y="53" font-weight="bold">{escape(route)}</text>')
        for metric, key in enumerate(included):
            y = 80 + metric * 84
            data = result["matched_pairs"][route]
            values = [pair["times_ns"][store][key] / 1e6 for pair in data for store in STORES]
            maximum = max(1, int(max(values)) + 1)
            svg.append(f'<text x="{x0}" y="{y}">{escape(LABELS[key])}</text>')
            svg.append(f'<path d="M{x0} {y + 53}h430" stroke="#94a8b8"/>')
            svg.append(f'<text x="{x0}" y="{y + 69}">0</text><text x="{x0+430}" y="{y+69}" text-anchor="end">{maximum} ms</text>')
            for sample, (left, right) in enumerate(zip(values[::2], values[1::2], strict=True)):
                x1, x2 = x0 + 430 * left / maximum, x0 + 430 * right / maximum
                h = y + 12 + 9 * sample
                svg.append(f'<path d="M{x1:.2f} {h}H{x2:.2f}" stroke="#728798"/>')
                svg.append(f'<circle cx="{x1:.2f}" cy="{h}" r="3.5" fill="#1b6b9c"><title>{left:.3f} ms</title></circle>')
                svg.append(f'<rect x="{x2 - 3.5:.2f}" y="{h - 3.5:.2f}" width="7" height="7" fill="#b74826"><title>{right:.3f} ms</title></rect>')
    return "\n".join(svg + ["</g></svg>", ""])


def main():
    """Write an independent summary and optional SVG from the raw timing ledger."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", nargs="?", type=Path, default=HERE / "replay.json")
    parser.add_argument("--svg", type=Path)
    parser.add_argument("--bodies", type=Path, default=HERE.parent / "TRACKED-IMPORT-RESTART-01/bodies.json")
    args = parser.parse_args()
    raw = json.loads(args.ledger.read_bytes())
    bodies = args.bodies.read_bytes()
    key = "research/toolchain-and-collaboration/RT-19/TRACKED-IMPORT-RESTART-01/bodies.json"
    assert sha256(bodies).hexdigest() == raw["pins"][key]
    result = summarize(raw, json.loads(bodies))
    if args.svg:
        args.svg.write_text(plot(result))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

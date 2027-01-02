"""Independently audit paired blocks and score evidence without imputing missing axes."""

import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import itertools
import json
import math
from pathlib import Path
from statistics import median


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
ROUTES = tuple(PROTOCOL["workload"]["routes"])
SETTINGS = PROTOCOL["analysis"]
ANCHOR = SETTINGS["reference"]


def subject_cohort():
    """Recompute the archived selector without the producer's fixture classes."""
    fixture = ROOT / "research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01/evidence.json"
    grouped = defaultdict(list)
    for record in json.loads(fixture.read_bytes())["records"]:
        coordinate = (record["balance"], record["target"], "".join(sorted(record["grants"])),
                      tuple(record["depths"]))
        job_pair = tuple(tuple(job) for job in record["jobs"])
        body = {key: value for key, value in record.items() if key != "ordered_trace_digests"}
        wire = json.dumps(body, separators=(",", ":"), sort_keys=True, ensure_ascii=False)
        grouped[coordinate].append((job_pair, sha256(wire.encode()).hexdigest()))
    assert len(grouped) == 48 and {len(rows) for rows in grouped.values()} == {16}
    return [sorted(grouped[group])[index % 16][1] for index, group in enumerate(sorted(grouped))]


def verify_raw(raw, chosen):
    """Check exact subjects, retained counts, physical-object totals and balanced pairing."""
    measurement = PROTOCOL["measurement"]
    assert raw["baseline"] == PROTOCOL["baseline"]
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert raw["semantic_cases"] == 768 and raw["semantic_route_views"] == 3072
    assert raw["joined_full_actor_views"] == 288
    checks = {
        "publish_single": "published", "publish_full": "published",
        "single_for_full": "schedule-coverage", "full_for_single": "schedule-coverage",
        "owner_for_single": "profile",
    }
    assert [row["subject"] for row in raw["controls"]] == chosen
    for row in raw["controls"]:
        assert len(set(row["trees"])) == 3
        assert row["outcomes"] == checks
    assert set(raw["receipts"]) == set(ROUTES)
    assert set(raw["pins"]) == set(PROTOCOL["pins"])
    for name, digest in raw["pins"].items():
        assert sha256((ROOT / name).read_bytes()).hexdigest() == digest, name
    totals = {}
    for route, receipt in raw["receipts"].items():
        rows, objects = receipt["packets"], receipt["objects"]
        assert [row["subject"] for row in rows] == chosen
        assert {row[key] for row in rows for key in ("tree", "blob")} == set(objects)
        assert len(objects) == 2 * len(chosen)
        assert all(isinstance(size, int) and size > 0 for size in objects.values())
        assert all(isinstance(row["packet_bytes"], int) and row["packet_bytes"] > 0 for row in rows)
        assert set(receipt["sqlite_bytes"]) == {"main", "wal"} and min(receipt["sqlite_bytes"].values()) > 0
        totals[route] = {
            "git_loose_bytes": sum(objects.values()),
            "packet_bytes": sum(row["packet_bytes"] for row in rows),
            "sqlite_bytes": receipt["sqlite_bytes"],
        }
    order = measurement["block_orders"]
    assert raw["seed"] in measurement["hash_seeds"]
    order = order if raw["seed"] == 37 else order[::-1]
    assert [block["order"] for block in raw["blocks"]] == order * measurement["cycles_per_seed"]
    positions = Counter((route, position) for block in raw["blocks"] for position, route in enumerate(block["order"]))
    predecessors = Counter(pair for block in raw["blocks"] for pair in itertools.pairwise(block["order"]))
    assert len(positions) == 16 and set(positions.values()) == {2}
    assert len(predecessors) == 12 and set(predecessors.values()) == {2}
    for block in raw["blocks"]:
        assert set(block["samples"]) == set(ROUTES)
        for route, row in block["samples"].items():
            assert set(row) == {"wall_ns", *totals[route]}
            assert isinstance(row["wall_ns"], int) and row["wall_ns"] > 0
            assert {key: row[key] for key in totals[route]} == totals[route]
    return totals


def range_and_median(numbers):
    return dict(min=min(numbers), median=median(numbers), max=max(numbers))


def compare(raw):
    """Compute observed and missing-dimension tiers directly from paired samples."""
    by_route = {
        route: {
            metric: range_and_median([block["samples"][route][metric] / block["samples"][ANCHOR][metric]
                                      for block in raw["blocks"]])
            for metric in ("wall_ns", "git_loose_bytes")
        } for route in ROUTES
    }
    delta = math.log(SETTINGS["practical_tie_ratio"])
    utility_cap = math.log(SETTINGS["unmeasured_dimension_assumed_pairwise_utility_cap_ratio"])
    tiers = {}
    for wall in SETTINGS["metric_weights_for_wall_time"]:
        scores = {
            route: -wall * math.log(metrics["wall_ns"]["median"])
            - (1 - wall) * math.log(metrics["git_loose_bytes"]["median"])
            for route, metrics in by_route.items()
        }
        tiers[str(wall)] = {"scores": scores, "missing": {}}
        for missing in SETTINGS["unmeasured_dimension_weights"]:
            observed = {route: (1 - missing) * score for route, score in scores.items()}
            cap = missing * utility_cap
            # All pair gaps are bounded. One route can attain the cap against all
            # others by assigning it the high endpoint and the others the low one.
            possible = [route for route in ROUTES
                        if max(observed.values()) - observed[route] <= delta + cap]
            sole = [route for route in ROUTES
                    if all(observed[route] - observed[other] > delta + cap
                           for other in ROUTES if other != route)]
            tiers[str(wall)]["missing"][str(missing)] = {
                "possible_leading_tier": possible,
                "guaranteed_sole_leader": sole,
            }
    wall_ms = {
        route: range_and_median([block["samples"][route]["wall_ns"] / 1_000_000 for block in raw["blocks"]])
        for route in ROUTES
    }
    return dict(paired_ratios=by_route, wall_ms=wall_ms, tiers=tiers)


def run(runs):
    """Check both replays and require agreement for a restricted ranking claim."""
    chosen = subject_cohort()
    totals = [verify_raw(raw, chosen) for raw in runs]
    assert totals[0] == totals[1]
    assert [raw["seed"] for raw in runs] == [37, 91]
    for key in (set(runs[0]) & set(runs[1])) - {"seed", "blocks"}:
        assert runs[0][key] == runs[1][key], key
    first, second = comparisons = [compare(raw) for raw in runs]
    separation, tier_unions = [], {}
    for wall, policy in first["tiers"].items():
        tier_unions[wall] = {}
        for missing, a in policy["missing"].items():
            b = second["tiers"][wall]["missing"][missing]
            tier_unions[wall][missing] = sorted(set(a["possible_leading_tier"]) | set(b["possible_leading_tier"]))
            if a["guaranteed_sole_leader"] and a["guaranteed_sole_leader"] == b["guaranteed_sole_leader"]:
                separation.append({"wall_weight": float(wall), "missing_weight": float(missing),
                                   "route": a["guaranteed_sole_leader"][0]})
    return {
        "units": {"wall_ms": "milliseconds per 48-case publication sweep",
                  "paired_ratios": "dimensionless per-block cost divided by C2", "storage": "bytes per sweep"},
        "scope_per_seed": {
            "catalog_fixture_cases": len(chosen), "controls": 5 * len(chosen),
            "clock_samples_per_route": len(runs[0]["blocks"]),
            "measured_selections": len(chosen) * len(runs[0]["blocks"]) * len(ROUTES),
            "semantic_cases": runs[0]["semantic_cases"],
            "semantic_route_views": runs[0]["semantic_route_views"],
            "joined_full_actor_views": runs[0]["joined_full_actor_views"],
        },
        "deterministic_storage_totals": totals[0],
        "by_seed": {str(raw["seed"]): result for raw, result in zip(runs, comparisons, strict=True)},
        "cross_seed_possible_leading_tier_union": tier_unions,
        "cross_seed_same_sole_route_by_policy": separation,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs=2)
    args = parser.parse_args()
    print(json.dumps(run([json.loads(path.read_bytes()) for path in args.raw]), indent=2, sort_keys=True))

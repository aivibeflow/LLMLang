"""Independently recompute stdout eligibility, cost ratios and weight sensitivity."""

import argparse
import ast
from hashlib import sha256
import json
from math import log
from pathlib import Path
import re
from statistics import median

HERE = Path(__file__).resolve().parent
POLICY = json.loads((HERE / "protocol.json").read_bytes())
ROUTES = {"direct", "shared"}
SYSTEM = {"libc.so.6", "libgcc_s.so.1", "libm.so.6", "libdl.so.2", "libpthread.so.0", "ld-linux-x86-64.so.2"}
WEIGHTS = POLICY["score"]["weights_on_latency"]
BAND = POLICY["score"]["practical_tie_factor"]


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def semantic_oracle():
    body = json.loads((HERE / "bodies.json").read_bytes())["writer"]["canonicalBody"]
    chunks = [ast.literal_eval(literal) for literal in re.findall(r'b"(?:\\.|[^"\\])*"', body)]
    assert len(chunks) == 3 and chunks[0] == b"" and chunks[1] and chunks[2]
    conditions = {
        "dev_full": re.search(r"IoError::StorageFull\s*=>\s*return ([0-9]+)i32", body),
        "closed_pipe": re.search(r"IoError::Other\s*=>\s*return ([0-9]+)i32", body),
    }
    expected = {"pipe": {"exit": 0, "stdout_hex": b"".join(chunks).hex(), "stderr_hex": ""}}
    for name, condition in conditions.items():
        assert condition is not None
        expected[name] = {"exit": int(condition[1]), "stdout_hex": "", "stderr_hex": ""}
    assert expected == POLICY["cases"]
    return expected


def score(wall, payload):
    window = log(BAND)
    chosen = {}
    for weight in WEIGHTS:
        value = -weight * log(wall) - (1 - weight) * log(payload)
        choice = "tie" if abs(value) <= window else "shared" if value > 0 else "direct"
        chosen[str(weight)] = {"shared_relative_score": value, "preferred": choice}
    delta = log(wall) - log(payload)
    crossover = -log(payload) / delta if delta else None
    if crossover is not None and not 0 <= crossover <= 1:
        crossover = None
    return {"scores": chosen, "exact_score_crossover_latency_weight": crossover,
            "shared_time_ratio_needed_for_parity_at_equal_weights": 1 / payload}


def check_delivery(provenance, route, result, expected):
    assert result["snapshot"] == provenance["snapshot"] and result["correctness"] == expected
    assert result["import_status"] == result["build_status"] == "unchecked"
    parts = result["components"]
    exact = {"standalone"} if route == "direct" else {"launcher", "shared"}
    assert set(parts) in (exact, exact | {"runtime_provider"})
    unique_names = {entry["name"] for entry in parts.values()}
    assert len(unique_names) == len(parts)
    if route == "shared":
        assert parts["shared"]["name"] in parts["launcher"]["needed"]
        assert result["export_map"]["rt_synthesis_stdio.writer"] == "llmlang_c_synthesis_stdout_writer"
    for part in parts.values():
        assert part["bytes"] > 0 and set(part["needed"]) <= unique_names | SYSTEM
    total = sum(part["bytes"] for part in parts.values())
    assert total == result["delivery_bytes"]
    assert result["build_wall_ns"] > 0
    return total


def check_profile(seed, name, contents, provenance, expected):
    routes = contents["routes"]
    assert set(routes) == ROUTES
    sizes = {route: check_delivery(provenance, route, receipt, expected) for route, receipt in routes.items()}
    measurement = POLICY["measurement"]
    repetitions = measurement["successful_launches_per_batch"]
    expected_digest = sha256(json.dumps([expected["pipe"]] * repetitions, sort_keys=True).encode()).hexdigest()
    ratios = []
    timings = {name: [] for name in routes}
    for expected_number, block in enumerate(contents["blocks"], 1):
        order = ("shared", "direct") if (expected_number - 1 + int(seed == 91)) % 2 else ("direct", "shared")
        assert block["block"] == expected_number and tuple(block["order"]) == order
        pair = block["routes"]
        assert set(pair) == ROUTES
        for route in ROUTES:
            result = pair[route]
            assert result["runs"] == repetitions and result["observations_sha256"] == expected_digest
            assert result["elapsed_ns"] > 0
            timings[route].append(result["elapsed_ns"] / repetitions)
        ratios.append(pair["shared"]["elapsed_ns"] / pair["direct"]["elapsed_ns"])
    assert len(ratios) == measurement["paired_rounds_per_level_per_seed"]
    med = median(ratios)
    payload = sizes["shared"] / sizes["direct"]
    return {
        "optimization": name, "seed": seed, "delivery_bytes": sizes, "delivery_ratio": payload,
        "build_and_optional_launcher_ns": {key: [val["build_wall_ns"], val["c_launcher_wall_ns"]]
                                           for key, val in routes.items()},
        "paired_wall_ratio": {"min": min(ratios), "median": med, "max": max(ratios)},
        "unpaired_process_duration_ns": {name: median(series) for name, series in timings.items()},
        "paired_batches": len(ratios), "timed_launches": len(ratios) * repetitions * len(ROUTES),
        "correctness_cells": sum(len(route["correctness"]) for route in routes.values()),
        **score(med, payload),
    }


def analyze(path):
    raw = json.loads(path.read_bytes())
    assert raw["baseline"] == POLICY["baseline"] and raw["server_sha256"] == POLICY["server_sha256"]
    assert raw["protocol_sha256"] == digest(HERE / "protocol.json")
    assert raw["host_source_sha256"] == digest(HERE / "host.c")
    assert raw["body_sha256"] == digest(HERE / "bodies.json")
    expected = semantic_oracle()
    provenance = raw["provenance"]
    ids = provenance["identities"]
    edge = provenance["exact_entry_to_writer_edge"]
    assert edge["caller"] == ids["main"] and edge["callee"] == ids["writer"]
    assert len(provenance["export_declarations"]) == 1
    assert provenance["export_declarations"][0]["interfaceHash"] == ids["writer_interface"]
    assert set(raw["profiles"]) == {"O0", "O3"}
    return raw, [check_profile(raw["seed"], key, row, provenance, expected)
                 for key, row in sorted(raw["profiles"].items())]


def figure(rows, path):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    with plt.rc_context({"svg.hashsalt": "ordinary-stdout-delivery", "svg.fonttype": "none"}):
        fig, axes = plt.subplots(1, 2, figsize=(10, 3.3), sharey=True, layout="constrained")
        for position, row in enumerate(rows):
            med = row["paired_wall_ratio"]["median"]
            lo = row["paired_wall_ratio"]["min"]
            hi = row["paired_wall_ratio"]["max"]
            axes[0].errorbar(med, position, xerr=[[med - lo], [hi - med]], fmt="o", color="#21578a", capsize=3)
            axes[1].plot(row["delivery_ratio"], position, "s", color="#974600")
        for axis, label in zip(axes, ("Paired process wall time", "Delivered ELF bytes"), strict=True):
            axis.axvspan(1 / BAND, BAND, color="0.89", label="5% practical tie band")
            axis.axvline(1, linestyle="--", color="black", linewidth=1, label="Equal cost")
            axis.set_xlabel("Shared route ÷ direct route")
            axis.set_title(label)
            axis.grid(axis="y", alpha=0.2)
        axes[0].set_xticks([1, 1.25, 1.5, 1.75, 2, 2.25])
        axes[0].set_xlim(0.9, 2.27)
        axes[1].set_xscale("log")
        axes[1].set_xticks([1, 3, 10, 30, 100, 300], ["1", "3", "10", "30", "100", "300"])
        axes[1].set_xlim(0.85, 350)
        axes[0].set_yticks(list(range(len(rows))),
                          [f'Replay {row["seed"]}, {row["optimization"]}' for row in rows])
        axes[0].invert_yaxis()
        axes[1].legend(loc="best", frameon=False)
        fig.savefig(path, metadata={"Date": None} if path.suffix == ".svg" else None)
        if path.suffix == ".svg":
            path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines()) + "\n")
        plt.close(fig)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archives", nargs="*", type=Path, default=sorted(HERE.glob("evidence-*.json")))
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    first, second = sorted((analyze(path) for path in args.archives), key=lambda pair: pair[0]["seed"])
    assert [first[0]["seed"], second[0]["seed"]] == POLICY["measurement"]["replay_seeds"]
    assert first[0]["provenance"] == second[0]["provenance"]
    assert first[0]["cpu"] == second[0]["cpu"] and first[0]["platform"] == second[0]["platform"]
    rows = first[1] + second[1]
    result = {
        "comparison": rows, "paired_batches": sum(row["paired_batches"] for row in rows),
        "timed_launches": sum(row["timed_launches"] for row in rows),
        "untimed_correctness_cells": sum(row["correctness_cells"] for row in rows),
        "operational_eligibility": {"direct_ready": ["direct"], "host_c_callable": ["shared"]},
        "whole_candidate_rank": None,
    }
    if args.chart:
        figure(rows, args.chart)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

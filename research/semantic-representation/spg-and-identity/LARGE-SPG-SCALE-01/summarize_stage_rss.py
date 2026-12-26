"""Aggregate checked U135 pairs and render their observed memory ranges."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import statistics

from check_stage_rss import ROSTER as STAGES
from run_stage_rss import ROSTER as SIZES


def range_of(values):
    return {"median": statistics.median(values), "min": min(values), "max": max(values)} if values else None


def summarize(records):
    runs = defaultdict(dict)
    valid_pairs = set()
    for record in records:
        is_attempt = "arm" in record and "fixture" in record
        is_pair = "pair_stage_match" in record
        if not (is_attempt or is_pair):
            continue
        key = (record["suite"], record["n"], record["round"])
        if is_attempt:
            runs[key][record["arm"]] = record
        elif record["pair_package_match"] and record["pair_stage_match"]:
            valid_pairs.add(key)
    groups = []
    for suite, sizes in SIZES:
        for size in sizes:
            pairs = [runs[suite, size, index] for index in range(1, 4) if (suite, size, index) in valid_pairs]
            stages = defaultdict(list)
            process_counts = defaultdict(list)
            unavailable = Counter()
            for pair in pairs:
                checked = pair["instrumented"]["checked"]
                for stage in checked["parent"]["stages"]:
                    stages[stage["stage"]].append(stage)
                if suite == "migration":
                    found = Counter(process["role"] for process in checked["helpers"])
                    for role in ("boogie", "z3"):
                        process_counts[role].append(found[role])
                    unavailable.update(item["category"] for item in checked["unavailable"])
            summaries = []
            for stage in STAGES[suite]:
                observations = stages[stage]
                covered = [item for item in observations if item["sample_count"]]
                summaries.append({
                    "stage": stage, "sampled_attempts": len(covered), "planned_attempts": 3,
                    "sample_count": range_of([item["sample_count"] for item in observations]),
                    "first_rss_kib": range_of([item["first_rss_kib"] for item in covered]),
                    "maximum_sampled_rss_kib": range_of([item["maximum_sampled_rss_kib"] for item in covered]),
                    "maximum_gap_ns": range_of([item["maximum_gap_ns"] for item in observations]),
                })
            group = {"suite": suite, "n": size, "checked_pairs": len(pairs), "parent_stages": summaries,
                     "control_process_hwm_kib": range_of([
                         pair["control"]["timings"]["peak_rss_kib_process"] for pair in pairs
                     ])}
            if suite == "migration":
                group["identified_helpers"] = {
                    role: {"attempts_with_readings": sum(count > 0 for count in counts),
                           "processes_per_checked_attempt": counts}
                    for role, counts in process_counts.items()
                }
                group["unavailable_readings_by_category"] = dict(unavailable)
            groups.append(group)
    return groups


def summarize_helper_discovery(records):
    """Summarize a separate proc-stat campaign without merging process maxima."""
    valid_pairs = {(row["round"], row["n"]) for row in records
                   if row.get("suite") == "migration" and row.get("pair_stage_match")}
    reports = []
    for suite, sizes in SIZES:
        if suite != "migration":
            continue
        for size in sizes:
            attempts = [row for row in records if row.get("suite") == suite and row.get("n") == size
                        and row.get("arm") == "instrumented" and (row["round"], size) in valid_pairs]
            coverage = {role: {stage: 0 for stage in STAGES[suite]} for role in ("boogie", "z3")}
            sweeps = candidates = 0
            limits, gaps, omissions = Counter(), Counter(), Counter()
            processes = []
            for attempt in attempts:
                checked = attempt["checked"]
                discovered = checked["helper_discovery"]
                sweeps += discovered["sweeps"]
                candidates += discovered["candidates"]
                limits.update(discovered["limited"])
                omissions.update(discovered["omissions"])
                gaps.update(checked["missed_deadlines"])
                sampled = {(helper["role"], stage["stage"]) for helper in checked["helpers"]
                           for stage in helper["stages"] if stage["sample_count"] > 0}
                for role, stage in sampled:
                    coverage[role][stage] += 1
                processes.extend({"round": attempt["round"], **helper} for helper in checked["helpers"])
            reports.append({"n": size, "planned_pairs": 3, "checked_pairs": len(attempts),
                            "coverage": coverage, "helper_processes": processes,
                            "sweeps": sweeps, "candidates": candidates, "limited": dict(limits),
                            "omissions": dict(omissions), "missed_deadlines": dict(gaps)})
    return reports


def chart(groups, suite, output):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plot

    stages = STAGES[suite]
    chosen = [group for group in groups if group["suite"] == suite]
    rows = (len(stages) + 3) // 3
    figure, axes = plot.subplots(rows, 3, figsize=(11, rows * 2.8), layout="constrained", squeeze=False)
    figure.suptitle(f"U135 {suite.capitalize()} RSS\nMedians and observed ranges across up to three checked pairs\n"
                    "Circle = first sample    Square = observed maximum    Diamond = control HWM")
    figure.supxlabel("Generated functions and sampled attempts")
    series = (("first_rss_kib", "o", "#126780"), ("maximum_sampled_rss_kib", "s", "#a04b0a"))
    for index, panel in enumerate(axes.flat):
        if index > len(stages):
            panel.set_visible(False)
            continue
        control = index == len(stages)
        panel.set_title("Control process high-water mark" if control else stages[index].replace("_", " ").capitalize())
        panel.set_ylabel("RSS (MiB)")
        counts = [group["checked_pairs"] if control else group["parent_stages"][index]["sampled_attempts"]
                  for group in chosen]
        panel.set_xticks(range(len(chosen)), [f"{group['n']:,}\n{count}/3" for group, count in zip(chosen, counts)])
        panel.grid(axis="y", alpha=0.2)
        plotted = (("control_process_hwm_kib", "D", "#4d4d4d"),) if control else series
        for offset, (field, marker, color) in enumerate(plotted):
            for position, group in enumerate(chosen):
                item = group if control else group["parent_stages"][index]
                values = item[field]
                if values is None:
                    continue
                point = values["median"] / 1024
                error = [[point - values["min"] / 1024], [values["max"] / 1024 - point]]
                panel.errorbar(position + (0 if control else (offset - 0.5) * 0.15), point,
                               yerr=error, fmt=marker, color=color, capsize=2)
        panel.set_xlim(-0.45, len(chosen) - 0.55)
    figure.savefig(output, dpi=150)
    plot.close(figure)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("campaign", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--charts", type=Path)
    parser.add_argument("--helpers", type=Path)
    args = parser.parse_args()
    records = [json.loads(line) for line in args.campaign.read_text().splitlines()]
    groups = summarize(records)
    migration_only = records[0].get("helper_discovery", {}).get("mode") == "proc-stat"
    if migration_only:
        groups = [group for group in groups if group["suite"] == "migration"]
    args.output.write_text(json.dumps(groups, indent=2) + "\n")
    if args.helpers:
        if not migration_only:
            parser.error("a helper discovery summary requires the proc-stat campaign")
        args.helpers.write_text(json.dumps(summarize_helper_discovery(records), indent=2) + "\n")
    if args.charts:
        for suite in dict.fromkeys(group["suite"] for group in groups):
            chart(groups, suite, args.charts / f"stage-rss-{suite}.png")


if __name__ == "__main__":
    main()

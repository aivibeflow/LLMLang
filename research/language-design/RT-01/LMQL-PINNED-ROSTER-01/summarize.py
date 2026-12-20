"""Recount exact plan, ordinary Toolchain and paired timing ledgers."""
import argparse
from collections import Counter
import json
from pathlib import Path


def load(path):
    return json.loads(path.read_bytes())


def main(directory):
    policy = load(directory / "protocol.json")
    rosters = {context: {"r1": sorted(fixture["valid"]), "r0": []}
               for context, fixture in policy["fixtures"].items()}
    evidence = load(directory / "evidence.json")["observations"]
    server = load(directory / "toolchain.json")
    timings = {seed: load(directory / f"timing-{seed}.json") for seed in (37, 91)}
    assert len(evidence) == 9
    expected = {f"{context}-{operation.replace('_', '-')}-{rev}"
                for context, roster in rosters.items() for operation in roster["r1"] for rev in ("r0", "r1")}
    assert set(server["fixed_positive_and_stale"]) == expected and len(expected) == 8
    assert sum(row.get("publication") == "published" for row in server["fixed_positive_and_stale"].values()) == 4
    assert sum(row.get("apply") == "StaleRevision" and row.get("revision_preserved") is True
               for row in server["fixed_positive_and_stale"].values()) == 4
    counts = {arm: Counter() for arm in ("broad", "exact", "cut")}
    rounds = {}
    for row in evidence:
        arm, context = row["arm"], row["context"]
        recognized = server["actual_local_model"][f"{context}-{arm}"]
        assert recognized["toolchain_submitted"] == row["independent_context_valid"]
        counts[arm].update({"attempts": 1, "context_valid": row["independent_context_valid"],
                            "current_revision": row["independent_revision_current"],
                            "excluded_current_choices": len(row["excluded"]),
                            "ordinary_publications": recognized.get("publication") == "published",
                            "native_forward_positions": sum(item["forward_steps"] for item in row["backend"]),
                            "actual_backend_calls": len(row["backend"])})
        for call in row["backend"]:
            for token in call.get("generated", []):
                assert token["selected_bias"] >= 0
                if token["biased_ids"]:
                    assert token["selected_bias"] > 0
    for seed, run in timings.items():
        assert len(run) == 9
        assert {(row["context"], row["arm"]) for row in run} == {(row["context"], row["arm"]) for row in evidence}
        server_times = load(directory / f"tool-timing-{seed}.json")
        assert set(server_times) == {key for key, value in server["actual_local_model"].items()
                                     if value["toolchain_submitted"]}
        rounds[seed] = {}
        for arm in counts:
            records = [entry for entry in run if entry["arm"] == arm]
            all_ns = sum(item["total_ns"] for item in records)
            backend_ns = sum(sum(item["backend_spans_ns"]) for item in records)
            assert all_ns >= backend_ns > 0
            rounds[seed][arm] = {"full_seconds": all_ns / 1e9, "backend_seconds": backend_ns / 1e9,
                                 "decode_seconds_per_ordinary_publication": all_ns / 1e9 / counts[arm]["ordinary_publications"],
                                 "toolchain_seconds": sum(time for case, time in server_times.items()
                                                          if case.endswith("-" + arm)) / 1e9}
    return {"arms": counts, "timed_batches": rounds, "effective_roster_by_revision": rosters}


def plot(summary, target):
    import matplotlib
    matplotlib.use("svg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"svg.hashsalt": "lmql-pinned-roster", "svg.fonttype": "none", "font.size": 10})
    figure, axes = plt.subplots(1, 2, figsize=(8.2, 3.1), sharey=True)
    arms = ["broad", "exact", "cut"]
    for panel, title, value in zip(axes, ["LMQL decode", "Ordinary Toolchain session"],
                                  ["full_seconds", "toolchain_seconds"], strict=True):
        for seed, mark, color in (("37", "o", "#275876"), ("91", "s", "#ad5922")):
            panel.plot([summary["timed_batches"][int(seed)][arm][value] for arm in arms],
                       range(3), linestyle="none", marker=mark, label=f"Run {seed}", color=color)
        panel.set_title(title)
        panel.set_yticks(range(3), labels=arms)
        panel.set_xlabel("Total elapsed seconds per arm")
        panel.grid(axis="x", alpha=0.2)
    axes[1].legend(loc="best")
    figure.tight_layout()
    figure.savefig(target, metadata={"Date": None})
    target.write_text("\n".join(line.rstrip() for line in target.read_text().splitlines()) + "\n")



if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    observation = main(args.directory)
    if args.chart:
        plot(observation, args.chart)
    print(json.dumps(observation, indent=2, sort_keys=True))

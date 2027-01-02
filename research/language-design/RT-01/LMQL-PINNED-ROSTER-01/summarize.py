"""Recount exact plan, ordinary Toolchain and paired timing ledgers."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import runpy

# Load the sibling by path so tests can replay without LMQL or any search-path edits.
audit = runpy.run_path(str(Path(__file__).with_name("audit.py")))
load = audit["load"]
CATALOG = audit["CATALOG"]


def main(directory, historical=False):
    policy = load(Path(__file__).with_name("protocol.json"))
    if historical:
        # This exact pair predates explicit request identities. Never use this
        # exception for newly generated or partly edited receipts.
        for name, digest in {
            "protocol.json": "04b709198075115fb39b6542484f5bf3a8c5eeef682e5ccfbcbc1f7bce37ce20",
            "evidence.json": "111bbf6a16165575ef21b5b6ac301ab2936943c27ebf6a31e9ba96a129f8eaa5",
            "toolchain.json": "1acafbcf956d21d35cb442fad435bfe46335a5e8ec9958b32db0b5432e3c110a",
        }.items():
            assert sha256((directory / name).read_bytes()).hexdigest() == digest
        assert policy == load(directory / "protocol.json")
        attempts = audit["check_model"](policy, load(directory / "evidence.json"), historical=True)
        actual = audit["check_server"](policy, attempts, load(directory / "toolchain.json"), historical=True)
    else:
        model = load(directory / "evidence-37.json")
        assert model == load(directory / "evidence-91.json")
        attempts = audit["check_model"](policy, model)
        # Workspace and snapshot IDs may differ. Check each replay independently.
        replays = [audit["check_server"](policy, attempts, load(directory / f"toolchain-{seed}.json"))
                   for seed in (37, 91)]
        actual = replays[0]
        for name in attempts:
            results = [{k: v for k, v in run[name].items() if k != "exchange"} for run in replays]
            assert results[0] == results[1]
    counts = {arm: Counter() for arm in audit["ARMS"]}
    rounds = {}
    for name, row in attempts.items():
        counts[row["arm"]].update({
            "attempts": 1, "context_valid": row.get("operation") in CATALOG[row["context"]],
            "current_revision": row.get("revision") == "r1",
            "excluded_current_choices": len(row["excluded"]),
            "ordinary_publications": actual[name].get("publication") == "published",
            "native_forward_positions": sum(item["forward_steps"] for item in row["backend"]),
            "actual_backend_calls": len(row["backend"])})
        if row["reply"] is None:
            counts[row["arm"]]["generation_failures"] += 1
    for seed in (37, 91):
        run = audit["matrix"](load(directory / f"timing-{seed}.json"))
        server_times = load(directory / f"tool-timing-{seed}.json")
        assert set(server_times) == {name for name, entry in actual.items() if entry["toolchain_submitted"]}
        assert all(type(value) is int and value > 0 for value in server_times.values())
        for name, entry in run.items():
            spans = entry["backend_spans_ns"]
            assert len(spans) == len(attempts[name]["backend"])
            assert all(type(span) is int and span > 0 for span in spans)
            assert type(entry["total_ns"]) is int and entry["total_ns"] >= sum(spans) and entry["total_ns"] > 0
        rounds[seed] = {}
        for arm in counts:
            records = [entry for entry in run.values() if entry["arm"] == arm]
            all_ns = sum(item["total_ns"] for item in records)
            backend_ns = sum(sum(item["backend_spans_ns"]) for item in records)
            publications = counts[arm]["ordinary_publications"]
            rounds[seed][arm] = {"full_seconds": all_ns / 1e9, "backend_seconds": backend_ns / 1e9,
                                 "decode_seconds_per_ordinary_publication": all_ns / 1e9 / publications if publications else None,
                                 "toolchain_seconds": sum(time for case, time in server_times.items()
                                                          if case.endswith("-" + arm)) / 1e9}
    return {"arms": counts, "timed_batches": rounds,
            "request_identity": "unrecorded" if historical else "checked",
            "paired": audit["paired"](actual),
            "effective_roster_by_revision": {c: {"r1": sorted(ops), "r0": []} for c, ops in CATALOG.items()}}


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
    parser.add_argument("--historical", action="store_true", help="only for the original unbound receipts")
    args = parser.parse_args()
    observation = main(args.directory, args.historical)
    if args.chart:
        plot(observation, args.chart)
    print(json.dumps(observation, indent=2, sort_keys=True))

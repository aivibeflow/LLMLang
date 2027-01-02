"""Record small end-to-end renderer/parser costs independently of semantic verdicts."""

import json
import os
from pathlib import Path
import platform
from random import Random
from statistics import median
from time import perf_counter_ns

from run import CONTRACTS, MODES, read_contract, render

REPEATS = 7
BATCH = 300
SEED = 13


def measure():
    """Warm up the interpreter and alternate all case orders before timing each batch."""
    groups = [(family, mode) for family in CONTRACTS for mode in MODES]
    order = Random(SEED)
    data = []
    for family, mode in groups:
        for _ in range(30):
            read_contract(render(CONTRACTS[family], mode), mode)
    for repeat in range(REPEATS):
        order.shuffle(groups)
        for family, mode in groups:
            start = perf_counter_ns()
            for _ in range(BATCH):
                read_contract(render(CONTRACTS[family], mode), mode)
            data.append({"repeat": repeat, "family": family, "mode": mode,
                         "operations": BATCH, "elapsed_ns": perf_counter_ns() - start})
    groups.sort()
    summary = {}
    for family, mode in groups:
        values = [item["elapsed_ns"] / BATCH / 1000 for item in data
                  if (item["family"], item["mode"]) == (family, mode)]
        summary[f"{family}/{mode}"] = {"min_us": min(values), "median_us": median(values), "max_us": max(values)}
    return {
        "python": platform.python_version(), "host": platform.platform(),
        "cpu": platform.processor(), "affinity_count": len(os.sched_getaffinity(0)),
        "clock": "perf_counter_ns", "seed": SEED, "batch": BATCH, "repeats": REPEATS,
        "source": "CONTRACT-CNL-01/run.py", "summary": summary, "samples": data,
    }


if __name__ == "__main__":
    print(json.dumps(measure(), indent=2, sort_keys=True))

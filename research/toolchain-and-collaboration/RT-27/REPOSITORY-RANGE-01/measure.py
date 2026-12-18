"""Measure warm index lookup and materialization costs on a fixed local workload."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
from random import Random
from tempfile import TemporaryDirectory
from time import perf_counter_ns
import tracemalloc

from run import encode_index, lookup, validate

SIZES = (64, 4096, 65536)
SEED = 30103
BATCH = 32
REPEATS = 7


def evaluate(probes, route):
    """Return the exact offsets and wall time for one batch of lookups."""
    started = perf_counter_ns()
    values = [route(probe) for probe in probes]
    return values, perf_counter_ns() - started


def peak_memory(probes, method):
    """Measure Python allocations in a separate untimed lookup batch."""
    tracemalloc.start()
    try:
        evaluate(probes, method)
        return tracemalloc.get_traced_memory()[1]
    finally:
        tracemalloc.stop()


def check_size(root, size, random):
    """Compare JSON reparse, preloaded JSON and validated positional lookup."""
    entries = [(i.to_bytes(32, "big"), 8 + (size - i) * 41) for i in range(size)]
    old = {digest.hex(): offset for digest, offset in entries}
    encoded = json.dumps(old, separators=(",", ":")).encode() + b"\n"
    text_index = root / f"{size}.json"
    binary_index = root / f"{size}.bin"
    text_index.write_bytes(encoded)
    binary_index.write_bytes(encode_index(entries))
    validate(binary_index, entries)
    ready_ns = perf_counter_ns()
    preloaded = json.loads(text_index.read_bytes())
    preload_ns = perf_counter_ns() - ready_ns
    batches = []
    with binary_index.open("rb") as fixed:
        methods = {
            "json_each_lookup": lambda key: json.loads(text_index.read_bytes()).get(key.hex()),
            "json_preloaded": lambda key: preloaded.get(key.hex()),
            "index_v1": lambda key: lookup(fixed.fileno(), key)[0],
        }
        for block in range(REPEATS):
            keys = [random.randrange(size).to_bytes(32, "big") for _ in range(BATCH - 4)]
            keys.extend((size + j).to_bytes(32, "big") for j in range(4))
            random.shuffle(keys)
            expected = [old.get(key.hex()) for key in keys]
            order = list(methods)
            random.shuffle(order)
            observation = {}
            for method in order:
                found, elapsed = evaluate(keys, methods[method])
                assert found == expected
                observation[method] = elapsed
            if block == 0:
                peaks = {name: peak_memory(keys, method) for name, method in methods.items()}
            batches.append({"order": order, "keys": [int.from_bytes(key) for key in keys],
                            "batch_ns": observation})
    return {"count": size, "index_bytes": {"json": len(encoded), "index_v1": binary_index.stat().st_size},
            "preload_example_ns": preload_ns, "lookup_batch_peak_python_bytes": peaks, "batches": batches}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    args = parser.parse_args()
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-index-cost-") as root:
        random = Random(SEED)
        results = [check_size(Path(root), size, random) for size in SIZES]
    print(json.dumps({"schema": "llmlang-repository-index-cost/1", "seed": SEED, "batch": BATCH,
                      "python": platform.python_version(), "kernel": platform.release(),
                      "machine": platform.machine(), "affinity": sorted(os.sched_getaffinity(0)),
                      "sources": {name: sha256(Path(__file__).with_name(name).read_bytes()).hexdigest()
                                  for name in ("run.py", "measure.py")},"results": results}, indent=2))


if __name__ == "__main__":
    main()

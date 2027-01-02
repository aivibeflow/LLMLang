"""Measure exact fixed-order resource routes, separately from correctness checks."""

import argparse
from dataclasses import asdict
import gc
from hashlib import sha256
import importlib.util
from itertools import permutations
import json
import os
from pathlib import Path
import platform
import sqlite3
import sys
import time
import tracemalloc


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PARSED = ROOT / "research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01"
PUBLISHED = HERE.parent / "PARSED-PUBLICATION-01/evidence.json"
GATE = HERE.parent / "PROFILE-PUBLICATION-AUDIT-01/run.py"
ROUTES = PROTOCOL["workload"]["fixed_routes"]
ORDER = tuple(PROTOCOL["workload"]["order"])
BOUNDARIES = PROTOCOL["measurement"]["boundaries"]


def load(name, path):
    """Import one exact archived runner under this study's unique name."""
    specification = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(specification)
    sys.modules[name] = module
    specification.loader.exec_module(module)
    return module


def observe(resource, program, item, route, gate=None, source_id=None):
    """Run one interpreter route, optionally including prior publication packet encoding."""
    subject, case, depth, _ = item
    result = resource.enact(program, case, ORDER, depth, ROUTES.get(route, "actor"))
    if gate is None:
        return result
    value, journal, _, settlements = result
    view = [*resource.REF["encode_result"](value), journal, [asdict(record) for record in settlements]]
    return gate.encode(gate.envelope(route, subject, {gate.FIXED: view}, source_id, gate.PROVIDER))


def prepare(resource, gate):
    """Validate exact pins and construct immutable untimed input items."""
    corpus = json.loads((PARSED / "evidence.json").read_text())
    prior = json.loads(PUBLISHED.read_text())
    assert prior["cases"] == corpus["input_cases"] == PROTOCOL["workload"]["cases"]
    pins = {str(PUBLISHED.relative_to(ROOT)): sha256(PUBLISHED.read_bytes()).hexdigest(), **prior["sources"]}
    assert all(pins[path] == hash_value for path, hash_value in corpus["source_sha256"].items())
    for path, hash_value in pins.items():
        assert hash_value == sha256((ROOT / path).read_bytes()).hexdigest(), path
    assert tuple(gate.FIXED) == ORDER and gate.FIXED in {"".join(value) for value in corpus["orders"]}
    idx = corpus["orders"].index(list(ORDER))
    source_id = gate.digest(prior["sources"])
    program, static = resource.read((PARSED / "workload.py").read_text())
    assert json.loads(gate.encode(static)) == corpus["static"]
    corpus_items = tuple(
        (
            gate.digest({key: value for key, value in row.items() if key != "ordered_trace_digests"}),
            resource.REF["Input"](row["balance"], tuple(resource.REF["Job"](*job) for job in row["jobs"]),
                                  row["target"], frozenset(row["grants"])),
            row["depths"], row["ordered_trace_digests"][idx],
        )
        for row in corpus["records"]
    )
    assert len({item[0] for item in corpus_items}) == len(corpus_items) == 768
    return program, static, corpus_items, pins, source_id, corpus, prior


def check_scope(resource, gate, prepared):
    """Check full typed observations and packet joins independently of the measured phases."""
    program, static, items, pins, source_id, corpus, prior = prepared
    payload_sizes = {route: [] for route in ROUTES}
    payloads = {route: sha256() for route in ROUTES}
    for item in items:
        subject, case, depth, expected = item
        for route in [*ROUTES, "C3"]:
            value, journal, pending, settlements = observe(resource, program, item, route)
            resource.reference_control(case, ORDER, value, journal, static["branches"], depth, settlements)
            full_view = resource.REF["encode_result"](value)
            assert resource.digest([full_view, journal]) == expected
            assert pending == ([3, 2, 1, 0] if route == "C3" else [])
            if route == "C3":
                continue
            payload = observe(resource, program, item, route, gate, source_id)
            observed = json.loads(payload)
            expected_view = [*full_view, journal, [asdict(record) for record in settlements]]
            assert observed["schedules"] == json.loads(gate.encode({gate.FIXED: expected_view}))
            actual_scope = [observed[key] for key in ("profile", "input", "source", "provider")]
            expected_scope = [route, subject, source_id, gate.PROVIDER]
            assert actual_scope == expected_scope
            assert observed["projection"] == "ordered-effects-and-settlement"
            raw = json.dumps([*expected_scope, [gate.FIXED]], separators=(",", ":"),
                             sort_keys=True, ensure_ascii=False).encode()
            assert observed["action"] == sha256(raw).hexdigest()
            payload_sizes[route].append(len(payload))
            payloads[route].update(sha256(payload).digest())

    assert len(corpus["orders"]) == 6
    # The earlier executable gate counted one omission refusal for each actor input.
    scope_keys = [key for key in prior["policy_counts"] if key.startswith("C3 / omitted_schedule / ")]
    assert scope_keys == ["C3 / omitted_schedule / schedule-coverage"]
    assert prior["policy_counts"][scope_keys[0]] == len(items)
    return {
        "case_count": len(items), "checked_fixed_order_observations": len(items) * len(ROUTES),
        "checked_packets": len(items) * len(ROUTES), "actor_order_projections_checked": len(items),
        "actor_omitted_schedule_refusals_archived": len(items), "actor_declared_order_count": len(corpus["orders"]),
        "source_id": source_id, "pins": pins,
        "payloads": {route: {
            "sha256_of_ordered_payload_digests": payloads[route].hexdigest(), "total_bytes": sum(sizes),
            "min_bytes": min(sizes), "max_bytes": max(sizes),
        } for route, sizes in payload_sizes.items()},
    }


def sweep(resource, program, items, route, gate, source_id):
    """Execute one complete workload while retaining only transient case results."""
    for item in items:
        observe(resource, program, item, route, gate, source_id)


def measures(resource, gate, prepared, seed):
    """Run balanced paired sweeps and keep clocks separate from allocation tracing."""
    program, _, items, _, source_id, _, _ = prepared
    route_orders = tuple(permutations(ROUTES))
    start = 0 if seed == 37 else 1
    spans = {"interpret": None, "encode_publication": gate}
    for boundary in BOUNDARIES:
        for route in ROUTES:
            sweep(resource, program, items, route, spans[boundary], source_id)
    blocks = []
    for kind, rounds in (("clock", 2), ("heap", 1)):
        for repetition in range(rounds):
            boundaries = BOUNDARIES if (start + repetition) % 2 == 0 else BOUNDARIES[::-1]
            for block, order in enumerate(route_orders):
                for boundary in boundaries:
                    samples = {}
                    for route in order:
                        gc.collect()
                        if kind == "clock":
                            assert not tracemalloc.is_tracing()
                            wall = time.perf_counter_ns()
                            cpu = time.process_time_ns()
                            sweep(resource, program, items, route, spans[boundary], source_id)
                            samples[route] = {
                                "cpu_ns": time.process_time_ns() - cpu,
                                "wall_ns": time.perf_counter_ns() - wall,
                            }
                        else:
                            tracemalloc.start(1)
                            try:
                                baseline, _ = tracemalloc.get_traced_memory()
                                tracemalloc.reset_peak()
                                sweep(resource, program, items, route, spans[boundary], source_id)
                                _, peak = tracemalloc.get_traced_memory()
                            finally:
                                tracemalloc.stop()
                            samples[route] = {"traced_peak_delta_bytes": peak - baseline}
                        assert all(value > 0 for value in samples[route].values())
                    blocks.append({"kind": kind, "repetition": repetition, "block": block,
                                   "boundary": boundary, "order": list(order), "samples": samples})
    return blocks


def main():
    """Measure only the preregistered profile and report raw paired sweeps on stdout."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cpu", type=int, required=True)
    options = parser.parse_args()
    available = sorted(os.sched_getaffinity(0))
    assert options.cpu in available
    os.sched_setaffinity(0, {options.cpu})
    seed = int(os.environ["PYTHONHASHSEED"])
    assert seed in PROTOCOL["measurement"]["hash_seeds"] and gc.isenabled()
    assert platform.python_version() == "3.12.14"
    sys.path.insert(0, str(PARSED))
    resource = load("parsed_cost_reference", PARSED / "run.py")
    gate = load("parsed_cost_gate", GATE)
    prepared = prepare(resource, gate)
    scope = check_scope(resource, gate, prepared)
    blocks = measures(resource, gate, prepared, seed)
    cpu_name = next(line.partition(":")[2].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                    if line.startswith("model name"))
    raw = {
        "registry_study_id": PROTOCOL["registry_study_id"], "source_revision": PROTOCOL["source_revision"],
        "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(), "scope": scope,
        "python": platform.python_version(), "platform": platform.platform(), "cpu_model": cpu_name,
        "available_cpus": available, "pinned_cpu": options.cpu, "hash_seed": seed,
        "cpu_quota": Path("/sys/fs/cgroup/cpu.max").read_text().strip(),
        "sqlite_version_imported_but_not_measured": sqlite3.sqlite_version,
        "clock": {label: {"implementation": info.implementation, "resolution_seconds": info.resolution}
                  for label in ("process_time", "perf_counter") for info in (time.get_clock_info(label),)},
        "blocks": blocks,
    }
    print(json.dumps(raw, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

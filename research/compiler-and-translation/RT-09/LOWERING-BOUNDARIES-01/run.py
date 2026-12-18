"""Compare real C execution after direct SPG and normalized IR translation."""

import argparse
import ast
from dataclasses import replace
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
from random import Random
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from emit import direct, ordered

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOTYPE = ROOT / "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
sys.path.insert(0, str(PROTOTYPE))
from src.spg_ordered_lowering import lower
from src.spg_representation import FuelExhausted, compile_program, observe
from tests.test_spg_representation import dispatch_program, replace_body

ENTRY = "late"
SEED = 901
INPUTS = tuple(product(range(-3, 4), (0, 1, 2, 5)))


def corpus(mode, provider, difference):
    """Use a typed body with a conditional, ordered effects and one exact or bound call."""
    program = dispatch_program()
    program = replace(program, bindings={"provider": provider}, operations={
        **program.operations, ENTRY: replace(program.operations[ENTRY], contract="entry_traces"),
    }, contracts={**program.contracts, "entry_traces": (("test", "argument", "first", "last"), ("test", "fallback"))})
    target = "provider" if mode == "op" else "primary"
    source = (f'({mode}("{target}", emit("argument", n)) + ({difference})\n'
              f' if emit("test", n == 0) else emit("fallback", n + ({difference})))')
    return replace_body(program, ENTRY, source)


def source_site_table(program, graph):
    """Derive an independent source-location roster for reachable calls and effects."""
    mapping = graph.snapshot.mapping
    addresses = {slot: mapping[f"implementation:{slot}"] for slot in program.implementations}
    source_slots = {identity: slot for slot, identity in addresses.items()}
    assert len(source_slots) == len(addresses)
    sites = {}

    def collect(node, records):
        if isinstance(node, ast.Call):
            form, arg = node.func.id, node.args[0].value
            pos = (node.lineno, node.col_offset, node.end_lineno, node.end_col_offset)
            if form == "emit":
                records.append(("event", arg, *pos))
            for operand in node.args[1:]:
                collect(operand, records)
            if form in ("op", "pin"):
                target = program.bindings[arg] if form == "op" else arg
                records.append(("call", addresses[target], *pos))
        else:
            for child in ast.iter_child_nodes(node):
                collect(child, records)

    for slot, definition in program.implementations.items():
        rows = []
        collect(ast.parse(definition.body, mode="eval"), rows)
        sites[addresses[slot]] = rows
    return sites, {key: f"f{index}" for index, key in enumerate(sorted(source_slots))}, source_slots


def expect(value, fuel, selected_provider, difference):
    """Calculate expected observations independently of the C emitters and IR executor."""
    if fuel == 0:
        return ["fuel", ENTRY]
    if value != 0:
        return ["test", "fallback", "ok", str(value + difference)]
    if fuel == 1:
        return ["test", "argument", "fuel", selected_provider]
    return ["test", "argument", "first", "last", "ok", str((1 if selected_provider == "primary" else 2) + difference)]


def measure(action):
    """Return a stage value with its isolated wall-clock observation."""
    start = perf_counter_ns()
    result = action()
    return result, perf_counter_ns() - start


def command(*arguments):
    """Run a pinned C tool or generated executable."""
    return subprocess.check_output([str(a) for a in arguments], text=True, timeout=20)


def sha(path):
    """Pin source and executable bytes."""
    return sha256(path.read_bytes()).hexdigest()


def variant(cc, scratch, mode, provider, difference, rng, repetitions):
    """Run both translation routes on one exact graph under identical target settings."""
    program = corpus(mode, provider, difference)
    graph = compile_program(program)
    entry = graph.snapshot.mapping[f"implementation:{ENTRY}"]
    sites, names, slots = source_site_table(program, graph)
    callee = provider if mode == "op" else "primary"
    oracle = [expect(n, budget, callee, difference) for n, budget in INPUTS]
    allowed = program.contracts["entry_traces"]
    entry_contract = graph.snapshot.mapping["contract:entry_traces"]
    callee_contract = graph.snapshot.mapping["contract:provider"]
    assert set(map(tuple, graph.store.get(entry_contract).payload)) == set(allowed)
    assert set(map(tuple, graph.store.get(callee_contract).payload)) == set(program.contracts["provider"])
    for (value, fuel), expected in zip(INPUTS, oracle):
        prefix = tuple(expected[:-2])
        assert (any(trace[:len(prefix)] == prefix for trace in allowed)
                if "fuel" in expected else prefix in allowed), expected
        if "fuel" in expected:
            try:
                observe(graph, ENTRY, (value,), fuel=fuel)
            except FuelExhausted:
                continue
            raise AssertionError((value, fuel, expected))
        result, trace = observe(graph, ENTRY, (value,), fuel=fuel)
        assert [*trace, "ok", str(result)] == expected
    timing = []
    for _ in range(repetitions):
        modes = ["direct", "ordered"]
        rng.shuffle(modes)
        sample = {"order": modes}
        for route in modes:
            if route == "direct":
                direct_source, elapsed = measure(lambda: direct(graph, entry, sites, names, slots))
                sample["direct_c_ns"] = elapsed
            else:
                ir, normalize = measure(lambda: lower(graph, ENTRY))
                ordered_source, emit = measure(lambda: ordered(ir, sites, names, slots))
                sample.update(normalize_ns=normalize, ir_to_c_ns=emit)
        assert direct_source.records == ordered_source.records
        timing.append(sample)

    results = []
    for optimization in ("-O0", "-O2"):
        modes = [("direct", direct_source), ("ordered", ordered_source)]
        rng.shuffle(modes)
        for route, output in modes:
            path = scratch / "translation.c"
            image = scratch / "native"
            path.write_text(output.source)
            _, elapsed = measure(lambda: command(cc, "-std=c17", "-Werror", optimization, path, "-o", image))
            observations = [command(image, value, fuel).split() for value, fuel in INPUTS]
            assert observations == oracle, (mode, provider, difference, route, optimization, observations)
            results.append({"route": route, "optimization": optimization, "compile_link_ns": elapsed,
                            "c_sha256": sha(path), "native_sha256": sha(image), "observations": observations})

    mutated = ordered(ir, sites, names, slots, reverse_events=True)
    path = scratch / "mutation.c"
    image = scratch / "mutation"
    path.write_text(mutated.source)
    command(cc, "-std=c17", "-Werror", "-O2", path, "-o", image)
    mutation = command(image, 0, 2).split()
    good = expect(0, 2, callee, difference)
    assert mutation[-2:] == good[-2:] and mutation[2:4] == list(reversed(good[2:4])), (mutation, good)
    diagnostics = {}
    for route, output in (("direct", direct_source), ("ordered", ordered_source)):
        invalid = scratch / "diagnostic.c"
        invalid.write_text(output.source.replace('event("fallback")', 'invalid_source_marker("fallback")'))
        result = subprocess.run([str(cc), "-std=c17", "-Werror", "-fsyntax-only", str(invalid)],
                                capture_output=True, text=True, timeout=20)
        assert result.returncode != 0 and "late.rt05:2:" in result.stderr, result.stderr
        diagnostics[route] = "late.rt05:2"
    return {"call_mode": mode, "binding": provider, "offset": difference, "selected_provider": callee,
            "entry": entry, "lowered_ir_identity": ir.identity, "source_bodies": {
                name: program.implementations[name].body for name in sorted(program.implementations)
            }, "source_slots": slots, "location_and_call_roster": direct_source.records,
            "trace_obligation": {"allowed": allowed, "entry_contract": entry_contract, "callee_contract": callee_contract},
            "synthetic_gcc_diagnostics": diagnostics,
            "timings": timing, "native": results, "mutant": {"observed": mutation, "expected": good}}


def main():
    """Collect bounded exact native results and per-stage cost on a pinned host."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cc", type=lambda arg: Path(arg).resolve(strict=True))
    parser.add_argument("--repetitions", type=int, default=21)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    rng = Random(SEED)
    variants = list(product(("op", "pin"), ("primary", "alternate"), (-2, 0, 2)))
    rng.shuffle(variants)
    if args.smoke:
        variants = variants[:1]
    with TemporaryDirectory(prefix="llmlang-lowering-boundaries-") as directory:
        rows = [variant(args.cc, Path(directory), *item, rng, args.repetitions) for item in variants]
    times = [sample for row in rows for sample in row["timings"]]
    fields = ("direct_c_ns", "normalize_ns", "ir_to_c_ns")
    print(json.dumps({
        "python": platform.python_version(), "kernel": platform.release(), "affinity": sorted(os.sched_getaffinity(0)),
        "cpu": next(line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                    if line.startswith("model name")),
        "compiler": {"version": command(args.cc, "--version").splitlines()[0], "sha256": sha(args.cc)},
        "sources": {str(p.relative_to(ROOT)): sha(p) for p in (
            Path(__file__), HERE / "emit.py", PROTOTYPE / "src/spg_representation.py",
            PROTOTYPE / "src/spg_ordered_lowering.py", PROTOTYPE / "tests/test_spg_representation.py",
        )},
        "repetitions": args.repetitions, "seed": SEED, "inputs": INPUTS, "variants": rows,
        "stage_medians_ns": {field: median(sample[field] for sample in times) for field in fields},
    }, indent=2))


if __name__ == "__main__":
    main()

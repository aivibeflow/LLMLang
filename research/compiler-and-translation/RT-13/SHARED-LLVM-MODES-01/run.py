"""Run identical scoped LLVM IR through AOT and ORC at two optimization intents."""

import argparse
from hashlib import sha256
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

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FIXTURE = HERE.parents[1] / "PROTOTYPES/LLVM-PRESERVATION-01"
sys.path.insert(0, str(FIXTURE))
from checked_add_replay import variants
from integer_fixture import SOURCE, compile_source, evaluate
from llvm_integer_probe import CPU, TRIPLE, _BOUNDARIES, _ERRORS, lower

WORKLOADS = ("checked_sadd", "checked_sdiv", "checked_shl")
MODES = (("aot", 0), ("aot", 3), ("orc", 0), ("orc", 3))
SEED = 134
SENTINEL = 0xABAD1234


def execute(args, *, source=None, check=True):
    """Execute a pinned tool with a bounded duration and recorded diagnostics."""
    return subprocess.run(args, input=source, capture_output=True, text=True, check=check, timeout=45)


def vectors(work, program):
    """Generate reference rows from the exact earlier boundary and seeded corpus."""
    random = Random(SEED)
    pairs = [(a, b) for a in _BOUNDARIES for b in _BOUNDARIES]
    pairs += [(random.getrandbits(32), random.getrandbits(32)) for _ in range(256)]
    rows = []
    for a, b in pairs:
        for enabled in (0, 1):
            result = evaluate(program, a, b, bool(enabled))
            status = 0 if result.status == "ok" else _ERRORS[result.status]
            value = result.value if result.value is not None else SENTINEL
            effects = list(result.events) + [0] * (2 - len(result.events))
            rows.append((a, b, enabled, status, value, len(result.events), *effects))
    work.write_text(f"{len(rows)}\n" + "\n".join(" ".join(map(str, row)) for row in rows) + "\n")
    return len(rows)


def build(args, work, mode, level, text, driver):
    """Lower shared bitcode to a native executable or an ORC input image."""
    module = work / "optimized.bc"
    start = perf_counter_ns()
    execute([args.opt, f"-passes=verify,default<O{level}>,verify", "-o", module, "-"], source=text)
    if mode == "aot":
        obj = work / "module.o"
        artifact = work / "checked"
        execute([args.llc, f"-mtriple={TRIPLE}", f"-mcpu={CPU}", f"-O={level}", "-relocation-model=pic",
                 "-filetype=obj", module, "-o", obj])
        execute([args.clang, driver["obj"], obj, "-o", artifact])
        command = [artifact]
    else:
        artifact = work / "linked.bc"
        execute([args.link, driver["bc"], module, "-o", artifact])
        command = [args.lli, "--jit-kind=orc", f"-O{level}", artifact]
    duration = perf_counter_ns() - start
    return artifact, command, duration


def probe(args, directory, repetitions):
    """Measure all preserving input modules and refuse a semantic effect-order control."""
    driver = {extension: directory / f"driver.{extension}" for extension in ("bc", "obj")}
    for file, flags in ((driver["bc"], ["-emit-llvm"]), (driver["obj"], [])):
        execute([args.clang, "-O2", "-std=c17", *flags, "-c", HERE / "check.c", "-o", file])

    programs = {name: compile_source(SOURCE.replace("operation", name)) for name in WORKLOADS}
    sources = {name: lower((program,)) for name, program in programs.items()}
    paths = {name: directory / f"{name}.txt" for name in WORKLOADS}
    sizes = {name: vectors(paths[name], programs[name]) for name in WORKLOADS}

    rows = []
    random = Random(SEED)
    for trial in range(repetitions):
        pairs = [(name, mode, level) for name in WORKLOADS for mode, level in MODES]
        random.shuffle(pairs)
        for name, mode, level in pairs:
            work = directory / f"{trial}-{name}-{mode}-{level}"
            work.mkdir()
            artifact, command, duration = build(args, work, mode, level, sources[name], driver)
            start = perf_counter_ns()
            result = execute([*command, paths[name]])
            wall = perf_counter_ns() - start
            conformance = json.loads(result.stdout)
            assert conformance["checked"] == 8 * sizes[name]
            rows.append({"trial": trial, "workload": name, "mode": mode, "level": level,
                         "build_ns": duration, "process_ns": wall, **conformance,
                         "artifact_bytes": artifact.stat().st_size,
                         "artifact_sha256": sha256(artifact.read_bytes()).hexdigest()})

    controls = {}
    mutation = variants(sources["checked_sadd"])["reverse_effects"]
    for mode, level in MODES:
        work = directory / f"mutant-{mode}-{level}"
        work.mkdir()
        _, command, _ = build(args, work, mode, level, mutation, driver)
        result = execute([*command, paths["checked_sadd"]], check=False)
        assert result.returncode == 6 and "oracle disagreement" in result.stderr, result
        controls[f"{mode}/O{level}"] = {"exit": result.returncode, "diagnostic": result.stderr.strip()}
    counts = {name: {"vectors": sizes[name], "ir_sha256": sha256(sources[name].encode()).hexdigest(),
                     "oracle_sha256": sha256(paths[name].read_bytes()).hexdigest()} for name in WORKLOADS}
    summary = {}
    for name in WORKLOADS:
        for mode, level in MODES:
            matching = [row for row in rows if (row["workload"], row["mode"], row["level"]) == (name, mode, level)]
            summary[f"{name}/{mode}/O{level}"] = {
                field: median(row[field] for row in matching)
                for field in ("build_ns", "process_ns", "check_wall_ns", "artifact_bytes")
            }
    return {"workloads": counts, "controls": controls, "summary": summary, "measurements": rows}


def main():
    """Pin all tool digests and emit workload and sample identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    tools = ("clang", "opt", "llc", "link", "lli")
    for name in tools:
        parser.add_argument(f"--{name}", type=lambda path: Path(path).resolve(strict=True), required=True)
    parser.add_argument("--repetitions", type=int, default=30)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-llvm-modes-") as temp:
        outcome = probe(args, Path(temp), args.repetitions)
    inputs = (Path(__file__), HERE / "check.c", *(FIXTURE / name for name in
              ("integer_fixture.py", "llvm_integer_probe.py", "checked_add_replay.py")))
    print(json.dumps({
        "python": platform.python_version(), "kernel": platform.release(), "cpu": CPU, "target": TRIPLE,
        "cpu_affinity": sorted(os.sched_getaffinity(0)), "seed": SEED, "repetitions": args.repetitions,
        "inputs": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in inputs},
        "tools": {name: {"version": execute([getattr(args, name), "--version"]).stdout.splitlines()[0],
                         "sha256": sha256(getattr(args, name).read_bytes()).hexdigest()} for name in tools},
        **outcome,
    }, indent=2))


if __name__ == "__main__":
    main()

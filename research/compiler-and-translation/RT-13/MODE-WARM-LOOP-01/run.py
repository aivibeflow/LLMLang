"""Measure prepared LLVM modes using a shared native call loop."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
from random import Random
import runpy
import shlex
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
PIN = PLAN["baseline"]
RT = Path("research/compiler-and-translation/RT-13")
MODES = ("aot_O0", "aot_O3", "orc_O3")
M = PLAN["measurement"]


def execute(*args, expected=0):
    proc = subprocess.run(args, text=True, capture_output=True, timeout=60,
                          env={**os.environ, "LC_ALL": "C"})
    if proc.returncode != expected or proc.stderr:
        raise RuntimeError((list(map(str, args)), proc.returncode, proc.stdout[:200], proc.stderr))
    return proc.stdout


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def bound(checkout, relative):
    current = checkout / relative
    exact = subprocess.check_output(["git", "show", f"{PIN}:{relative}"], cwd=checkout)
    assert current.read_bytes() == exact
    return current


def inputs(checkout, work):
    old = RT / "JIT-SHARED-CONFORMANCE-01"
    tools = runpy.run_path(str(bound(checkout, old / "run.py")))
    models = runpy.run_path(str(bound(checkout, RT / "DWARF-ORIGINS-01/run.py")))
    orc = bound(checkout, RT / "JIT-MATERIALIZATION-01/orc.cpp")
    prior = json.loads(bound(checkout, old / "evidence.json").read_text())
    for name, exact in prior["oracle_sources_sha256"].items():
        assert digest(tools["FIXTURE"] / name) == exact
    source = tools["SOURCE"].replace("operation", "checked_sadd")
    program, cases = tools["compile_source"](source), tools["cases"]()
    results = [tools["reference"](program, case) for case in cases]
    assert tools["digest_rows"](results) == prior["reference_sha256"]
    assert len(cases) == prior["vectors_per_policy_and_profile"] == 4596
    vectors = "".join(" ".join(map(str, case)) + "\n" for case in cases)
    assert sha256(vectors.encode()).hexdigest() == prior["input_sha256"]

    batch_sum, rows = 0, []
    for case, outcome in zip(cases, results, strict=True):
        effects = outcome["effects"]
        assert 0 < len(effects) <= 2
        first, second = (effects + [0, 0])[:2]
        status, slot, count = outcome["status"], outcome["out_slot"], len(effects)
        rows.append(" ".join(map(str, (*case, status, slot, count, first, second))))
        batch_sum += slot + status * 3 + count * 5 + first * 7 + second * 11
    table = work / "oracle.txt"
    table.write_text("\n".join(rows) + "\n")

    ir = tools["lower"]((program,))
    variants = {"reference": models["add_llvm_debug"](ir, models["origins"](source)),
                "reverse": tools["variants"](ir)["reverse_effects"]}
    prefix, suffix = orc.read_text().split("int main(", 1)
    assert suffix.startswith("int argc")
    launch_source = work / "orc.cpp"
    launch_source.write_text(prefix + (HERE / "orc-main.cpp.in").read_text())
    return table, launch_source, variants, batch_sum, prior


def prepare(args, work, generated, variants):
    shared, stub = work / "driver.o", work / "aot.o"
    for name, obj in (("driver.c", shared), ("aot.c", stub)):
        execute(args.cc, "-std=c17", "-O2", "-Wall", "-Wextra", "-Werror", "-c", HERE / name, "-o", obj)
    llvm = args.llvm_bin
    flags = shlex.split(execute(llvm / "llvm-config", "--cxxflags"))
    orc = work / "orc"
    start = perf_counter_ns()
    execute(args.cxx, *flags, "-std=c++17", "-O2", generated, shared, args.llvm_library, "-o", orc)
    orc_build = perf_counter_ns() - start
    paths, times = {}, {}
    for variant, text in variants.items():
        source = work / f"{variant}.ll"
        source.write_text(text)
        paths[variant, "orc_O3"] = [orc, source]
        for mode, level in (("aot_O0", 0), ("aot_O3", 3)):
            target = work / f"{variant}-{mode}"
            opt, obj = target.with_suffix(".bc"), target.with_suffix(".o")
            start = perf_counter_ns()
            execute(llvm / "opt", f"-passes=verify,default<O{level}>,verify", "-o", opt, source)
            execute(llvm / "llc", f"-O={level}", "-mtriple=x86_64-unknown-linux-gnu",
                    "-mcpu=x86-64", "-relocation-model=pic", "-filetype=obj", opt, "-o", obj)
            execute(args.cc, "-Wl,--build-id=none", shared, stub, obj, "-o", target)
            paths[variant, mode] = [target]
            times[variant, mode] = perf_counter_ns() - start
    return shared, paths, times, orc_build


def observe(args, work):
    table, generated, variants, batch_sum, prior = inputs(args.checkout, work)
    shared, paths, times, orc_build = prepare(args, work, generated, variants)
    mask = (1 << 64) - 1
    warm_sum = (batch_sum * M["warm_repetitions"]) & mask
    timed_sum = (batch_sum * M["timed_repetitions"]) & mask
    controls = {}
    for mode in MODES:
        lines = execute(*paths["reverse", mode], table, expected=3).splitlines()
        assert lines[0] == "mismatch 3661" and not any(line.startswith("warm ") for line in lines)
        controls[mode] = 3661
    random, samples = Random(args.seed), []
    for batch in range(M["batches_per_seed"]):
        order = list(MODES)
        random.shuffle(order)
        for index, mode in enumerate(order):
            start = perf_counter_ns()
            lines = execute(*paths["reference", mode], table).splitlines()
            whole = perf_counter_ns() - start
            name, duration, warm, timed = lines[0].split()
            assert name == "warm" and (int(warm), int(timed)) == (warm_sum, timed_sum)
            materialization = None
            if mode == "orc_O3":
                label, value = lines[1].split()
                assert label == "materialization"
                materialization = int(value)
            samples.append({"mode": mode, "batch": batch, "order": index, "warm_ns": int(duration),
                            "materialization_ns": materialization, "whole_process_ns": whole,
                            "warmup_sum": int(warm), "timed_sum": int(timed)})
    return {
        "baseline": PIN, "seed": args.seed, "host": platform.release(),
        "affinity": sorted(os.sched_getaffinity(0)),
        "tool_versions": {k: execute(tool, "--version").splitlines()[0]
                          for k, tool in (("c", args.cc), ("cxx", args.cxx), ("llvm", args.llvm_bin / "opt"))},
        "source_sha256": prior["fixture_source_sha256"], "reference_sha256": prior["reference_sha256"],
        "llvm_library_sha256": digest(args.llvm_library),
        "oracle_table_sha256": digest(table), "shared_driver_object_sha256": digest(shared),
        "input_sha256": prior["input_sha256"], "calls_per_timed_sample": 4596 * M["timed_repetitions"],
        "negative_controls": controls, "orc_host_preparation_ns": orc_build,
        "reference_artifacts": {mode: {"files": [digest(f) for f in paths["reference", mode]],
                                       "preparation_ns": times.get(("reference", mode))}
                                for mode in MODES},
        "warm_checksum": warm_sum, "timed_checksum": timed_sum, "samples": samples,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", required=True, type=Path)
    parser.add_argument("--llvm-bin", required=True, type=Path)
    parser.add_argument("--llvm-library", required=True, type=Path)
    parser.add_argument("--cc", default="/usr/bin/gcc")
    parser.add_argument("--cxx", default="/usr/bin/g++")
    parser.add_argument("--seed", required=True, type=int, choices=M["order_seeds"])
    args = parser.parse_args()
    assert len(os.sched_getaffinity(0)) == 1
    with TemporaryDirectory(prefix="llmlang-matched-warm-") as directory:
        print(json.dumps(observe(args, Path(directory)), indent=2, sort_keys=True))

"""Measure Cranelift and LLVM mode alternatives with one exact warm-loop object."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
from random import Random
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
PLAN_PATH = HERE / "protocol.json"
PLAN = json.loads(PLAN_PATH.read_bytes())
RT = Path("research/compiler-and-translation/RT-13")
MEASURE = PLAN["measurement"]
MODES = MEASURE["modes"]
PRIOR = RT / "MODE-WARM-LOOP-01"
CRANELIFT = RT / "cranelift-checked-add"
DIRECT = {"cranelift_codegen": "bf011901b7214749", "cranelift_frontend": "d69d34ef910b001a",
          "cranelift_jit": "d3bc0e1a488f38e6", "cranelift_module": "6c2928047e48cd91",
          "cranelift_native": "e65e368cfbfca6ab"}
RUSTC = "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed"
TARGETS = ("x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu")


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def run(*args, code=0):
    process = subprocess.run(args, capture_output=True, text=True, timeout=60, env={**os.environ, "LC_ALL": "C"})
    if process.returncode != code or process.stderr:
        raise RuntimeError((list(map(str, args)), process.returncode, process.stdout[:200], process.stderr))
    return process.stdout


def bound(checkout, relative):
    actual = checkout / relative
    pinned = subprocess.check_output(["git", "-C", checkout, "show", f'{PLAN["baseline"]}:{relative}'], timeout=30)
    assert actual.read_bytes() == pinned, relative
    return actual


def availability(args, work):
    """Check compiler metadata and guest C runtime separately under the offline configuration."""
    rustc = args.rustc
    assert digest(rustc) == RUSTC
    version = run(rustc, "-vV")
    sysroot = Path(run(rustc, "--print", "sysroot").strip())
    guest = args.c_sysroot / "usr/aarch64-linux-gnu/lib"
    dependencies = {}
    for filename in ("ld-linux-aarch64.so.1", "libc.so.6"):
        artifact = guest / filename
        header = run("readelf", "-h", artifact)
        assert "AArch64" in header
        dependencies[filename] = digest(artifact)
    result = {"rustc_version": version, "rustc_sha256": digest(rustc), "guest_C_runtime": dependencies,
              "guest_runner_sha256": digest(args.qemu), "guest_runner_version": run(args.qemu, "--version").splitlines()[0],
              "metadata_source_sha256": digest(HERE / "metadata.rs"), "targets": {}}
    for target in TARGETS:
        library = sysroot / "lib/rustlib" / target / "lib"
        packages = {path.name: digest(path) for path in sorted(library.glob("libstd-*.rlib"))}
        target_libdir = Path(run(rustc, "--target", target, "--print", "target-libdir").strip())
        assert target_libdir == library
        output = work / f"{target}.rmeta"
        command = [rustc, "--target", target, "--emit=metadata", HERE / "metadata.rs", "-o", output]
        check = subprocess.run(command, capture_output=True, text=True, timeout=10, env={**os.environ, "LC_ALL": "C"})
        if target == TARGETS[0]:
            assert check.returncode == 0 and output.is_file() and packages and not check.stderr
        else:
            assert check.returncode != 0 and "E0463" in check.stderr and not packages and not output.exists()
        result["targets"][target] = {"stdlib": packages, "exit": check.returncode, "stdout": check.stdout,
                                     "stderr": check.stderr, "metadata_created": output.exists()}
    result["available_rustlib_targets"] = sorted(child.name for child in (sysroot / "lib/rustlib").iterdir()
                                                if (child / "lib").is_dir())
    return result


def cached_externs(args):
    """Use the direct crates identified by the archived checked-add Cargo fingerprint."""
    cache = args.dependencies
    fingerprint = cache.parent / ".fingerprint"
    historical = next(fingerprint.glob("llmlang-rt13-cranelift-probe-*/bin-llmlang-rt13-cranelift-probe.json"))
    expected = {name: value for _, name, _, value in json.loads(historical.read_bytes())["deps"]}
    paths, identities = {}, {}
    for name, suffix in DIRECT.items():
        recorded = fingerprint / (name.replace("_", "-") + "-" + suffix) / ("lib-" + name)
        value = int.from_bytes(bytes.fromhex(recorded.read_text()), "little")
        assert value == expected[name]
        path = cache / f"lib{name}-{suffix}.rlib"
        paths[name] = path
        identities[name] = {"name": path.name, "sha256": digest(path), "fingerprint": recorded.read_text()}
    return paths, {"historical_fingerprint_sha256": digest(historical), "direct": identities}


def build_cranelift(args, work, shared, source):
    """Retain the exact checked-add lowerer and replace only its launch wrapper."""
    text = source.read_text()
    before, tail = text.split("fn make_entry(", 1)
    original, _ = tail.split("\nfn main()", 1)
    implementation = "fn make_entry(" + original
    imports = before.split("use std::cell", 1)[0] + "use std::io;\n\n"
    local_types = before.split("type Emit", 1)[1].split("\nthread_local!", 1)[0]
    policies = before.split("#[derive(Clone, Copy, PartialEq, Eq)]", 1)[1]
    launch = work / "cranelift.rs"
    launch.write_text(imports + "type Emit" + local_types + "\n#[derive(Clone, Copy, PartialEq, Eq)]"
                      + policies + implementation + "\n" + (HERE / "launcher.rs.in").read_text())
    externs, deps = cached_externs(args)
    target = work / "cranelift"
    start = perf_counter_ns()
    run(args.rustc, "--edition=2021", "--crate-name", "rt13_matched_cranelift", "-C", "opt-level=1",
        "-C", "link-arg=-Wl,--build-id=none", "-C", f"link-arg={shared}", "--remap-path-prefix", f"{work}=/rt13",
        "-L", f"dependency={args.dependencies}",
        *(entry for name, path in externs.items() for entry in ("--extern", f"{name}={path}")), launch, "-o", target)
    preparation = perf_counter_ns() - start
    return target, {"preparation_ns": preparation, "source_sha256": digest(launch),
                    "exact_make_entry_sha256": sha256(implementation.encode()).hexdigest(), "dependencies": deps}


def loaded(executable):
    """Identify loader-visible dependencies while keeping ASLR addresses out of the ledger."""
    paths = {}
    for line in run("ldd", executable).splitlines():
        matched = re.search(r"(?:=>\s+)?(/\S+) \(0x[0-9a-f]+\)", line)
        if matched:
            path = Path(matched[1])
            paths[path.name] = digest(path)
        elif "linux-vdso.so" not in line:
            raise AssertionError(line)
    return paths


def measure(args, work):
    inputs = [PRIOR / name for name in ("run.py", "protocol.json", "driver.c", "aot.c", "orc-main.cpp.in", "37.json")]
    inputs += [CRANELIFT / name for name in ("Cargo.lock", "Cargo.toml", "src/main.rs", "results.json")]
    source_ids = {str(path): digest(bound(args.checkout, path)) for path in inputs}
    targets = availability(args, work)
    old = runpy.run_path(str(args.checkout / PRIOR / "run.py"))
    expected = json.loads((args.checkout / PRIOR / "37.json").read_bytes())
    historic = json.loads((args.checkout / CRANELIFT / "results.json").read_bytes())
    table, orc, variants, batch_sum, prior = old["inputs"](args.checkout, work)
    shared, commands, preparation, orc_build = old["prepare"](args, work, orc, variants)
    rust, adapter = build_cranelift(args, work, shared, args.checkout / CRANELIFT / "src/main.rs")
    assert digest(shared) == expected["shared_driver_object_sha256"] and digest(table) == expected["oracle_table_sha256"]
    rust_code, rust_clif = work / "output.bin", work / "output.clif"
    preserving = historic["profiles"]["cranelift_speed"]

    def command(variant, mode):
        if mode == "cranelift_speed":
            return [rust, variant, table, rust_clif, rust_code]
        return [*commands[variant, mode], table]

    results = {}
    for mode in MODES:
        response = run(*command("reverse", mode), code=3).splitlines()
        assert response[0] == "mismatch 3661" and not any(line.startswith("warm ") for line in response)
        results[mode] = 3661

    checksum = lambda rounds: (batch_sum * rounds) % (1 << 64)
    shuffle, samples = Random(args.seed), []
    for batch in range(MEASURE["batches_per_seed"]):
        roster = list(MODES)
        shuffle.shuffle(roster)
        for position, mode in enumerate(roster):
            start = perf_counter_ns()
            output = run(*command("reference", mode)).splitlines()
            process_ns = perf_counter_ns() - start
            tag, duration, warm, timed = output[0].split()
            assert tag == "warm" and [int(warm), int(timed)] == [checksum(500), checksum(1000)]
            elapsed = None
            if mode in ("orc_O3", "cranelift_speed"):
                label, materialization = output[1].split()
                assert label == "materialization"
                elapsed = int(materialization)
                if mode == "cranelift_speed":
                    assert digest(rust_clif) == preserving["clif_sha256"]
                    assert digest(rust_code) == preserving["machine_sha256"] and rust_code.stat().st_size == preserving["function_bytes"]
            samples.append({"mode": mode, "batch": batch, "order": position, "warm_ns": int(duration),
                            "materialization_ns": elapsed, "process_ns": process_ns,
                            "warmup_sum": int(warm), "timed_sum": int(timed)})
    artifacts = {}
    for mode in MODES:
        files = [rust] if mode == "cranelift_speed" else commands["reference", mode]
        artifacts[mode] = {"file_sha256": [digest(file) for file in files], "file_bytes": [file.stat().st_size for file in files],
                           "loaded_dependencies": loaded(files[0]),
                           "preparation_ns": adapter["preparation_ns"] if mode == "cranelift_speed" else
                           orc_build if mode == "orc_O3" else preparation["reference", mode]}
    return {"baseline": PLAN["baseline"], "seed": args.seed, "toolchain": {
                name: run(path, "--version").splitlines()[0] for name, path in
                (("gcc", args.cc), ("g++", args.cxx), ("llvm", args.llvm_bin / "opt"))},
            "host": platform.release(), "affinity": sorted(os.sched_getaffinity(0)),
            "cpu_model": re.search(r"^model name\s+: (.+)$", Path("/proc/cpuinfo").read_text(), re.MULTILINE)[1],
            "offline_availability": targets, "sources": source_ids, "protocol_sha256": digest(PLAN_PATH),
            "runner_sha256": digest(Path(__file__)), "launcher_template_sha256": digest(HERE / "launcher.rs.in"),
            "llvm_library_sha256": digest(args.llvm_library), "shared_driver_sha256": digest(shared),
            "oracle_table_sha256": digest(table), "reference_sha256": prior["reference_sha256"],
            "input_sha256": prior["input_sha256"], "correctness_cases": 4596,
            "warm_calls": 4596 * 500, "timed_calls": 4596 * 1000,
            "negative_controls": results, "machine_code": preserving, "adapter": adapter,
            "artifacts": artifacts, "samples": samples}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("checkout", "rustc", "dependencies", "llvm-bin", "llvm-library", "c-sysroot", "qemu"):
        parser.add_argument("--" + option, required=True, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--cc", default="/usr/bin/gcc")
    parser.add_argument("--cxx", default="/usr/bin/g++")
    parser.add_argument("--seed", choices=MEASURE["order_seeds"], type=int, required=True)
    args = parser.parse_args()
    assert os.sched_getaffinity(0) == {MEASURE["cpu"]}
    with TemporaryDirectory(prefix="rt13-matched-cranelift-") as temporary:
        print(json.dumps(measure(args, Path(temporary)), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

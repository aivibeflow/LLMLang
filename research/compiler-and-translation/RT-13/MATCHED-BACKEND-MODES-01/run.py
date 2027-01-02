"""Check mode-specific AOT debug artifacts and replay the same corpus through JIT."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
from random import Random
import re
import runpy
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from zlib import crc32

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PLAN = json.loads((HERE / "criteria.json").read_text())
JIT = RT / "JIT-SHARED-CONFORMANCE-01"
CPP = RT / "GENERATED-CPP-INTEGERS-01/lower_cpp.py"
DEBUG = RT / "DWARF-ORIGINS-01/run.py"
PINS = {"orc": "1ced92c5fcdbf29dfb88851a9b59903a5fe0b05addf06b312a14bc6192248f6b",
        "cranelift": "0a7c60bbec7d3ca49ecd194b30b18dc48008fd1ce33edca7003a757be48a0abc"}
AOT = PLAN["profiles"][:4]
RUST_PATH = "/llmlang/generated/probe.rs"


def identity(path):
    """Hash exact data or binaries without copying them into the workspace."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def command(*argv, payload=None, directory=None, succeeds=True):
    """Run a bounded tool, preserving expected negative diagnostics separately."""
    result = subprocess.run(argv, input=payload, cwd=directory, text=True, capture_output=True, timeout=45,
                            env={**os.environ, "LC_ALL": "C"})
    if succeeds:
        assert result.returncode == 0 and not result.stderr, (result.args, result.returncode, result.stderr)
    return result


def change(text, before, after):
    """Change exactly one intended source occurrence."""
    assert text.count(before) == 1, before
    return text.replace(before, after)


def mapped_cpp(source, first, last, source_path):
    """Assign known checked source positions to the separately generated C++ callbacks."""
    source = change(source, "    emit(a);", f'#line {first} "{source_path}"\n    emit(a);')
    return change(source, "    emit(value);", f'#line {last} "{source_path}"\n    emit(value);')


def reverse_native(source, language):
    """Keep the failure trace, while reversing both effects after successful addition."""
    source = change(source, "    emit(a);\n", "")
    source = change(source, "    emit(value);", "    emit(value);\n    emit(a);")
    if language == "cpp":
        return change(source, "return 1;", "{ emit(a); return 1; }")
    return change(source, "None => return 1", "None => { emit(a); return 1; }")


def build(args, work, profile, texts, driver):
    """Prepare a native AOT artifact and measure compiler/linker wall time."""
    obj, elf = work / "probe.o", work / "candidate"
    start = perf_counter_ns()
    text = texts[profile]
    if profile.startswith("shared"):
        level = 0 if "debug" in profile else 3
        module = work / "optimized.bc"
        command(args.opt, f"-passes=verify,default<O{level}>,verify", "-o", module, "-", payload=text)
        command(args.llc, f"-O={level}", "-mtriple=x86_64-unknown-linux-gnu", "-mcpu=x86-64",
                "-relocation-model=pic", "-filetype=obj", module, "-o", obj)
    elif profile.startswith("gcc"):
        source = work / "probe.cpp"
        source.write_text(text)
        command(args.cxx, "-std=c++20", "-Og", "-g", "-fno-optimize-sibling-calls", "-fno-exceptions", "-fno-rtti", "-Wall", "-Wextra",
                "-Werror", f"-ffile-prefix-map={work}=/llmlang/generated", "-c", source, "-o", obj)
    elif profile.startswith("rust"):
        source = work / "probe.rs"
        source.write_text(text)
        command(args.rustc, "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
                "--crate-type=lib", "--crate-name=llmlang_mode_probe", "--emit=obj", "-Dwarnings",
                "-Cpanic=abort", "-Cdebug-assertions=no", "-Cdebuginfo=2", "-Copt-level=3",
                "-Ctarget-cpu=x86-64", "-Crelocation-model=pic", "--remap-path-prefix",
                f"{work}=/llmlang/generated", source, "-o", obj)
    else:
        raise ValueError(profile)
    command(args.cc, "-Wl,--no-undefined", "-Wl,--build-id=none", driver, obj, "-o", elf)
    return elf, perf_counter_ns() - start


def split(args, elf):
    """Create the conventional Release split debug file and its linked CRC."""
    data = elf.with_name("candidate.debug")
    command(args.objcopy, "--only-keep-debug", elf, data)
    command(args.objcopy, "--strip-debug", f"--add-gnu-debuglink={data}", elf)
    return data


def debug_link(args, elf, proposed):
    """Check the ELF debuglink filename and CRC against the exact proposed sidecar."""
    # --dump-section reads its source even with a separate disposable output location.
    data = elf.with_name("section")
    copy = elf.with_name("section-copy")
    command(args.objcopy, f"--dump-section=.gnu_debuglink={data}", elf, copy)
    content = data.read_bytes()
    name, padding = content.split(b"\0", maxsplit=1)
    aligned = (len(name) + 1 + 3) & ~3
    assert len(content) == aligned + 4 and not any(padding[:aligned - len(name) - 1])
    embedded, = struct.unpack_from("<I", content, aligned)
    if (name.decode(), embedded) != (proposed.name, crc32(proposed.read_bytes())):
        raise ValueError("debuglink filename or CRC mismatch")
    return {"filename": name.decode(), "crc32": f"{embedded:08x}", "sidecar": identity(proposed)}


def origins(args, elf, debug_file, expected_path, line_map):
    """Resolve the actual indirect callback PCs against LLVM-verified DWARF."""
    layout = command(args.objdump, "--disassemble-symbols=probe_0", "--no-show-raw-insn", elf).stdout
    pcs = re.findall(r"^\s*([0-9a-f]+):\s+callq?\s+\*", layout, re.MULTILINE)
    assert len(pcs) == 2, layout
    verified = command(args.dwarfdump, "--verify", debug_file).stdout
    assert "No errors." in verified, verified
    rows = []
    for pc in pcs:
        raw = command(args.addr2line, "-e", debug_file, "0x" + pc).stdout.strip()
        path, line = raw.rsplit(":", 1)
        match = re.fullmatch(r"([0-9]+)(?: \(discriminator ([0-9]+)\))?", line)
        assert match and path == expected_path, (pc, raw, expected_path)
        lineno, discriminator = match.groups()
        lineno = int(lineno)
        rows.append({"pc": pc, "recorded_path": path, "line": lineno,
                     "discriminator": int(discriminator) if discriminator else None,
                     "origin": lineno if line_map is None else line_map[lineno]})
    return rows


def text_identity(args, elf):
    """Measure code bytes independently of debug metadata and section offsets."""
    binary = elf.with_name("text")
    command(args.objcopy, f"--dump-section=.text={binary}", elf, elf.with_name("text-copy"))
    return identity(binary)


def parse_rows(text):
    """Read the common native status, output and ordered message vocabulary."""
    rows = []
    for line in text.splitlines():
        status, out_slot, *effects = map(int, line.split())
        rows.append({"status": status, "out_slot": out_slot, "effects": effects})
    return rows


def observe(args, work, profile, binary, payload, *, ir=None, mutated=False):
    """Run a fresh candidate process, including its mode-specific startup boundary."""
    start = perf_counter_ns()
    machine = None
    jit_ns = None
    if profile in AOT:
        text = command(binary, payload=payload).stdout
        elapsed = perf_counter_ns() - start
    elif profile == "llvm-orc-O3":
        source, cases = work / "model.ll", work / "cases.txt"
        # This driver consumes files; source and fixture writes precede measurement.
        source.write_text(ir)
        cases.write_text(payload)
        start = perf_counter_ns()
        raw = command(args.orc, "3", "1", source, cases).stdout
        elapsed = perf_counter_ns() - start
        timing, *rows = raw.splitlines()
        label, index, value = timing.split()
        assert label == "time" and index == "0"
        jit_ns = int(value)
        assert all(row.startswith("check ") for row in rows)
        text = "\n".join(row.removeprefix("check ") for row in rows)
    elif profile == "cranelift-speed":
        clif, code = work / "probe.clif", work / "probe.bin"
        policy = "reverse_effects" if mutated else "preserving"
        text = command(args.cranelift, "speed", policy, clif, code, payload=payload).stdout
        elapsed = perf_counter_ns() - start
        machine = clif, code
    else:
        raise ValueError(profile)
    return parse_rows(text), elapsed, jit_ns, machine


def summarize_fault(cases, expected, actual):
    """Produce a common effect diagnostic including the exact first counterexample."""
    mismatches = []
    for case, want, got in zip(cases, expected, actual, strict=True):
        fields = [field for field in want if want[field] != got[field]]
        if fields:
            assert fields == ["effects"], (case, want, got)
            mismatches.append({"code": "OrderedEffectsMismatch", "input": case,
                               "expected": want, "actual": got})
    assert len(mismatches) == 3661, len(mismatches)
    return {"mismatches": len(mismatches), "diagnostic": mismatches[0]}


def main():
    """Run preregistered controls, normal candidates, debug checks and process samples."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("cc", "cxx", "rustc", "opt", "llc", "objcopy", "objdump", "dwarfdump", "addr2line",
                 "readelf", "orc", "cranelift"):
        parser.add_argument(f"--{name}", required=True, type=lambda entry: Path(entry).absolute())
    args = parser.parse_args()
    for name, digest in PINS.items():
        assert identity(getattr(args, name))["sha256"] == digest, name
    prior = runpy.run_path(str(JIT / "run.py"))
    models = runpy.run_path(str(DEBUG))
    cpp = runpy.run_path(str(CPP))
    receipt = json.loads((JIT / "evidence.json").read_text())
    for path, digest in receipt["oracle_sources_sha256"].items():
        assert identity(prior["FIXTURE"] / path)["sha256"] == digest, path
    source = prior["SOURCE"].replace("operation", "checked_sadd")
    program = prior["compile_source"](source)
    cases = prior["cases"]()
    expected = [prior["reference"](program, case) for case in cases]
    digest_rows = prior["digest_rows"]
    assert digest_rows(expected) == receipt["reference_sha256"]
    assert len(cases) == receipt["vectors_per_policy_and_profile"] == 4596
    payload = "".join(f"{a} {b} {enabled}\n" for a, b, enabled in cases)
    assert sha256(payload.encode()).hexdigest() == receipt["input_sha256"]
    sites = models["origins"](source)
    source_path = models["SOURCE_FILE"]
    wanted = [sites[name] for name in ("entry_emit", "result_emit")]
    ir = prior["lower"]((program,))
    llvm_debug = models["add_llvm_debug"](ir, sites)
    rust = models["lower_rust"]((program,))
    cpp_source = cpp["lower"]((program,))
    texts = dict(zip(AOT, (llvm_debug, llvm_debug, mapped_cpp(cpp_source, *wanted, source_path), rust)))
    reverse = prior["variants"](ir)["reverse_effects"]
    faults = dict(zip(AOT, (reverse, reverse, reverse_native(cpp_source, "cpp"), reverse_native(rust, "rust"))))

    profiles, diagnostics, samples = {}, {}, []
    with TemporaryDirectory(prefix="llmlang-matched-modes-") as scratch:
        work = Path(scratch)
        driver = work / "driver.o"
        command(args.cc, "-std=c17", "-O2", "-Wall", "-Wextra", "-Werror", "-c", HERE / "driver.c", "-o", driver)
        executables = {}
        all_sides = []
        for profile in AOT:
            folder = work / profile
            folder.mkdir()
            artifact, build_ns = build(args, folder, profile, texts, driver)
            original_text = text_identity(args, artifact)
            data, split_ns, link = artifact, None, None
            if "release" in profile:
                before = perf_counter_ns()
                data = split(args, artifact)
                split_ns = perf_counter_ns() - before
                link = debug_link(args, artifact, data)
                assert not re.search(r"\.debug_\w+", command(args.readelf, "-SW", artifact).stdout)
                assert text_identity(args, artifact) == original_text
                all_sides.append((artifact, data))
            mapping = None
            expected_path = source_path
            if profile.startswith("rust"):
                expected_path = RUST_PATH
                mapping = {models["source_line"](rust, "emit(a);"): wanted[0],
                           models["source_line"](rust, "emit(value);"): wanted[1]}
            resolution = origins(args, artifact, data, expected_path, mapping)
            assert [row["origin"] for row in resolution] == wanted, (profile, resolution)
            dynamic = command(args.readelf, "-dW", artifact).stdout
            needed = re.findall(r"\(NEEDED\).*\[([^]]+)\]", dynamic)
            profiles[profile] = {"elf": identity(artifact), "needed": needed, "text": original_text, "build_ns": build_ns,
                                 "split_ns": split_ns, "debug_link": link, "callback_locations": resolution,
                                 "generated_input_sha256": sha256(texts[profile].encode()).hexdigest(),
                                 "sidecar_source_map": mapping}
            executables[profile] = artifact
        try:
            debug_link(args, all_sides[0][0], all_sides[1][1])
        except ValueError as exc:
            diagnostics["cross-release-sidecar"] = str(exc)
        else:
            raise AssertionError("different Release symbols admitted")

        wrong_dir = work / "wrong-origin"
        wrong_dir.mkdir()
        gcc_profile = AOT[2]
        wrong_text = mapped_cpp(cpp_source, wanted[1], wanted[1], source_path)
        candidate, _ = build(args, wrong_dir, gcc_profile, {gcc_profile: wrong_text}, driver)
        wrong_rows = origins(args, candidate, candidate, source_path, None)
        assert [row["origin"] for row in wrong_rows] == [wanted[1], wanted[1]]
        assert text_identity(args, candidate) == profiles[gcc_profile]["text"]
        assert observe(args, wrong_dir, gcc_profile, candidate, payload)[0] == expected
        diagnostics["wrong-gcc-origin"] = {"code": "CallbackOriginMismatch", "expected": wanted,
                                           "observed": wrong_rows, "artifact": identity(candidate)}

        broken_cpp = wrong_dir / "broken.cpp"
        broken_cpp.write_text(change(texts[gcc_profile], "emit(value);", "unknown_callback(value);"))
        error = command(args.cxx, "-std=c++20", "-fsyntax-only", "-fdiagnostics-color=never", broken_cpp,
                        succeeds=False)
        assert error.returncode and f"{source_path}:{wanted[1]}:" in error.stderr and "unknown_callback" in error.stderr
        diagnostics["gcc-source-error"] = error.stderr.strip()
        try:
            prior["compile_source"](change(source, "checked_sadd", "unsupported_sadd"))
        except ValueError as exc:
            diagnostics["unsupported-source-shape"] = str(exc)
        else:
            raise AssertionError("unsupported operation accepted")

        for profile in PLAN["profiles"]:
            folder = work / f"fault-{profile}"
            folder.mkdir()
            binary = build(args, folder, profile, faults, driver)[0] if profile in AOT else None
            actual, _, _, _ = observe(args, folder, profile, binary, payload, ir=reverse, mutated=True)
            diagnostics[profile] = summarize_fault(cases, expected, actual)
            if binary:
                diagnostics[profile]["artifact"] = identity(binary)

        fresh = work / "fresh"
        fresh.mkdir()
        for profile in PLAN["profiles"]:
            assert observe(args, fresh, profile, executables.get(profile), payload, ir=ir)[0] == expected
        random = Random(PLAN["seed"])
        for trial in range(PLAN["repetitions"]):
            order = PLAN["profiles"].copy()
            random.shuffle(order)
            for profile in order:
                actual, elapsed, jit_ns, machine = observe(args, fresh, profile, executables.get(profile),
                                                           payload, ir=ir)
                trace = digest_rows(actual)
                assert trace == receipt["reference_sha256"]
                profile_row = profiles.setdefault(profile, {"trace_sha256": trace})
                if profile == "llvm-orc-O3":
                    profile_row["input_sha256"] = sha256(ir.encode()).hexdigest()
                if machine is not None:
                    exact = {path.suffix: identity(path) for path in machine}
                    assert profile_row.setdefault("finalized", exact) == exact
                samples.append({"trial": trial + 1, "profile": profile, "cases": len(actual),
                                "process_ns": elapsed, "jit_ns": jit_ns, "trace_sha256": trace})

    tools = {}
    for name in ("cc", "cxx", "rustc", "opt", "llc", "objcopy", "objdump", "dwarfdump", "addr2line", "readelf",
                 "orc", "cranelift"):
        tool = getattr(args, name)
        tools[name] = identity(tool)
        if name not in PINS:
            tools[name]["version"] = command(tool, "--version").stdout.splitlines()[0]
        else:
            dynamic = command(args.readelf, "-dW", tool).stdout
            tools[name]["needed"] = re.findall(r"\(NEEDED\).*\[([^]]+)\]", dynamic)
    inputs = (HERE / "run.py", HERE / "criteria.json", HERE / "driver.c", CPP, DEBUG,
              JIT / "run.py", JIT / "evidence.json", RT / "cranelift-checked-add/run.py",
              RT / "GENERATED-RUST-INTEGERS-01/lower_rust.py")
    print(json.dumps({
        "id": PLAN["id"], "baseline": PLAN["baseline"], "source_sha256": sha256(source.encode()).hexdigest(),
        "oracle_sha256": receipt["reference_sha256"], "inputs_sha256": receipt["input_sha256"],
        "inputs": {str(path.relative_to(RT)): identity(path) for path in inputs},
        "oracle_sources": receipt["oracle_sources_sha256"], "tools": tools,
        "profiles": profiles, "diagnostics": diagnostics, "samples": samples,
        "host": {"arch": platform.machine(), "kernel": platform.release(), "python": platform.python_version(),
                 "affinity": sorted(os.sched_getaffinity(0)),
                 "live_debuggers": {name: bool(shutil.which(name)) for name in ("gdb", "lldb")}},
    }, indent=2))


if __name__ == "__main__":
    main()

"""Cross-build the common checked-add driver and execute standard AArch64 modes."""

import argparse
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
MODES = ("aot_O0", "aot_O3", "orc_O3")
TRIPLE = "aarch64-unknown-linux-gnu"
WARM = "research/compiler-and-translation/RT-13/MODE-WARM-LOOP-01"
LOADER = "ld-linux-aarch64.so.1"


def operate(args, out):
    """Keep one guest sysroot, native code target and independent input oracle."""
    shared = runpy.run_path(str(args.checkout / WARM / "run.py"))
    digest, reference = shared["digest"], shared["inputs"]
    table, source, variants, batch_sum, old = reference(args.checkout, out)
    root = args.guest.resolve()
    lib = root / "usr/lib/aarch64-linux-gnu"
    headers = root / "usr/include"
    loader = lib / LOADER
    installed = args.tools / "llvm-19/usr/lib/llvm-19/bin"
    tool_prefix = args.tools / "qemu-10.0.13/usr"
    clang = tool_prefix / "lib/llvm-19/bin/clang"
    qemu = tool_prefix / "bin/qemu-aarch64"
    lld = installed / "ld.lld"
    host_flags = {k: v for k, v in os.environ.items() if not k.startswith(("LD_", "QEMU_"))}
    host_flags["LC_ALL"] = "C"
    control = [qemu, "-cpu", "max", "-L", root, loader, "--inhibit-cache", "--library-path", lib]

    def execute(*cmd, clang_call=False, expected=0):
        env = dict(host_flags)
        if clang_call:
            env["LD_LIBRARY_PATH"] = str(tool_prefix / "lib/x86_64-linux-gnu")
        proc = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=90)
        if proc.returncode != expected or proc.stderr:
            raise RuntimeError((list(map(str, cmd)), proc.returncode, proc.stdout[:250], proc.stderr))
        return proc.stdout

    def compile_guest(src, output, cxx=False):
        cc = [clang, f"--target={TRIPLE}", "--sysroot=" + str(root),
              "-nostdlibinc", "-O2"]
        if cxx:
            cc += ["-nostdinc++", "-std=c++17", "-fno-exceptions", "-isystem", headers / "c++/14",
                   "-isystem", headers / "aarch64-linux-gnu/c++/14",
                   "-isystem", root / "usr/lib/llvm-19/include"]
        else:
            cc += ["-std=c17"]
        cc += ["-isystem", headers / "aarch64-linux-gnu", "-isystem", headers]
        if args.normalize:
            cc += [f"-ffile-prefix-map={root}=/llmlang/guest",
                   f"-ffile-prefix-map={out}=/llmlang/fixture"]
        execute(*cc, "-c", src, "-o", output, clang_call=True)

    def link_guest(binary, objects, libraries=()):
        execute(lld, "--no-undefined", "--dynamic-linker", "/lib/" + LOADER,
                "-rpath-link", lib, lib / "crt1.o", lib / "crti.o", *objects,
                *libraries, lib / "libc.so.6", loader, lib / "crtn.o", "-o", binary)
        assert "AArch64" in execute("/usr/bin/readelf", "-h", binary)

    runtime_source = source.read_text()
    assert runtime_source.count("x86_64-unknown-linux-gnu") == 1
    assert runtime_source.count('target.setCPU("x86-64")') == 1
    source.write_text(runtime_source.replace("x86_64-unknown-linux-gnu", TRIPLE)
                      .replace('target.setCPU("x86-64")', 'target.setCPU("generic")'))
    common, aot, orc_obj = out / "common.o", out / "aot.o", out / "orc.o"
    compile_guest(args.checkout / WARM / "driver.c", common)
    compile_guest(args.checkout / WARM / "aot.c", aot)
    compile_guest(source, orc_obj, cxx=True)
    orc = out / "orc"
    support = root / "usr/lib/gcc/aarch64-linux-gnu/14/libgcc.a"
    dynamic = [lib / name for name in ("libLLVM.so.19.1", "libstdc++.so.6", "libm.so.6", "libgcc_s.so.1")]
    link_guest(orc, [common, orc_obj], [support, *dynamic])

    images = {("reference", "orc_O3"): [orc], ("reverse", "orc_O3"): [orc]}
    for variant, text in variants.items():
        text = re.sub(r'^target datalayout = .+\n', "", text, flags=re.MULTILINE)
        text, changed = re.subn(r'^target triple = "[^"]+"', f'target triple = "{TRIPLE}"', text,
                                flags=re.MULTILINE)
        assert changed == 1
        ir = out / f"{variant}.ll"
        ir.write_text(text)
        images[variant, "orc_O3"].append(ir)
        for mode, level in (("aot_O0", 0), ("aot_O3", 3)):
            target = out / f"{variant}-{mode}"
            bitcode, obj = target.with_suffix(".bc"), target.with_suffix(".o")
            execute(installed / "opt", f"-passes=verify,default<O{level}>,verify", "-o", bitcode, ir)
            execute(installed / "llc", f"-O={level}", f"-mtriple={TRIPLE}", "-mcpu=generic",
                    "-filetype=obj", bitcode, "-o", obj)
            link_guest(target, [common, aot, obj])
            images[variant, mode] = [target]

    samples, runtimes = {}, {}
    expected = shared["M"]
    warm_sum = (batch_sum * expected["warm_repetitions"]) % (1 << 64)
    timed_sum = (batch_sum * expected["timed_repetitions"]) % (1 << 64)
    for mode in MODES:
        candidate = images["reference", mode]
        loaded = execute(*control, "--list", candidate[0])
        dependencies = {}
        for line in loaded.splitlines():
            match = re.search(r"^\s*(\S+) => (\S+)\s", line)
            if match:
                name, path = match.groups()
                full = Path(path)
                assert full.is_relative_to(root) and full.is_file(), line
                dependencies[name] = digest(full)
        assert dependencies["libc.so.6"] == digest(lib / "libc.so.6")
        if mode == "orc_O3":
            assert dependencies["libLLVM.so.19.1"] == digest(lib / "libLLVM.so.19.1")
        runtimes[mode] = {"dependencies": dependencies, "binary_sha256": digest(candidate[0])}
        bad = execute(*control, *images["reverse", mode], table, expected=3).splitlines()
        assert bad[0] == "mismatch 3661" and not any(line.startswith("warm ") for line in bad)
        good = execute(*control, *candidate, table).splitlines()
        label, elapsed, warm, timed = good[0].split()
        assert label == "warm" and (int(warm), int(timed)) == (warm_sum, timed_sum)
        record = {"warm_elapsed_ns": int(elapsed), "warm_checksum": int(warm), "timed_checksum": int(timed),
                  "retained_reference_cases": 4596, "reversed_effect_mismatches": 3661}
        if mode == "orc_O3":
            time_label, materialization = good[1].split()
            assert time_label == "materialization"
            record["materialization_ns"] = int(materialization)
        samples[mode] = record
    return {
        "baseline": PLAN["baseline"], "emulated_abi": TRIPLE, "case_sha256": old["input_sha256"],
        "reference_sha256": old["reference_sha256"], "common_driver_sha256": digest(common),
        "guest_loader_sha256": digest(loader), "guest_llvm_sha256": digest(lib / "libLLVM.so.19.1"),
        "samples": samples, "runtimes": runtimes,
        "tool_hashes": {path.name: digest(path) for path in (clang, qemu, lld, installed / "opt", installed / "llc")},
        "qemu_version": execute(qemu, "--version").splitlines()[0],
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "tools", "guest"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--normalize", action="store_true")
    options = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-aarch64-mode-", dir=options.guest.parent) as directory:
        print(json.dumps(operate(options, Path(directory)), indent=2, sort_keys=True))

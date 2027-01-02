"""Check separate GNU Debug and generated Rust Release on the pinned guest."""
import argparse
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
from types import SimpleNamespace

RT = Path("research/compiler-and-translation/RT-13")
TRIPLE = "aarch64-unknown-linux-gnu"


def measure(args, work):
    warm = runpy.run_path(str(args.checkout / RT / "MODE-WARM-LOOP-01/run.py"))
    old = runpy.run_path(str(args.checkout / RT / "MATCHED-BACKEND-MODES-01/run.py"))
    jit = runpy.run_path(str(args.checkout / RT / "JIT-SHARED-CONFORMANCE-01/run.py"))
    cpp = runpy.run_path(str(args.checkout / RT / "GENERATED-CPP-INTEGERS-01/lower_cpp.py"))
    model = runpy.run_path(str(args.checkout / RT / "DWARF-ORIGINS-01/run.py"))
    table, _, _, batch_sum, prior = warm["inputs"](args.checkout, work)
    source = jit["SOURCE"].replace("operation", "checked_sadd")
    program = jit["compile_source"](source)
    sites = model["origins"](source)
    wanted = [sites["entry_emit"], sites["result_emit"]]
    cpp_source, rust_source = cpp["lower"]((program,)), model["lower_rust"]((program,))
    reference = {"gnu_debug": old["mapped_cpp"](cpp_source, *wanted, model["SOURCE_FILE"]),
                 "rust_release": rust_source}
    faults = {"gnu_debug": old["reverse_native"](cpp_source, "cpp"),
              "rust_release": old["reverse_native"](rust_source, "rust")}
    rust_map = {model["source_line"](rust_source, f"emit({v});"): expected
                for v, expected in zip(("a", "value"), wanted, strict=True)}
    digest = warm["digest"]
    prefix = args.tools / "qemu-10.0.13/usr"
    qemu = prefix / "bin/qemu-aarch64"
    clang = prefix / "lib/llvm-19/bin/clang"
    llvm = args.tools / "llvm-19/usr/lib/llvm-19/bin"
    gxx = args.gnu / "usr/bin/aarch64-linux-gnu-g++-14"
    rustc = args.tools / "rust-1.85.1/bin/rustc"
    lib, inc = args.guest / "usr/lib/aarch64-linux-gnu", args.guest / "usr/include"
    loader = lib / "ld-linux-aarch64.so.1"
    launch = [qemu, "-cpu", "max", "-L", args.guest, loader, "--inhibit-cache", "--library-path", lib]

    def execute(*cmd, library=None, expected=0):
        env = {k: v for k, v in os.environ.items() if not k.startswith(("LD_", "QEMU_"))}
        if library:
            env["LD_LIBRARY_PATH"] = str(library)
        p = subprocess.run(cmd, env={**env, "LC_ALL": "C"}, capture_output=True, text=True, timeout=90)
        if p.returncode != expected or p.stderr:
            raise RuntimeError((list(map(str, cmd)), p.returncode, p.stdout[:300], p.stderr))
        return p.stdout

    for name in ("driver", "aot"):
        execute(clang, f"--target={TRIPLE}", f"--sysroot={args.guest}", "-nostdlibinc",
                "-isystem", inc / "aarch64-linux-gnu", "-isystem", inc, "-std=c17", "-O2",
                "-c", args.checkout / RT / "MODE-WARM-LOOP-01" / f"{name}.c", "-o", work / f"{name}.o",
                library=prefix / "lib/x86_64-linux-gnu")

    def build(mode, text, folder):
        folder.mkdir()
        obj, elf = folder / "probe.o", folder / "candidate"
        if mode == "gnu_debug":
            src = folder / "probe.cpp"
            src.write_text(text)
            guest_map = [f"-ffile-prefix-map={args.guest}=/llmlang/guest"] if args.normalize else []
            execute(gxx, *guest_map, "-B" + str(args.gnu / "usr/bin") + "/", f"--sysroot={args.guest}",
                    "-nostdinc++", "-isystem", inc / "c++/14", "-isystem", inc / "aarch64-linux-gnu/c++/14",
                    "-isystem", inc / "aarch64-linux-gnu", "-isystem", inc, "-std=c++20", "-Og", "-g",
                    "-fno-optimize-sibling-calls", "-fno-exceptions", "-fno-rtti",
                    f"-ffile-prefix-map={folder}=/llmlang/generated", "-c", src, "-o", obj,
                    library=args.gnu / "usr/lib/x86_64-linux-gnu")
        else:
            src = folder / "probe.rs"
            src.write_text(text)
            execute(rustc, "--sysroot", args.rust_sysroot, "--edition=2021", "--target", TRIPLE,
                    "--crate-type=lib", "--crate-name=llmlang_mode_probe", "--emit=obj", "-Dwarnings",
                    "-Cpanic=abort", "-Cdebug-assertions=no", "-Cdebuginfo=2", "-Copt-level=3",
                    "-Ctarget-cpu=generic", "-Crelocation-model=pic", "--remap-path-prefix",
                    f"{folder}=/llmlang/generated", src, "-o", obj)
        execute(llvm / "ld.lld", "--no-undefined", "--dynamic-linker", "/lib/ld-linux-aarch64.so.1",
                lib / "crt1.o", lib / "crti.o", work / "driver.o", work / "aot.o", obj,
                lib / "libc.so.6", loader, lib / "crtn.o", "-o", elf)
        assert "AArch64" in execute("readelf", "-h", elf)
        return elf, src

    profiles, controls = {}, {}
    objcopy = SimpleNamespace(objcopy=llvm / "llvm-objcopy")
    for mode, ref_source in reference.items():
        elf, src = build(mode, ref_source, work / mode)
        mutant, _ = build(mode, faults[mode], work / f"{mode}-mutant")
        wrong = execute(*launch, mutant, table, expected=3).strip()
        assert wrong == "mismatch 3661"
        control = {"reverse_mismatches": 3661}
        assembly = execute(llvm / "llvm-objdump", "--disassemble-symbols=probe_0", "--no-show-raw-insn", elf)
        pcs = re.findall(r"^\s*([0-9a-f]+):\s+blr\b", assembly, re.MULTILINE)
        assert len(pcs) == 2, assembly
        selected = elf
        link = None
        if mode == "rust_release":
            selected = old["split"](objcopy, elf)
            crossed = old["split"](objcopy, mutant)
            link = old["debug_link"](objcopy, elf, selected)
            assert not re.search(r"\.debug_\w+", execute("readelf", "-SW", elf))
            try:
                old["debug_link"](objcopy, elf, crossed)
            except ValueError:
                control["crossed_debuglink_refused"] = True
            else:
                raise RuntimeError("crossed companion accepted")
            missing = work / "missing"
            missing.mkdir()
            bare = shutil.copy2(elf, missing / elf.name)
            assert all(execute(llvm / "llvm-addr2line", "-e", bare, f"0x{pc}").strip().startswith("??:")
                       for pc in pcs)
            control["undelivered_sidecar_origins_unavailable"] = True
        lines = [execute(llvm / "llvm-addr2line", "-e", selected, f"0x{pc}").strip() for pc in pcs]
        coordinates = [re.search(r":([0-9]+)(?::[0-9]+)?(?: \(discriminator [0-9]+\))?$", line)
                       for line in lines]
        assert all(coordinates), lines
        offsets = [int(match[1]) for match in coordinates]
        if mode == "gnu_debug":
            assert all(line.startswith(model["SOURCE_FILE"] + ":") for line in lines)
            original = offsets
        else:
            assert all(line.startswith("/llmlang/generated/probe.rs:") for line in lines)
            original = [rust_map[number] for number in offsets]
        assert original == wanted, (mode, pcs, lines, wanted)
        label, elapsed, warm_sum, timed_sum = execute(*launch, elf, table).split()
        assert label == "warm" and (int(warm_sum), int(timed_sum)) == (batch_sum * 500, batch_sum * 1000)
        loaded = execute(*launch, "--list", elf)
        deps = {}
        for name, path in re.findall(r"^\s*(\S+) => (\S+)\s", loaded, re.MULTILINE):
            full = Path(path)
            assert full.is_relative_to(args.guest) and full.is_file()
            deps[name] = digest(full)
        assert deps["libc.so.6"] == digest(lib / "libc.so.6")
        controls[mode] = control
        profiles[mode] = {"source_sha256": digest(src), "binary_sha256": digest(elf), "origins": lines,
                          "llmlang_origin_lines": original, "callback_pcs": pcs, "debug_link": link,
                          "runtime_dependencies": deps, "warm_emulated_ns": int(elapsed),
                          "warm_checksum": int(warm_sum), "timed_checksum": int(timed_sum)}
    return {"target": TRIPLE, "cases": 4596, "calls": 4596000, "driver_sha256": digest(work / "driver.o"),
            "tools": {p.name: digest(p) for p in (gxx, rustc, clang, qemu, llvm / "ld.lld", llvm / "llvm-addr2line")},
            "fixture_sha256": prior["input_sha256"], "oracle_sha256": prior["reference_sha256"],
            "guest_loader_sha256": digest(loader), "profiles": profiles, "controls": controls}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "tools", "guest", "gnu", "rust-sysroot"):
        cli.add_argument("--" + name, required=True, type=lambda path: Path(path).resolve())
    cli.add_argument("--normalize", action="store_true")
    args = cli.parse_args()
    with TemporaryDirectory(prefix="guest-alt-aot-", dir=args.guest.parent) as directory:
        print(json.dumps(measure(args, Path(directory)), sort_keys=True, indent=2))

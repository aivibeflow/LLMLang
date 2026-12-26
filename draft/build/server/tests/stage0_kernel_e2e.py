"""Translate the checked-in compiler kernel with the Stage 0 CLI and run it."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from bootstrap_spg_framing_e2e import historical_package
PACKAGES = Path(__file__).resolve().parents[3] / "packages"
PROFILE = "llmlang.stage0.linux-x86_64.v1"
FREESTANDING_PROFILE = "llmlang.stage0.linux-x86_64.freestanding.v1"


def prepare_bundle(bundle, kernel, *, profile=PROFILE, packages=PACKAGES):
    def copy(source):
        name = source.name
        destination = bundle / name
        shutil.copytree(source, destination)
        metadata = json.loads((destination / "package.json").read_text(encoding="utf-8"))
        return {"path": name, "snapshot_id": metadata["snapshot_id"]}

    stdlib_pins = json.loads((packages / "stdlib" / "manifest.json").read_text())["dependencies"]
    dependencies = ["builtin", "syscalls"]
    if "darwin_io" in stdlib_pins:
        dependencies.append("darwin_io")
    dependencies.append("stdlib")
    index = {
        "profile": profile,
        "package": copy(kernel),
        "dependencies": [copy(packages / name) for name in dependencies],
    }
    return index


def emit(stage0, bundle, index, *args):
    (bundle / "stage0-bundle.json").write_text(json.dumps(index), encoding="utf-8")
    return subprocess.run([stage0, bundle, *args], capture_output=True, timeout=120)


def reject(stage0, bundle, index, diagnostic, *args):
    rejected = emit(stage0, bundle, index, *args)
    assert (rejected.returncode, rejected.stdout) == (1, b""), rejected
    assert diagnostic in rejected.stderr, rejected.stderr


def link_kernel(work, rust, *, level=0, short_diagnostics=False):
    source = work / "stage1.rs"
    executable = work / "stage1"
    source.write_bytes(rust)
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target",
        "x86_64-unknown-linux-gnu", "-C", "overflow-checks=yes",
        "-C", f"opt-level={level}",
        *(["--error-format=short"] if short_diagnostics else []),
        str(source), "-o", str(executable),
    ], check=True, timeout=60)
    return executable


def check_multi_binding_kernel(stage0, kernel, work, *, packages, current=False):
    from bootstrap_scalar_e2e import (
        COMPILER, COMPILER_BINDINGS, COMPILER_CONTRACT, check_emitter,
    )
    from bootstrap_scalar_lsc_e2e import check_calls, check_rejections as check_call_rejections
    from bootstrap_scalar_lsx_e2e import check_guards, check_rejections as check_guard_rejections

    bundle = work / "multi-binding-bundle"
    index = prepare_bundle(bundle, kernel, packages=packages)
    if current:
        name = COMPILER
        implementations = COMPILER_BINDINGS
    else:
        name = "bootstrap_scalar"
        implementations = {
            f"{name}.main": "97780a27183ca557d43a57d5a957e5306ee8831f4522be2cb389c280a2087182",
            f"{name}.run_frame": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
        }
    reject(stage0, bundle, index, b"requires an explicit binding selection")

    main = f"{name}.main"
    entry, frame = (
        {"interface": interface, "required_contract": COMPILER_CONTRACT, "implementation": impl}
        for interface, impl in implementations.items()
    )
    selection = {"entry_point": main, "bindings": [entry, frame]}
    path = work / "binding-selection.json"
    args = ("--binding-selection", path)

    def write(value):
        path.write_text(json.dumps(value), encoding="utf-8")

    for invalid, diagnostic in (
        ({**selection, "entry_point": frame["interface"]}, b"must select the ordinary main interface"),
        ({**selection, "bindings": [entry]}, b"must list every public binding"),
        ({**selection, "bindings": [entry, entry]}, b"duplicate Stage 0 binding selection"),
        ({**selection, "bindings": [entry, {**frame, "interface": f"{name}.missing"}]},
         b"unknown Stage 0 selected binding"),
        ({**selection, "bindings": [entry, {**frame, "implementation": "0" * 64}]},
         b"selected binding pin mismatch"),
        ({**selection, "bindings": [entry, {**frame, "required_contract": "0" * 64}]},
         b"selected binding pin mismatch"),
    ):
        write(invalid)
        reject(stage0, bundle, index, diagnostic, *args)

    if current:
        write({
            "entry_point": "bootstrap_scalar.main",
            "bindings": [
                {**binding, "interface": binding["interface"].replace(COMPILER, "bootstrap_scalar", 1)}
                for binding in (entry, frame)
            ],
        })
        reject(stage0, bundle, index, b"must select the ordinary main interface", *args)
        write({**selection, "bindings": [entry, {**frame, "interface": "bootstrap_scalar.run_frame"}]})
        reject(stage0, bundle, index, b"unknown Stage 0 selected binding", *args)

    write(selection)
    reject(stage0, bundle, {**index, "profile": FREESTANDING_PROFILE},
           b"requires a hosted executable bundle", *args)
    reject(stage0, bundle, {**index, "package": {**index["package"], "snapshot_id": "0" * 64}},
           b"bundle snapshot pin mismatch", *args)
    deps = index["dependencies"]
    reject(stage0, bundle, {**index, "dependencies": [{**deps[0], "snapshot_id": "0" * 64}, *deps[1:]]},
           b"bundle snapshot pin mismatch", *args)

    first = emit(stage0, bundle, index, *args)
    assert first.returncode == 0 and first.stdout and not first.stderr, first.stderr
    write({**selection, "bindings": [frame, entry]})
    moved = work / "relocated-multi-binding-bundle"
    bundle.rename(moved)
    second = emit(stage0, moved, index, *args)
    assert (second.returncode, second.stdout, second.stderr) == (0, first.stdout, b"")

    for level in ((0, 3) if current else (0,)):
        executable = link_kernel(work, first.stdout, level=level)
        check_emitter(executable, work)
        check_guards(executable, work)
        check_guard_rejections(executable)
        check_calls(executable, work)
        check_call_rejections(executable)


def main():
    from bootstrap_scalar_e2e import COMPILER, check_emitter

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage0", type=Path)
    parser.add_argument("kernel", type=Path, nargs="?", default=historical_package(COMPILER))
    parser.add_argument("--multi-binding-kernel", type=Path)
    parser.add_argument("--packages", type=Path, default=PACKAGES,
                        help="dependency package directory for the selected kernel")
    args = parser.parse_args()
    stage0 = args.stage0.resolve(strict=True)
    kernel = args.kernel.resolve(strict=True)
    packages = args.packages.resolve(strict=True)
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        metadata = json.loads((kernel / "package.json").read_text(encoding="utf-8"))
        if metadata["name"] == COMPILER:
            check_multi_binding_kernel(stage0, kernel, work, packages=packages, current=True)
        else:
            bundle = work / "bundle"
            index = prepare_bundle(bundle, kernel, packages=packages)

            reject(stage0, bundle, {**index, "profile": FREESTANDING_PROFILE},
                   b"Stage 0 requires a freestanding executable")
            first = emit(stage0, bundle, index)
            assert first.returncode == 0 and first.stdout and not first.stderr, first.stderr
            moved = work / "relocated-bundle"
            bundle.rename(moved)
            second = emit(stage0, moved, index)
            assert (second.returncode, second.stdout, second.stderr) == (0, first.stdout, b"")

            package = index["package"]
            index["package"] = {**package, "snapshot_id": "0" * 64}
            reject(stage0, moved, index, b"bundle snapshot pin mismatch")
            index["package"] = {**package, "path": f"../{kernel.name}"}
            reject(stage0, moved, index, b"path must be relative to the bundle")
            index["package"] = package
            index["dependencies"].reverse()
            reject(stage0, moved, index, b"expected the Stage 0 builtin package")

            check_emitter(link_kernel(work, first.stdout), work)
        if args.multi_binding_kernel:
            multi = work / "multi-binding"
            multi.mkdir()
            check_multi_binding_kernel(stage0, args.multi_binding_kernel.resolve(strict=True), multi, packages=packages)
    print("stage0_kernel_e2e: passed")


if __name__ == "__main__":
    main()

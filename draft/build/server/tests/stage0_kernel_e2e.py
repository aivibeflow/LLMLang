"""Translate the checked-in compiler kernel with the Stage 0 CLI and run it."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

PACKAGES = Path(__file__).resolve().parents[3] / "packages"
PROFILE = "llmlang.stage0.linux-x86_64.v1"
FREESTANDING_PROFILE = "llmlang.stage0.linux-x86_64.freestanding.v1"


def prepare_bundle(bundle, kernel, *, profile=PROFILE):
    def copy(source):
        name = source.name
        destination = bundle / name
        shutil.copytree(source, destination)
        metadata = json.loads((destination / "package.json").read_text(encoding="utf-8"))
        return {"path": name, "snapshot_id": metadata["snapshot_id"]}

    index = {
        "profile": profile,
        "package": copy(kernel),
        "dependencies": [copy(PACKAGES / name) for name in ("builtin", "syscalls", "stdlib")],
    }
    return index


def emit(stage0, bundle, index, *args):
    (bundle / "stage0-bundle.json").write_text(json.dumps(index), encoding="utf-8")
    return subprocess.run([stage0, bundle, *args], capture_output=True, timeout=120)


def reject(stage0, bundle, index, diagnostic, *args):
    rejected = emit(stage0, bundle, index, *args)
    assert (rejected.returncode, rejected.stdout) == (1, b""), rejected
    assert diagnostic in rejected.stderr, rejected.stderr


def link_kernel(work, rust):
    source = work / "stage1.rs"
    executable = work / "stage1"
    source.write_bytes(rust)
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target",
        "x86_64-unknown-linux-gnu", "-C", "overflow-checks=yes", str(source), "-o", str(executable),
    ], check=True, timeout=60)
    return executable


def check_multi_binding_kernel(stage0, kernel, work):
    from bootstrap_scalar_e2e import check_emitter
    from bootstrap_scalar_lsc_e2e import check_calls, check_rejections as check_call_rejections
    from bootstrap_scalar_lsx_e2e import check_guards, check_rejections as check_guard_rejections

    bundle = work / "v14-bundle"
    index = prepare_bundle(bundle, kernel)
    assert index["package"]["snapshot_id"] == "fce4c37a84e6e462686aa786e99f33c7ed8bdeb622ea5da561ae46ce282d6e2d"
    reject(stage0, bundle, index, b"requires an explicit binding selection")

    main = "bootstrap_scalar.main"
    contract = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
    entry = {"interface": main, "required_contract": contract,
             "implementation": "97780a27183ca557d43a57d5a957e5306ee8831f4522be2cb389c280a2087182"}
    frame = {"interface": "bootstrap_scalar.run_frame", "required_contract": contract,
             "implementation": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"}
    selection = {"entry_point": main, "bindings": [entry, frame]}
    path = work / "v14-selection.json"
    args = ("--binding-selection", path)

    def write(value):
        path.write_text(json.dumps(value), encoding="utf-8")

    for invalid, diagnostic in (
        ({**selection, "entry_point": frame["interface"]}, b"must select the ordinary main interface"),
        ({**selection, "bindings": [entry]}, b"must list every public binding"),
        ({**selection, "bindings": [entry, entry]}, b"duplicate Stage 0 binding selection"),
        ({**selection, "bindings": [entry, {**frame, "interface": "bootstrap_scalar.missing"}]},
         b"unknown Stage 0 selected binding"),
        ({**selection, "bindings": [entry, {**frame, "implementation": "0" * 64}]},
         b"selected binding pin mismatch"),
        ({**selection, "bindings": [entry, {**frame, "required_contract": "0" * 64}]},
         b"selected binding pin mismatch"),
    ):
        write(invalid)
        reject(stage0, bundle, index, diagnostic, *args)

    write(selection)
    reject(stage0, bundle, {**index, "profile": FREESTANDING_PROFILE},
           b"requires a hosted executable bundle", *args)
    reject(stage0, bundle, {**index, "package": {**index["package"], "snapshot_id": "0" * 64}},
           b"bundle snapshot pin mismatch", *args)
    deps = index["dependencies"]
    reject(stage0, bundle, {**index, "dependencies": [{**deps[0], "snapshot_id": "0" * 64}, *deps[1:]]},
           b"expected the Stage 0 builtin snapshot", *args)

    first = emit(stage0, bundle, index, *args)
    assert first.returncode == 0 and first.stdout and not first.stderr, first.stderr
    write({**selection, "bindings": [frame, entry]})
    moved = work / "relocated-v14-bundle"
    bundle.rename(moved)
    second = emit(stage0, moved, index, *args)
    assert (second.returncode, second.stdout, second.stderr) == (0, first.stdout, b"")

    executable = link_kernel(work, first.stdout)
    check_emitter(executable, work)
    check_guards(executable, work)
    check_guard_rejections(executable)
    check_calls(executable, work)
    check_call_rejections(executable)
    return executable


def main():
    from bootstrap_scalar_e2e import check_emitter

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage0", type=Path)
    parser.add_argument("kernel", type=Path, nargs="?", default=PACKAGES / "bootstrap_scalar")
    parser.add_argument("--multi-binding-kernel", type=Path)
    args = parser.parse_args()
    stage0 = args.stage0.resolve(strict=True)
    kernel = args.kernel.resolve(strict=True)
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        bundle = work / "bundle"
        index = prepare_bundle(bundle, kernel)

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
        index["package"] = {**package, "path": "../bootstrap_scalar"}
        reject(stage0, moved, index, b"path must be relative to the bundle")
        index["package"] = package
        index["dependencies"].reverse()
        reject(stage0, moved, index, b"expected the Stage 0 builtin snapshot")

        check_emitter(link_kernel(work, first.stdout), work)
        if args.multi_binding_kernel:
            multi = work / "multi-binding"
            multi.mkdir()
            check_multi_binding_kernel(stage0, args.multi_binding_kernel.resolve(strict=True), multi)
    print("stage0_kernel_e2e: passed")


if __name__ == "__main__":
    main()

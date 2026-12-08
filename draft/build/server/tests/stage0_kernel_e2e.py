"""Translate the checked-in compiler kernel with the Stage 0 CLI and run it."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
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


def emit(stage0, bundle, index):
    (bundle / "stage0-bundle.json").write_text(json.dumps(index), encoding="utf-8")
    return subprocess.run([stage0, bundle], capture_output=True, timeout=120)


def reject(stage0, bundle, index, diagnostic):
    rejected = emit(stage0, bundle, index)
    assert (rejected.returncode, rejected.stdout) == (1, b""), rejected
    assert diagnostic in rejected.stderr, rejected.stderr


def main():
    from bootstrap_scalar_e2e import check_emitter

    stage0 = Path(sys.argv[1]).resolve(strict=True)
    kernel = Path(sys.argv[2]).resolve(strict=True) if len(sys.argv) == 3 else PACKAGES / "bootstrap_scalar"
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

        source = work / "stage1.rs"
        source.write_bytes(first.stdout)
        executable = work / "stage1"
        subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target",
            "x86_64-unknown-linux-gnu", "-C", "overflow-checks=yes",
            str(source), "-o", str(executable),
        ], check=True, timeout=60)
        check_emitter(executable, work)
    print("stage0_kernel_e2e: passed")


if __name__ == "__main__":
    main()

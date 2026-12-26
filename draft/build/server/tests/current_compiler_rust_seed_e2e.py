"""Exercise the standalone Rust seed with clean Git copies of the maintained compiler and providers."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess

from current_compiler_catalog_e2e import (
    COMPILER, CURRENT, DEPENDENCIES, PROVIDERS, archived_function_rows, bundle_inputs, clean_git_package,
)
from labeled_named_roster import records
from bootstrap.rust_seed_rebuild import rebuild


def refused(command):
    result = subprocess.run(command, input=b"", capture_output=True, timeout=120)
    assert result.returncode == 1 and not result.stdout, (command, result.returncode, result.stderr[:400])
    return result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("stage0", "linker", "work"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    work = args.work.resolve()
    work.mkdir(mode=0o700)
    stage0, linker = args.stage0.resolve(strict=True), args.linker.resolve(strict=True)
    sources = {name: PROVIDERS / name for name in DEPENDENCIES}
    sources[COMPILER] = CURRENT
    paths = {name: clean_git_package(work / name, dict(package_name=name, package_path=source))
             for name, source in sources.items()}
    root = paths[COMPILER]
    version, = {row[0] for row in records(root, "bindings", (2, 3, 4, 6, 7))}
    imports = {name + ":" + kind: pin for name, kind, pin in records(root, "imports", (1, 2, 3))}
    wire = archived_function_rows(root)
    index, bundle, selection, bindings = bundle_inputs(work, paths, version, imports, wire)
    stale = work / "stale.json"
    stale_selection = json.loads(bindings.read_bytes())
    stale_selection["bindings"].pop()
    stale.write_text(json.dumps(stale_selection))
    assert b"must list every public binding" in refused(
        [stage0, bundle, "--binding-selection", stale, "--emit-bootstrap-seed"]
    )
    out = work / "build"
    report = rebuild(stage0, linker, bundle, bindings, out, "rustc")
    assert report["package"] == index["package"] and report["providers"] == index["dependencies"]
    assert report["members"] == len(wire) == len(selection["bindings"])
    # A valid member roster cannot authorize different provider archive bytes.
    damaged = work / "damaged"
    shutil.copytree(bundle, damaged)
    with (damaged / index["dependencies"][-1]["path"] / "functions.dump").open("ab") as handle:
        handle.write(b"x")
    for executable in (out / "stage1", out / "stage2/stage2", out / "stage3/stage3"):
        assert not refused([executable, damaged])
    print("Rebuilt", version, report["members"], report["owned_bytes"], report["owned_sha256"])


if __name__ == "__main__":
    main()

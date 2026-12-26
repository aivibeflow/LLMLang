"""Rebuild a checked Linux compiler bundle from Stage 0 without a daemon or saved emission."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def inventory(root):
    files = {}
    for path in root.rglob("*"):
        require(not path.is_symlink(), f"symlink in compiler bundle: {path}")
        if path.is_dir():
            continue
        require(path.is_file(), f"unexpected bundle entry: {path}")
        data = path.read_bytes()
        files[path.relative_to(root).as_posix()] = {"bytes": len(data), "sha256": digest(data)}
    return files


def run(work, *args, isolated=False):
    result = subprocess.run(args, cwd=work, input=b"", stdout=subprocess.PIPE,
                            env={} if isolated else None, timeout=1800, check=True)
    return result.stdout


def link(work, rustc, source, output, inputs):
    flags = ["--error-format=short", "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
             "-C", "overflow-checks=yes", "-C", "opt-level=0",
             "--emit=dep-info=inputs.d,link=" + output, source]
    before = {name: digest((work / name).read_bytes()) for name in inputs}
    run(work, rustc, *flags)
    dependencies = (work / "inputs.d").read_text().splitlines()
    require(output + ": " + " ".join(inputs) in dependencies, "unexpected rustc inputs")
    require(before == {name: digest((work / name).read_bytes()) for name in inputs},
            "Rust inputs changed during link")
    return {"flags": flags, "inputs": before, "binary": digest((work / output).read_bytes())}


def rebuild(stage0, linker, bundle, selection, work, rustc):
    work.mkdir(mode=0o700)
    original = inventory(bundle)
    bindings = selection.read_bytes()
    seed = json.loads(run(work, stage0, bundle, "--binding-selection", selection, "--emit-bootstrap-seed"))
    entry = seed["bootstrap_package_entry"]
    rust = seed["rust"].encode()
    require(entry["version"] == "checked-archive-v1" and entry["callable_emission"],
            "expected a checked compiler archive with callable emission")
    require(bindings == selection.read_bytes() and json.loads(bindings)["entry_point"] == seed["entry_point"],
            "changed binding selection")
    require(original == entry["files"] == inventory(bundle), "archive differs from the compiler seal")
    require(digest(rust) == entry["rust_sha256"], "seed differs from checked Rust")
    (work / "entry.json").write_text(json.dumps(entry, sort_keys=True))
    (work / "seed.rs").write_bytes(rust)
    handoff = run(work, linker, "--prepare", "entry.json", seed["entry_point"], "seed.rs")
    (work / "runtime.json").write_bytes(handoff)
    runtime = json.loads(handoff)["runtime"].encode()
    report = {
        "package": entry["bundle"]["package"], "providers": entry["bundle"]["dependencies"],
        "members": len(entry["members"]), "files": len(original),
        "entry": digest((work / "entry.json").read_bytes()), "selection": digest(bindings),
        "handoff": digest(handoff), "stage0": digest(stage0.read_bytes()),
        "linker": digest(linker.read_bytes()), "rustc": run(work, rustc, "-vV").decode(),
        "links": [link(work, rustc, "seed.rs", "stage1", ["seed.rs"])],
    }
    compiler = work / "stage1"
    first = None
    # Link the raw outputs of both generations in separate, empty directories.
    for target in ("stage2", "stage3"):
        root = work / target
        root.mkdir()
        emitted = run(root, compiler, bundle, isolated=True)
        require(emitted and (first is None or emitted == first), "compiler outputs disagree")
        first = emitted
        (root / "owned.rs").write_bytes(emitted)
        run(root, linker, "--check", work / "runtime.json", digest(handoff), "owned.rs")
        (root / "runtime.rs").write_bytes(runtime)
        link_record = link(root, rustc, "runtime.rs", target, ["runtime.rs", "owned.rs"])
        require(link_record["inputs"] == {"runtime.rs": digest(runtime), "owned.rs": digest(emitted)},
                "link did not consume the checked runtime and compiler output")
        report["links"].append(link_record)
        compiler = root / target
    require(run(work, compiler, bundle, isolated=True) == first, "relinked compiler output differs")
    require(original == inventory(bundle), "archive changed during rebuild")
    report.update(owned_bytes=len(first), owned_sha256=digest(first))
    (work / "rebuild.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("stage0", "linker", "bundle", "selection", "work"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--rustc", default="rustc")
    args = parser.parse_args()
    result = rebuild(args.stage0.resolve(), args.linker.resolve(), args.bundle.resolve(),
                     args.selection.resolve(), args.work.resolve(), args.rustc)
    print(result["members"], result["owned_bytes"], result["owned_sha256"])

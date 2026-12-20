"""Select a transparent bounded rustc incremental profile for one ordinary build route."""

from contextlib import ExitStack
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
from shutil import copyfile
import subprocess
import sys
from time import perf_counter_ns


def work_products(root, opened):
    """Hold cache objects open to exclude reuse of a freed inode number."""
    result = []
    for path in sorted(root.rglob("*")):
        if path.suffix not in (".o", ".bc") or not path.is_file():
            continue
        stream = opened.enter_context(path.open("rb"))
        details = os.fstat(stream.fileno())
        result.append({"path": str(path.relative_to(root)), "device": details.st_dev, "inode": details.st_ino,
                       "links": details.st_nlink, "bytes": details.st_size, "mtime_ns": details.st_mtime_ns,
                       "sha256": file_digest(stream, "sha256").hexdigest()})
    return result


def main():
    """Delegate the ordinary Rust translation with explicit, equal effective settings."""
    rustc = os.environ["RT11_REAL_RUSTC"]
    work = Path(os.environ["RT11_BUILD_SCOPE"])
    journal = Path(os.environ["RT11_INCREMENTAL_JOURNAL"])
    native = sys.argv[1:]
    source_indices = [i for i, value in enumerate(native) if value.endswith("/package.rs")]
    if not source_indices:
        os.execv(rustc, [rustc, *native])
    (source_index,) = source_indices
    output_index = native.index("-o") + 1
    actual_dest = Path(native[output_index])
    input_path = work / "package.rs"
    compile_dest = work / "libllmlang_native.rlib"
    compiler_cache = work / "cache"
    input_bytes = Path(native[source_index]).read_bytes()
    input_path.write_bytes(input_bytes)
    assert native[native.index("--crate-type") + 1] == "rlib"
    assert native[native.index("--target") + 1] == "x86_64-unknown-linux-gnu"
    native[source_index] = input_path.name
    native[output_index] = compile_dest.name
    added = ["-C", "incremental=cache", "-C", "codegen-units=4",
             "--remap-path-prefix", f"{work}=/selected-build"]
    try:
        with ExitStack() as old_files:
            before = work_products(compiler_cache, old_files)
            started = perf_counter_ns()
            subprocess.run([rustc, *native, *added], cwd=work, check=True, timeout=60)
            elapsed = perf_counter_ns() - started
            with ExitStack() as new_files:
                after = work_products(compiler_cache, new_files)
            retired = {}
            rewritten = {}
            earlier = {(row["device"], row["inode"]): row for row in before}
            for row in after:
                predecessor = earlier.get((row["device"], row["inode"]))
                if predecessor:
                    unchanged = all(predecessor[key] == row[key] for key in ("sha256", "bytes", "mtime_ns"))
                    disposition = retired if unchanged else rewritten
                    disposition[row["path"]] = predecessor["path"]
        copyfile(compile_dest, actual_dest)
    finally:
        compile_dest.unlink(missing_ok=True)
    normalized = added[:-1] + ["$BUILD_SCOPE=/selected-build"]
    with journal.open("a", encoding="utf-8") as log:
        log.write(json.dumps({"rustc": native, "configured_arguments": normalized,
                              "compiler_elapsed_ns": elapsed, "source_sha256": sha256(input_bytes).hexdigest(),
                              "source_bytes": len(input_bytes), "before": before, "after": after,
                              "inode_reuses": retired, "same_inode_rewritten": rewritten}, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

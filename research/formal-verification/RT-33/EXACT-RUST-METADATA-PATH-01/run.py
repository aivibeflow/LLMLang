"""Measure whether a single Rust source path changes metadata in an exact rlib projection."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PREDECESSOR = HERE.parent / "EXACT-LAYOUT-DUAL-ABI-01"
PRIOR = runpy.run_path(str(PREDECESSOR / "run.py"))
from mcp_e2e import server, shutdown_suite_daemons, stop_suite_daemon

SELECTION = "wire_port"


def pinned_source(path):
    """Match the maintained compiler route to the locked server revision."""
    archived = subprocess.check_output(["git", "show", f"{PRIOR['PIN']}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert archived == path.read_bytes()
    return sha256(archived).hexdigest()


def archive(ar, path):
    """Extract the Rust metadata and the one ELF code member as exact bytes."""
    entries = subprocess.check_output([ar, "t", path], text=True).splitlines()
    assert len(entries) == 2 and "lib.rmeta" in entries, entries
    code, = set(entries) - {"lib.rmeta"}
    assert code.endswith(".o")
    members = {name: subprocess.check_output([ar, "p", path, name]) for name in entries}
    assert members[code][:4] == b"\x7fELF"
    return path.read_bytes(), members["lib.rmeta"], members[code]


def production(args, root, wrapper, published, ordinal):
    """Build one unchanged native snapshot in a fresh normal Toolchain catalog."""
    captured, state = root / f"capture-{ordinal}", root / f"builder-{ordinal}"
    env = {"RUSTC": str(wrapper), "LLMLANG_REAL_RUSTC": str(args.rustc), "LLMLANG_RUSTC_CAPTURE": str(captured)}
    with patch.dict(os.environ, env), server(args.server, state) as client:
        restored = client.call("import_package", {"path": published["package_path"]})
        assert restored["snapshot_id"] == published["snapshot_id"], restored
        built = client.call("build_package", {"snapshot_id": restored["snapshot_id"], "target": "linux-x86_64",
                            "artifact_kind": "native", "optimize": True})
        assert built["verification_status"] == "unchecked", built
        artifact = Path(built["artifact"])
        contents = archive(args.ar, artifact)
        artifact.unlink()
    stop_suite_daemon(state)
    request = json.loads((captured / "command.json").read_text())
    source, = [word for word in request["args"] if word.endswith("/package.rs")]
    return {"command": request, "source": Path(source), "source_bytes": (captured / "generated.rs").read_bytes(),
            "archive": contents, "exports": built["exports"]}


def invocation(command):
    """Identify exact source and output positions for the admitted rustc request."""
    output = command.index("-o") + 1
    source, = [index for index, word in enumerate(command) if word.endswith("/package.rs")]
    assert command[command.index("--crate-type") + 1] == "rlib"
    assert command[command.index("--target") + 1] == "x86_64-unknown-linux-gnu"
    assert not any(word in command for word in ("--extern", "-L", "-l", "--remap-path-prefix")), command
    assert "opt-level=3" in command
    return source, output


def compact_args(command):
    """Project only the two run-specific paths in an otherwise exact invocation."""
    source, output = invocation(command)
    normalized = list(command)
    normalized[source], normalized[output] = "$SOURCE/package.rs", "$OUTPUT/program"
    return normalized


def direct(args, cmd, source, cwd, output, remap=None):
    """Replay the exact rustc request with explicit pathname controls."""
    si, oi = invocation(cmd)
    params = list(cmd)
    params[si], params[oi] = str(source), str(output)
    if remap is not None:
        params += ["--remap-path-prefix", f"{source.parent}={remap}"]
    proc = subprocess.run([args.rustc, *params], cwd=cwd, capture_output=True, text=True, timeout=20)
    assert proc.returncode == 0 and not proc.stdout, proc
    assert proc.stderr.count("warning: unused import") == 2 and "warning: 2 warnings emitted" in proc.stderr, proc
    members = archive(args.ar, output)
    output.unlink()
    return members


def relation(left, right):
    """Measure exact changed surfaces without normalizing metadata or archive bytes."""
    return {label: first == second for label, first, second in
            zip(("whole_archive", "rust_metadata", "elf_code_member"), left, right, strict=True)}


def identity(contents):
    """Retain the exact identities for the nonreproducible samples separately."""
    return {label + "_sha256": sha256(member).hexdigest() for label, member in
            zip(("whole_archive", "rust_metadata", "elf_code_member"), contents, strict=True)}


def path_counts(contents, path):
    """Count literals in each archive member; presence alone implies no cause."""
    token = os.fsencode(path)
    return {label: member.count(token) for label, member in
            zip(("whole_archive", "rust_metadata", "elf_code_member"), contents, strict=True)}


def measure(args, root):
    """Observe ordinary variation followed by matched one-variable compiler controls."""
    author = root / "author"
    with server(args.server, author) as client:
        published, _ = PRIOR["auth"](client, SELECTION)
    stop_suite_daemon(author)
    predecessor = json.loads((PREDECESSOR / "evidence.json").read_text())["profiles"][SELECTION]
    assert published["snapshot_id"] == predecessor["published_snapshot"]
    wrapper = root / "rustc"
    wrapper.write_text("#!/bin/sh\nexec "
                       + shlex.join((sys.executable, str(HERE / "capture-rustc.py"))) + ' "$@"\n')
    wrapper.chmod(0o755)
    ordinary = [production(args, root, wrapper, published, index) for index in (1, 2)]
    a, b = ordinary
    assert a["source"] != b["source"] and a["source_bytes"] == b["source_bytes"]
    args.generated.write_bytes(a["source_bytes"])
    assert compact_args(a["command"]["args"]) == compact_args(b["command"]["args"])
    assert all(row["command"]["cwd"] == str(row["source"].parent) for row in ordinary)
    assert a["exports"] == b["exports"] == predecessor["targets"]["observations"]["native_O3"]["exports"]
    prior_code, = predecessor["targets"]["observations"]["native_O3"]["archive_code_members"].values()
    assert all(identity(row["archive"])["elf_code_member_sha256"] == prior_code for row in ordinary)

    paths = {key: root / key for key in ("src-a", "src-b", "cwd-a", "cwd-b", "out-a", "out-b")}
    for path in paths.values():
        path.mkdir()
    sa, sb = (paths[key] / "package.rs" for key in ("src-a", "src-b"))
    for source in (sa, sb):
        source.write_bytes(a["source_bytes"])
    cwd_a, cwd_b = (paths[key] for key in ("cwd-a", "cwd-b"))
    out_a, out_b = (paths[key] / "program" for key in ("out-a", "out-b"))
    mapped = "/llmlang-fixture-source"
    cmd = a["command"]["args"]
    jobs = {
        "base": (sa, cwd_a, out_a, None),
        "repeat": (sa, cwd_a, out_a, None),
        "source_only": (sb, cwd_a, out_a, None),
        "cwd_only": (sa, cwd_b, out_a, None),
        "output_only": (sa, cwd_a, out_b, None),
        "remap_a": (sa, cwd_a, out_a, mapped),
        "remap_b": (sb, cwd_a, out_a, mapped),
        "ordinary_style_a": (sa, sa.parent, out_a, mapped),
        "ordinary_style_b": (sb, sb.parent, out_a, mapped),
    }
    controls = {name: direct(args, cmd, *job) for name, job in jobs.items()}
    comparisons = {name: relation(controls["base"], controls[name])
                   for name in ("repeat", "source_only", "cwd_only", "output_only")}
    comparisons["remapped_sources"] = relation(controls["remap_a"], controls["remap_b"])
    comparisons["remapped_source_and_cwd"] = relation(controls["ordinary_style_a"], controls["ordinary_style_b"])
    production_difference = relation(a["archive"], b["archive"])
    paths_changed = {"whole_archive": False, "rust_metadata": False, "elf_code_member": True}
    identical = dict.fromkeys(paths_changed, True)
    assert production_difference == comparisons["source_only"] == comparisons["cwd_only"] == paths_changed
    assert all(comparisons[name] == identical for name in
               ("repeat", "output_only", "remapped_sources", "remapped_source_and_cwd")), comparisons
    known_paths = {"ordinary_a": path_counts(a["archive"], a["source"]),
                   "ordinary_b": path_counts(b["archive"], b["source"]),
                   "base": path_counts(controls["base"], sa),
                   "changed_source": path_counts(controls["source_only"], sb),
                   "base_cwd": path_counts(controls["base"], cwd_a),
                   "changed_cwd": path_counts(controls["cwd_only"], cwd_b),
                   "remapped_a": path_counts(controls["remap_a"], Path(mapped) / "package.rs"),
                   "remapped_b": path_counts(controls["remap_b"], Path(mapped) / "package.rs"),
                   "remapped_same_source_and_cwd": path_counts(controls["ordinary_style_a"], Path(mapped) / "package.rs")}
    return ({"snapshot": published["snapshot_id"], "generated_source_sha256": sha256(a["source_bytes"]).hexdigest(),
             "generated_source_bytes": len(a["source_bytes"]), "normalized_ordinary_args": compact_args(cmd),
             "stable_production_code_sha256": prior_code, "ordinary_equality": production_difference,
             "controlled_equalities": comparisons, "known_path_literal_counts": known_paths},
            {"ordinary_a": identity(a["archive"]), "ordinary_b": identity(b["archive"]),
             **{name: identity(contents) for name, contents in controls.items()}})


def main():
    """Emit bounded reproducible equality findings and independent exact raw samples."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "ar"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    parser.add_argument("--generated", type=Path, required=True)
    args = parser.parse_args()
    digest = PRIOR["checksum"]
    assert digest(args.server) == PRIOR["SERVER_SHA"]
    pin = ROOT / "draft/src/server/native.rs"
    try:
        with patch.dict(os.environ, {"LC_ALL": "C", "RUSTC": str(args.rustc)}), TemporaryDirectory(
                prefix="llmlang-rmeta-scope-") as directory:
            stable, raw = measure(args, Path(directory))
    finally:
        shutdown_suite_daemons()
    args.raw.write_text(json.dumps(raw, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"experiment": stable, "source_revision": PRIOR["PIN"], "python": platform.python_version(),
                      "tools": {name: digest(getattr(args, name)) for name in ("server", "rustc", "ar")},
                      "sources": {str(path.relative_to(ROOT)): digest(path) for path in (
                          Path(__file__), HERE / "capture-rustc.py", PREDECESSOR / "run.py",
                          PREDECESSOR / "evidence.json")},
                      "compiler_route_source_sha256": pinned_source(pin)}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

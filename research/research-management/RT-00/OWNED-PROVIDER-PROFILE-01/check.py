"""Independently exercise every finite legal start of the exact accepted provider profiles."""

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

BASE = "341e984f3976185cbcd00f98bedc462025aeb7d9"
SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
RT04 = Path("research/language-design/RT-04")
FIXTURE = RT04 / "STATIC-OWNED-PROVIDERS-01"
TRACER = Path("research/toolchain-and-collaboration/RT-11/CONSUMED-CONTRACT-SHARED-LIBRARY-01/trace_rustc.py")
HELPERS = Path("draft/build/server/tests")
LAYOUTS = ("flat", "embedded")


def fingerprint(path):
    """Identify exact input and output files by their bytes."""
    with path.open("rb") as stream:
        return {"bytes": path.stat().st_size, "sha256": hashlib.file_digest(stream, "sha256").hexdigest()}


def load_inputs(repo):
    """Check exact old study, implementation and policy sources before replay."""
    names = [FIXTURE / name for name in ("replay.py", "protocol.json", "bodies.json", "replay-37.json", "replay-91.json")]
    names.extend(HELPERS / name for name in ("associated_operations_target.py", "mcp_e2e.py", "mcp_test_daemon.py"))
    names.extend((TRACER, RT04 / "RT-04-STATIC-OWNED-PROVIDERS.md", Path("draft/build/server/mcp_client.py"),
                  Path("draft/src/server/state_verification.rs"), Path("draft/src/server/native.rs"),
                  Path("draft/adr/026-structure-contracts-and-invariant-verification.md"),
                  Path("draft/adr/052-ownership-and-memory-model.md")))
    changes = subprocess.check_output(
        ["git", "-C", repo, "diff", "--name-only", SOURCE, BASE, "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    assert not changes
    sources = {}
    for path in names:
        blob = subprocess.check_output(["git", "-C", repo, "rev-parse", f"{BASE}:{path}"], text=True).strip()
        data = subprocess.check_output(["git", "-C", repo, "cat-file", "blob", blob])
        assert (repo / path).read_bytes() == data
        sources[str(path)] = {"git_blob": blob, "sha256": hashlib.sha256(data).hexdigest()}
    return sources


def author_setup(repo):
    """Load and reuse the pinned ordinary authoring path without its native witness oracle."""
    sys.path.insert(0, str(repo / HELPERS))
    import associated_operations_target as helpers
    import mcp_e2e as mcp
    location = importlib.util.spec_from_file_location("old_provider_author", repo / FIXTURE / "replay.py")
    producer = importlib.util.module_from_spec(location)
    location.loader.exec_module(producer)
    for name in ("EDITION", "PLAIN", "borrow", "function", "publish_as", "version"):
        setattr(producer, name, getattr(helpers, name))
    for name in ("apply_request", "local", "scope", "read_object"):
        setattr(producer, name, getattr(mcp, name))
    return producer, mcp


def selected_export(client, snapshot, evidence, version):
    """Compare exact native input identities to structural and binding rows of the ordinary export."""
    package = Path(snapshot["package_path"])
    snapshots = {table: json.loads((package / f"{table}.json").read_text())
                 for table in ("structures", "bindings", "functions")}
    expected_provider = evidence["providers"][int(version) - 1]
    row, = [row for row in snapshots["functions"] if row["implHash"] == expected_provider]
    assert row["functionSignatureHash"] == evidence["signature_hash"]
    bind, = [row for row in snapshots["bindings"] if row["interfaceHash"] == evidence["interface"]]
    assert bind["implHash"] == expected_provider
    structures = {}
    for role in ("open", "settled"):
        struct, = [entry for entry in snapshots["structures"]
                   if entry["structImplHash"] == evidence["structures"][role]]
        declaration = struct["canonicalDeclaration"]
        policy = declaration.get("copyPolicy", declaration.get("copy_policy"))
        assert policy == evidence["published_copy_policy"], declaration
        assert struct["contractHash"] == evidence["structures"][f"{role}_rules"]
        structures[role] = struct | {"declared_copy_policy": policy}
    imported = client.call("import_package", {"path": str(package)})
    assert imported["snapshot_id"] == snapshot["snapshot_id"] and imported["version"] == version
    return {"snapshot": imported["snapshot_id"], "import_status": imported["verification_status"],
            "binding": bind, "function": row, "structures": structures}


def expected(version):
    """Enumerate all legal starts independently of the archived native witness."""
    return [[lower, upper, lower if version == "1" else 2, 2]
            for lower in range(3) for upper in range(3) if lower <= upper]


def native(client, snapshot, evidence, name, selector, layout, optimize, rustc, scratch, journal):
    """Build exact rlib, exercise all legal starts and check native Copy visibility."""
    version = snapshot["version"]
    source = scratch / "probe.rs"
    executable = scratch / "probe"
    before = journal.read_text().splitlines() if journal.exists() else []
    exported = selected_export(client, snapshot, evidence, version)
    built = client.call("build_package", {"snapshot_id": exported["snapshot"], "target": "linux-x86_64",
                                          "optimize": optimize})
    path = Path(built["artifact"])
    try:
        after = journal.read_text().splitlines()
        assert after[:len(before)] == before
        compiler, = map(json.loads, after[len(before):])
        args = compiler["arguments"]
        assert args[args.index("--target") + 1] == "x86_64-unknown-linux-gnu"
        assert args[args.index("--crate-type") + 1] == "rlib"
        flags = [flag for flag in args if flag.startswith("opt-level=")]
        assert flags == (["opt-level=3"] if optimize else [])
        assert "overflow-checks=yes" in args and "target-cpu=x86-64" in args
        make, advance = [built["exports"][f"{name}.{suffix}"] for suffix in ("make_open", "Open.advance")]
        program = f"""fn main() {{
    for lower in 0..=2 {{
        for upper in 0..=2 {{
            if lower > upper {{ continue; }}
            let mut value = llmlang_native::{make}();
            value.{selector}upper = upper;
            value.{selector}lower = lower;
            let initial = (value.{selector}lower, value.{selector}upper);
            llmlang_native::{advance}(&mut value);
            println!("{{}} {{}} {{}} {{}}", initial.0, initial.1, value.{selector}lower, value.{selector}upper);
        }}
    }}
}}
"""
        source.write_text(program)
        rust_args = [rustc, "--edition=2021", source, "--extern", f"llmlang_native={path}"]
        subprocess.run([*rust_args, "-o", executable], capture_output=True, check=True, timeout=60)
        ran = subprocess.run([executable], capture_output=True, text=True, check=True, timeout=10)
        values = [[int(part) for part in line.split()] for line in ran.stdout.splitlines()]
        assert not ran.stderr and values == expected(version)
        checks = {
            "copy_bound": (f"fn requires_copy<T: Copy>(_: &T) {{}}\nfn main() {{ requires_copy(&llmlang_native::{make}()); }}",
                           "E0277"),
            "read_after_assignment": (f"fn main() {{ let old = llmlang_native::{make}(); let new = old; "
                                      f'println!("{{}} {{}}", new.{selector}lower, old.{selector}lower); }}',
                                      "E0382"),
        }
        controls = {}
        for key, (test, refusal) in checks.items():
            source.write_text(test + "\n")
            result = subprocess.run([*rust_args, "--emit=metadata", "-o", scratch / "probe.rmeta"],
                                    capture_output=True, text=True, timeout=30)
            codes = re.findall(r"(?m)^error\[(E\d+)\]", result.stderr)
            if layout == "flat":
                assert result.returncode != 0 and codes == [refusal], result.stderr
            else:
                assert result.returncode == 0 and not codes, result.stderr
            controls[key] = {"source": test, "exit": result.returncode, "codes": codes}
        return {"export": exported, "compiler": compiler, "archive": fingerprint(path),
                "program": program, "consumer": fingerprint(executable), "observation": values,
                "controls": controls, "stderr": ran.stderr, "exit": ran.returncode,
                "build_optimization_requested": optimize, "version": version}
    finally:
        path.unlink()
        executable.unlink(missing_ok=True)


def join_history(repo, layouts):
    """Compare stable primary identities and archived proof dispositions without equating fresh snapshots."""
    prior = [json.loads((repo / FIXTURE / f"replay-{seed}.json").read_text()) for seed in (37, 91)]
    stable = ("providers", "structures", "interface", "signature_hash", "signature", "published_copy_policy")
    for name, current in layouts.items():
        proof = current["author"]
        old = [run["layouts"][name] for run in prior]
        assert all(proof[key] == reference[key] for reference in old for key in stable)
        for reference in old:
            assert proof["pilot_failure"] == reference["pilot_failure"]
            assert proof["authored_owned_transition"] == reference["authored_owned_transition"]
            assert proof["embedded_move_only_refusals"] == reference["embedded_move_only_refusals"]
            cases = {(item["version"], item["optimize"]): item for item in reference["native"]}
            for row in current["native"]:
                key = (row["version"], row["build_optimization_requested"])
                assert row["observation"][0] == cases[key]["observation"][:4]
    return prior[0]["server_sha256"]


def main():
    """Replay all pinned accepted rows with separate ordinary and native routes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--rustc", type=Path, required=True)
    args = parser.parse_args()
    repo, server, rustc = args.repo.resolve(), args.server.resolve(), args.rustc.absolute()
    sources = load_inputs(repo)
    producer, mcp = author_setup(repo)
    layouts = {}
    with TemporaryDirectory(prefix="llmlang-owned-profile-") as folder:
        scratch = Path(folder)
        try:
            with mcp.server(server, scratch / "author") as client:
                entries = {name: producer.author(client, name) for name in LAYOUTS}
            mcp.stop_suite_daemon(scratch / "author")
            wrapper = scratch / "rustc"
            wrapper.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(repo / TRACER)]) + ' "$@"\n')
            wrapper.chmod(0o700)
            journal = scratch / "compiler.jsonl"
            environment = {"RUSTC": str(wrapper), "LLMLANG_SHARED_REAL_RUSTC": str(rustc),
                           "LLMLANG_SHARED_COMPILER_JOURNAL": str(journal)}
            with patch.dict(os.environ, environment):
                with mcp.server(server, scratch / "fresh-builder") as fresh:
                    for layout, (name, selector, snapshots, evidence) in entries.items():
                        rows = [native(fresh, snapshot, evidence, name, selector, layout, optimized,
                                       rustc, scratch, journal)
                                for snapshot in snapshots for optimized in (False, True)]
                        layouts[layout] = {"author": evidence, "native": rows}
        finally:
            mcp.shutdown_suite_daemons()
    assert fingerprint(server)["sha256"] == join_history(repo, layouts)
    print(json.dumps({"baseline": BASE, "native_source": SOURCE, "sources": sources, "server": fingerprint(server),
                      "seed": os.environ.get("PYTHONHASHSEED"), "python": sys.version.split()[0],
                      "rustc": subprocess.check_output([rustc, "-vV"], text=True).splitlines(),
                      "layouts": layouts}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

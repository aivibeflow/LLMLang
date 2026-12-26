"""Publish and restore the opt-in bounded compiler command on an exact captured closure.

Pass the capture directory saved by the full scoped-command witness. Its
packages directory may be bundled with the capture or supplied separately.
The fixture uses NAME/@unified entries and copies them through Git.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

from bootstrap_scoped_bounded_projection import CANDIDATE, bounded_item, check_capture, run_cases
from bootstrap_scoped_command_projector_e2e import (
    SCOPED_COMMAND, binding, build, emitted_item, named_command, record_compiler_source,
)
from bootstrap_spg_framing_e2e import field_bytes
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_first_block_e2e import (
    COMMAND_ROWS, COMPILER, PLAIN, PROJECTOR, command_build_links, compiler_function,
    open_workspace, package_tables, source,
)
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness


BOUNDED_COMMAND = "command_dispatch_current_bounded"
LINUX = ("x86_64", "linux")


def package_archive(work, catalog, receipt, publication):
    selected = {row["library"]: row for row in receipt["resolved_dependencies"]}
    builtin, stdlib = selected["builtin"], selected["stdlib"]
    packages = [("builtin", builtin)]
    if syscalls_pin := stdlib["imports"].get("syscalls:native_package"):
        syscalls = selected.get("syscalls", {"version_hash": syscalls_pin,
                              "imports": {"builtin:native_package": builtin["version_hash"]}})
        assert syscalls["version_hash"] == syscalls_pin
        packages.append(("syscalls", syscalls))
    packages.extend([("stdlib", stdlib), (COMPILER, publication)])
    return [(clean_git_package(work / name, {"package_name": name, "package_path": catalog / name / "@unified"}),
             {key: expected[key] for key in ("version_hash", "imports")}) for name, expected in packages]


def restore(client, archives):
    assert client.call("inspect_spg", {})["packages"] == []
    for path, expected in archives:
        package = client.call("import_package", {"path": str(path)})
        assert {key: package[key] for key in expected} == expected
    return package


def changed_stdlib_context(client, work, syscalls, original):
    """Publish a changed dependency context while retaining the stdlib VersionHash."""
    staged = apply(client, open_workspace(client, "syscalls"), "scoped-context-provider",
                   [PLAIN, *public_function("syscalls", "context_probe", "() -> I32", "{ return 1i32; }")])
    verify(client, staged)
    provider = publish(client, staged)
    assert provider["version_hash"] != syscalls["version_hash"]
    assert provider["imports"] == syscalls["imports"]
    workspace = open_workspace(client, "stdlib")
    staged = apply(client, workspace, "scoped-context-repin", [{
        "op": "put_import", "library": "syscalls", "type": "native_package", "version": provider["version_hash"],
    }])
    verify(client, staged)
    stdlib = publish(client, staged)
    assert stdlib["version_hash"] == original["version_hash"], (original["version_hash"], stdlib["version_hash"])
    assert stdlib["imports"] == {**original["imports"], "syscalls:native_package": provider["version_hash"]}
    return [(clean_git_package(work / package["package_name"], package),
             {key: package[key] for key in ("version_hash", "imports")})
            for package in (provider, stdlib)]


def check_changed_context(client, active, receipts, links):
    """Refuse stale build receipts for the same compiler and stdlib versions."""
    restored = restore(client, active)
    for level, receipt in receipts.items():
        error = client.call("build_package", {
            "target": "linux-x86_64", "package_name": COMPILER, "optimize": bool(level),
            "expected_version_hash": restored["version_hash"], "expected_build_inputs": receipt,
        }, succeeds=False)
        assert error["code"] == "MissingDependency", error
        assert error["message"] == "recorded build inputs differ from the resolved build", error

    rebuilt = build(client, restored, 0)
    expected_stdlib = active[-2][1]
    selected_stdlib, = (item for item in rebuilt["resolved_dependencies"] if item["library"] == "stdlib")
    assert {key: selected_stdlib[key] for key in expected_stdlib} == expected_stdlib, selected_stdlib
    assert command_build_links(rebuilt, restored) == links
    assert rebuilt["build_inputs"]["generated_source_sha256"] == receipts[0]["generated_source_sha256"]


def compact_literal(full, projector, launcher):
    _, (opening, cut, resume) = bounded_item(full, projector, launcher)
    return full[:opening] + b" if source_mode > 3 { return Ok (Vec :: new ()) ; }" + full[opening:cut] + full[resume:]


def author(client, projector, links, full, bounded):
    tables = package_tables(client, COMPILER)
    legacy = binding(tables, SCOPED_COMMAND, LINUX)
    named_fallback = binding(tables, "command_dispatch", LINUX)["implHash"]
    field = binding(tables, "field_end", ("", ""))["implHash"]
    _, signature, _ = source(COMPILER, COMMAND_ROWS["command_dispatch"])
    ordinary = named_command(projector["implHash"], projector["canonicalBody"].encode(),
                             projector["functionSignatureHash"], projector["providedContractHash"],
                             links, full, named_fallback, field)
    refusal = '    if !full {\n        return stdlib::to_vec(b"");\n    }\n'
    full_result = "stdlib::to_vec(b" + json.dumps(full.decode()) + ")"
    assert ordinary.count(refusal) == ordinary.count(full_result) == 1
    ordinary = ordinary.replace(refusal, "", 1)

    def operations(compact):
        tail = "if full { return " + full_result + "; }\n    stdlib::to_vec(b" + json.dumps(compact.decode()) + ")"
        candidate = ordinary.replace(full_result, tail, 1)
        return [PLAIN, *compiler_function(BOUNDED_COMMAND, signature, candidate)]

    workspace = open_workspace(client, COMPILER)
    address = {"workspace_id": workspace["workspace_id"]}
    before = client.call("inspect_workspace", address)
    error = apply(client, workspace, "compact-wrong-rust", operations(bounded + b" "), succeeds=False)
    assert error["code"] == "ValidationFailed" and "bounded projector Rust differs" in error["message"], error
    assert client.call("inspect_workspace", address) == before
    staged = apply(client, workspace, "compact-exact-rust", operations(bounded))
    verify(client, staged)
    publication = publish(client, staged)
    tables = package_tables(client, COMPILER)
    assert binding(tables, SCOPED_COMMAND, LINUX) == legacy
    current = binding(tables, BOUNDED_COMMAND, LINUX)
    assert current["implHash"] == staged["identities"][BOUNDED_COMMAND] != legacy["implHash"]
    assert current["canonicalTextVersion"] == 1
    assert current["bodyHash"] == digest("llmlang-semantic-ast/v1", current["semanticBody"])
    assert (current["functionSignatureHash"], current["providedContractHash"]) == (
        legacy["functionSignatureHash"], legacy["providedContractHash"])
    obligations = {row["calleeImplHash"] for row in tables["verification_obligations"].values()
                   if row["kind"] == "call_compatibility" and row["callerImplHash"] == current["implHash"]}
    assert obligations == {named_fallback, field}
    return publication, current


def execute(work, built, level, projector, links, full, bounded):
    pin, contract, signature = (projector[key].encode() for key in ("implHash", "providedContractHash", "functionSignatureHash"))
    _, prototype, _ = source(COMPILER, PROJECTOR)
    fields = [pin, projector["canonicalBody"].encode(), contract, signature, b"x86_64", b"linux", signature, prototype.encode()]
    for name, data in (("exact.row", field_bytes(fields)),
                       ("portable.row", field_bytes([*fields[:4], b"", b"", *fields[6:]])),
                       ("expected-full.rs", full), ("expected-bounded.rs", bounded)):
        (work / name).write_bytes(data)

    def include(name):
        return "include_bytes!(" + json.dumps(str(work / name)) + ")"

    old, new = (built["exports"][f"{COMPILER}.{name}"] for name in (SCOPED_COMMAND, BOUNDED_COMMAND))
    emitted = work / "emitted-bounded.rs"
    run_native_witness(work, built, level, "bounded-command-e2e", f"""
fn main() {{
    let old = llmlang_native::{old};
    let new = llmlang_native::{new};
    let (pin, contract, signature) = (b"{pin.decode()}", b"{contract.decode()}", b"{signature.decode()}");
    let links = &{list(links)};
    let row = {include('exact.row')};
    assert_eq!(old(row, pin, contract, signature, links, true).unwrap().as_slice(), {include('expected-full.rs')});
    assert!(old(row, pin, contract, signature, links, false).unwrap().is_empty());
    assert_eq!(new(row, pin, contract, signature, links, true).unwrap().as_slice(), {include('expected-full.rs')});
    let compact = new(row, pin, contract, signature, links, false).unwrap();
    assert_eq!(compact.as_slice(), {include('expected-bounded.rs')});
    let swapped = [&links[64..], &links[..64]].concat();
    for full in [true, false] {{
        assert!(new(row, pin, contract, signature, &swapped, full).unwrap().is_empty());
        assert!(new(&row[..row.len()-1], pin, contract, signature, links, full).unwrap().is_empty());
        assert!(new({include('portable.row')}, pin, contract, signature, links, full).unwrap().is_empty());
    }}
    std::fs::write({json.dumps(str(emitted))}, compact).unwrap();
}}
""")
    return emitted.read_bytes()


def relink(work, compiled, compact, level, symbols, links, contract, rustc):
    exact_symbol = symbols[0].encode()
    assert compact.startswith(b"pub fn " + exact_symbol)
    translated = work / "compact-command-context.rs"
    translated.write_bytes(compiled + b"\n" + compact.replace(exact_symbol, CANDIDATE.encode(), 1) + b"\n")
    artifact = work / f"libllmlang_native_compact_command_{level}.rlib"
    subprocess.run([
        rustc, "--edition=2021", "--crate-name", "llmlang_native", "--crate-type", "rlib",
        "--target", "x86_64-unknown-linux-gnu", "-C", "target-cpu=x86-64", "-C", "overflow-checks=yes",
        "-C", f"opt-level={level}", str(translated), "-o", str(artifact),
    ], check=True, capture_output=True, timeout=120)
    run_cases(work, artifact, level, symbols, links, contract)


def exercise(server, work, directory, catalog):
    compiled = (directory / "compiled-source.rs").read_bytes()
    selected = json.loads((directory / "selected-projector.json").read_bytes())
    previous = json.loads((directory / "scoped-command-publication.json").read_bytes())
    prior_receipts = json.loads((directory / "exact-scoped-receipts.json").read_bytes())
    symbols, links, _ = check_capture(compiled, selected, previous, prior_receipts)
    full = emitted_item(compiled, symbols[0])
    bounded = compact_literal(full, *symbols[:2])
    projector = selected["projector"]
    archives = package_archive(work, catalog, prior_receipts["0"], previous)
    with_syscalls = "syscalls:native_package" in archives[-2][1]["imports"]
    rustc, wrapper, captured = record_compiler_source(work)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}):
        with session(server, work / "author", shutdown_timeout=60) as client:
            restore(client, archives)
            assert binding(package_tables(client, COMPILER), "row_projector_active_renderer", LINUX) == projector
            build(client, previous, 0, prior_receipts["0"])
            publication, row = author(client, projector, links, full, bounded)
            receipts = {level: build(client, publication, level)["build_inputs"] for level in (0, 3)}
            archive = clean_git_package(work / "updated-compiler", publication)
            if with_syscalls:
                different_context = changed_stdlib_context(client, work / "changed-context", archives[-3][1], archives[-2][1])
        active = [*archives[:-1], (archive, {key: publication[key] for key in ("version_hash", "imports")})]
        for backend in ("file", "sqlite"):
            cold = work / f"cold-{backend}"
            cold.mkdir()
            with session(server, cold / "catalog", backend, shutdown_timeout=60) as client:
                restored = restore(client, active)
                assert binding(package_tables(client, COMPILER), BOUNDED_COMMAND, LINUX) == row
                for level, receipt in receipts.items():
                    built = build(client, restored, level, receipt)
                    native_source = captured.read_bytes()
                    assert hashlib.sha256(native_source).hexdigest() == receipt["generated_source_sha256"]
                    assert emitted_item(native_source, symbols[0]) == full
                    assert command_build_links(built, restored) == links
                    compact = execute(cold, built, level, projector, links, full, bounded)
                    relink(cold, native_source, compact, level, symbols, links, projector["providedContractHash"].encode(), rustc)
                    print(f"{backend} O{level}: restored and relinked {len(compact)} compact bytes", flush=True)
            if with_syscalls:
                changed = [*active[:-3], *different_context, active[-1]]
                with session(server, cold / "changed-catalog", backend, shutdown_timeout=60) as client:
                    check_changed_context(client, changed, receipts, links)
                    print(f"{backend}: refused stale receipts at the same VersionHash", flush=True)
    print(json.dumps({"body_hash": row["bodyHash"], "implementation_hash": row["implHash"],
                      "version_hash": publication["version_hash"], "bounded_bytes": len(bounded),
                      "bounded_sha256": hashlib.sha256(bounded).hexdigest()}, sort_keys=True), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("capture_directory", type=Path)
    parser.add_argument("packages_directory", nargs="?", type=Path)
    args = parser.parse_args()
    capture = args.capture_directory.resolve(strict=True)
    packages = (args.packages_directory or capture / "packages").resolve(strict=True)
    with TemporaryDirectory(prefix="llmlang-scoped-bounded-command-") as directory:
        exercise(args.server.resolve(strict=True), Path(directory), capture, packages)

"""Publish the exact Linux File.seek caller and replay native behavior from clean Git."""

import argparse
import json
from pathlib import Path
import socket
import subprocess
from tempfile import TemporaryDirectory

from active_linux_open_acquisition_e2e import build, compile_rust
from mcp_e2e import local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_file_seek_diagnostic_e2e import (
    ARCHIVED_FILE, ARCHIVED_SEEK, LINUX, PLAIN, REVIEW, SEEK_FROM, archived,
)
from unified_first_block_e2e import LEVELS, check_stdio_build
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGES = ("builtin", "syscalls", "stdlib")
SEEK = "stdlib.io.seek"
IO_ERROR = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7"
CLOSE_REVIEW = REVIEW.with_name("implementation-073-075-linux-transfer-review.json")


def import_exact(client, package, path=None):
    """Restore the publication and compare both its version and imported versions."""
    restored = client.call("import_package", {"path": str(path or package["package_path"])})
    assert (restored["version_hash"], restored["imports"]) == (package["version_hash"], package["imports"]), restored


def author(client, packet):
    """Derive the current nominal receiver from stdlib and author the archived checked body."""
    wrapper = packet["wrapper"]
    original = client.call("inspect_spg", {"package_name": "stdlib", "mode": "raw"})["tables"]
    file, = (pin for pin, row in original["structures"].items()
             if row["canonicalDeclaration"]["name"] == "stdlib.File")
    assert original["constants"][IO_ERROR]["name"] == "stdlib.IoError", original["constants"][IO_ERROR]
    archived_seek, = (row for row in archived("functions") if row["implHash"] == ARCHIVED_SEEK)
    prototype, = (row["functionSignatureContent"] for row in archived("function_signatures")
                  if row["functionSignatureHash"] == archived_seek["functionSignatureHash"])
    signature = prototype.replace(ARCHIVED_FILE, file)
    assert signature != prototype and SEEK_FROM in signature and IO_ERROR in signature
    source = archived_seek["canonicalBody"]
    variants, = (row["canonicalDeclaration"]["enumeration"]["variants"] for row in archived("constants")
                 if row["constantHash"] == SEEK_FROM)
    opened = client.call("open_workspace", {"package_name": "stdlib"})
    prepared = apply(client, opened, "file-seek-types", [
        PLAIN,
        {"op": "put_enum", "id": "SeekFrom", "name": "stdlib.SeekFrom",
         "copy_policy": "copyable", "variants": variants},
        {"op": "put_interface", "id": "lseek", "name": "syscalls.lseek",
         "signature": wrapper["signature"], "public_contract": local("plain")},
    ])
    assert prepared["identities"]["SeekFrom"] == SEEK_FROM, prepared
    assert prepared["identities"]["lseek"] == wrapper["interface_hash"], prepared

    operations = public_function("stdlib", "seek", signature, source)
    operations[0].update(LINUX)
    operations[1]["name"] = SEEK
    operations[2].update(LINUX)

    changed = source.replace("(offset , 1u32)", "(offset , 2u32)")
    assert changed != source
    refusal = apply(client, prepared, "file-seek-changed-origin",
                    [PLAIN, {**operations[0], "canonical_body": changed}, *operations[1:]], succeeds=False)
    assert refusal["code"] == "ValidationFailed", refusal
    stale = apply(client, prepared, "file-seek-stale-provider", [
        {"op": "put_import", "library": "syscalls", "type": "native_package", "version": "f" * 64},
        PLAIN, *operations,
    ], succeeds=False)
    assert stale["code"] in ("MissingDependency", "ValidationFailed"), stale
    assert "syscalls" in json.dumps(stale) or "provider" in json.dumps(stale), stale
    assert client.call("inspect_workspace", {"workspace_id": prepared["workspace_id"]})["revision"] == prepared["revision"]

    staged = apply(client, prepared, "file-seek-exact", [PLAIN, *operations])
    implementation = staged["identities"]["seek"]
    verified = verify(client, staged)
    report = verified["report"]["report"]
    assert report["file_seek_native_source"] == "CHECKED_CONDITIONAL", report
    proof = report["file_seek"][implementation]
    assert proof["status"] == "CHECKED_CONDITIONAL" and proof["method"] == "file_seek_returning_paths", proof
    query = proof["query"]
    assert query["target"] == "linux-x86_64", query
    assert query["call_site"] == "/canonical_body/body/seek", query
    assert query["file"]["record_impl_hash"] == file, query
    assert proof["row"] == query["obligation"] and proof["row"]["caller_impl_hash"] == implementation, proof
    returning = query["returning_paths"]
    assert returning["provider"]["callee_impl_hash"] == wrapper["ordinary"]["impl_hash"], returning
    assert returning["primitive"]["callee_impl_hash"] == packet["builtin"]["impl_hash"], returning
    assert returning["primitive_obligation_hash"] == wrapper["ordinary"]["primitive_obligation"]["obligation_hash"], returning
    catalog = packet["candidate_catalog"]
    rule, = catalog["contract_rules"].values()
    kernel = returning["kernel_premise"]
    assert kernel["catalog_digest"] == catalog["digest"], kernel
    assert kernel["conditional_seek"]["assumptions"] == rule["predicate"]["syscall_boundary"]["assumptions"], kernel
    cleanup_catalog = json.loads(CLOSE_REVIEW.read_bytes())["descriptor_catalog"]["digest"]
    assert query["file"]["cleanup_catalog_digest"] == cleanup_catalog, query
    for field in ("cleanup_query_hash", "cleanup_compatibility_query_hash"):
        assert len(bytes.fromhex(query["file"][field])) == 32, query
    assert proof["assumptions"] == [f"sha256:{catalog['digest']}", f"sha256:{cleanup_catalog}"], proof
    upgrade, = (check for check in verified["dependency_upgrade"]["checks"]
                if check["caller_impl_hash"] == implementation and check["call_site"] == query["call_site"])
    assert upgrade["implementation_proof"] == {
        "backend": "checked_file_seek", "status": "CHECKED_CONDITIONAL",
        "obligation_hash": proof["obligation_hash"], "query_hash": proof["query_hash"],
    }, upgrade
    assert upgrade["assumptions"] == proof["assumptions"], upgrade
    paths = returning["paths"]
    assert [(path["from"], path.get("origin_word"), path["calls"]) for path in paths] == [
        ("Start", 0, 1), ("Start", None, 0), ("Current", 1, 1), ("End", 2, 1),
    ], returning
    assert paths[1]["first"] == 1 << 63 and paths[1]["descriptor_reads"] == 0, returning
    assert returning["descriptor_frame"]["local_ownership_transfers"] == 0, returning
    publication = publish(client, staged)
    tables = client.call("inspect_spg", {"package_name": "stdlib", "mode": "raw"})["tables"]
    assert proof["obligation_hash"] in tables["verification_obligations"]
    return publication, implementation, proof["query_hash"]


def observe(work, level, artifact):
    """Run the compiler-emitted public symbols on a file and a stream socket."""
    work.mkdir()
    seek = artifact["exports"][SEEK]
    stdin = artifact["exports"]["stdlib.io.stdin"]
    driver = work / "seek.rs"
    driver.write_text(fr"""
use llmlang_native::{{
    {seek} as seek, {stdin} as stdin,
    Constant_{SEEK_FROM} as From, Constant_{IO_ERROR} as IoError,
}};
use std::fs::File;
use std::io::Seek as _;
use std::os::fd::AsFd as _;

extern "C" {{
    fn fcntl(fd: i32, command: i32, ...) -> i32;
}}

fn main() {{
    let mut owned = stdin().unwrap().unwrap();
    let fd = owned.__llmlang_resource_get();
    assert!(fd > 2);
    if std::env::args().nth(1).as_deref() == Some("socket") {{
        assert!(matches!(seek(&mut owned, From::Current(0)), Ok(Err(IoError::Unsupported))));
    }} else {{
        let mut alias = File::from(std::io::stdin().as_fd().try_clone_to_owned().unwrap());
        assert!(matches!(seek(&mut owned, From::Start(3)), Ok(Ok(3))));
        assert_eq!(alias.stream_position().unwrap(), 3);
        assert!(matches!(seek(&mut owned, From::Current(-2)), Ok(Ok(1))));
        assert_eq!(alias.stream_position().unwrap(), 1);
        assert!(matches!(seek(&mut owned, From::Start(u64::MAX)), Ok(Err(IoError::InvalidInput))));
        assert!(matches!(seek(&mut owned, From::Current(i64::MIN)), Ok(Err(IoError::InvalidInput))));
        assert_eq!(alias.stream_position().unwrap(), 1);
        assert!(matches!(seek(&mut owned, From::End(-1)), Ok(Ok(7))));
        assert_eq!(alias.stream_position().unwrap(), 7);
        alias.seek(std::io::SeekFrom::Start(2)).unwrap();
        assert!(matches!(seek(&mut owned, From::Current(0)), Ok(Ok(2))));
        assert!(matches!(seek(&mut owned, From::Start(64)), Ok(Ok(64))));
        assert_eq!(alias.stream_position().unwrap(), 64);
        assert_eq!(alias.metadata().unwrap().len(), 8);
    }}
    assert_eq!(owned.__llmlang_resource_get(), fd);
    drop(owned);
    assert_eq!(unsafe {{ fcntl(fd, 1) }}, -1);
    assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(9));
    assert!(unsafe {{ fcntl(0, 1) }} >= 0);
}}
""", encoding="utf-8")
    executable = work / "seek"
    compile_rust(work, level, driver, executable, "--extern", f"llmlang_native={artifact['artifact']}")
    path = work / "regular"
    path.write_bytes(b"12345678")
    with path.open("r+b") as regular:
        observed = subprocess.run([executable], stdin=regular, capture_output=True, timeout=15)
        assert (observed.returncode, observed.stdout, observed.stderr) == (0, b"", b""), observed
        assert regular.tell() == 64
    assert path.read_bytes() == b"12345678"
    stream, peer = socket.socketpair()
    with stream, peer:
        observed = subprocess.run([executable, "socket"], stdin=stream, capture_output=True, timeout=15)
        assert (observed.returncode, observed.stdout, observed.stderr) == (0, b"", b""), observed


def check_binding(artifact, stdlib, implementation, selection):
    """Bind build receipts and the callable symbol to both exact selected implementations."""
    assert artifact["exports"][SEEK].endswith(implementation), artifact["exports"]
    assert {
        "package_name": "syscalls", "interface_hash": selection["interface_hash"],
        "impl_hash": selection["implementation_hash"],
    } in artifact["build_inputs"]["bindings"], artifact["build_inputs"]
    assert artifact["build_inputs"]["imports"] == stdlib["imports"], artifact["build_inputs"]


def exercise(server, regenerated, work):
    """Author once and replay the same exact artifacts in two cold catalog backends."""
    receipt = json.loads((regenerated / "replay.json").read_bytes())
    originals = {name: {**receipt["publications"][name], "package_path": regenerated / "packages" / name}
                 for name in PACKAGES}
    packet = json.loads(REVIEW.read_bytes())
    selection = receipt["syscall_implementations"]["lseek"]
    assert selection["status"] == "CONDITIONAL", selection
    assert selection["implementation_hash"] == packet["wrapper"]["ordinary"]["impl_hash"], selection
    assert selection["interface_hash"] == packet["wrapper"]["interface_hash"], selection
    assert originals["stdlib"]["imports"]["syscalls:native_package"] == originals["syscalls"]["version_hash"]
    with session(server, work / "author", "file", shutdown_timeout=60) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        for name in PACKAGES:
            import_exact(client, originals[name])
        stdlib, implementation, query_hash = author(client, packet)
        assert stdlib["imports"] == originals["stdlib"]["imports"], stdlib
        receipts = {}
        for level in LEVELS:
            artifact = build(client, stdlib, level)
            check_stdio_build(artifact, originals["stdlib"], level)
            check_binding(artifact, stdlib, implementation, selection)
            receipts[level] = artifact["build_inputs"]

    packages = [originals["builtin"], originals["syscalls"], stdlib]
    paths = [clean_git_package(work / f"git-{package['package_name']}", package) for package in packages]
    for backend in ("file", "sqlite"):
        with session(server, work / f"cold-{backend}", backend, shutdown_timeout=60) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            missing = client.call("import_package", {"path": str(paths[-1])}, succeeds=False)
            assert missing["code"] == "MissingDependency", missing
            for package, path in zip(packages, paths, strict=True):
                import_exact(client, package, path)
            build(client, stdlib, 0, stale_version=originals["stdlib"]["version_hash"])
            for level in LEVELS:
                artifact = build(client, stdlib, level, expected=receipts[level])
                check_binding(artifact, stdlib, implementation, selection)
                observe(work / f"{backend}-O{level}", level, artifact)
                print(f"{backend} O{level}: exact File.seek, alias, signed errors and cleanup passed", flush=True)
    print(json.dumps({
        "version_hash": stdlib["version_hash"], "implementation": implementation,
        "query_hash": query_hash, "lseek_implementation": selection["implementation_hash"],
        "generated_source_sha256": {f"O{level}": inputs["generated_source_sha256"]
                                    for level, inputs in receipts.items()},
    }, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("regenerated", type=Path, help="baseline regenerate_linux_io.py output without --include-file-seek")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-active-file-seek-") as directory:
        exercise(args.server.resolve(strict=True), args.regenerated.resolve(strict=True), Path(directory))

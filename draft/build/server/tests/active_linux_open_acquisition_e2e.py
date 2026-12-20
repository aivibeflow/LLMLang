"""Compose the checked Linux CString, openat and close artifacts in a private witness."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from unified_first_block_e2e import (
    LEVELS,
    STDLIB,
    author_providers,
    author_stdlib,
    check_stdio_build,
    import_linux_stdio,
    open_workspace,
)
from unified_duplicates_e2e import session
from unified_stdlib_byte_sequence_e2e import clean_git_package


def build(client, publication, level, *, expected=None, stale_version=None):
    """Build using exact publication, import and optional native receipt pins."""
    args = {
        "target": "linux-x86_64",
        "package_name": publication["package_name"],
        "expected_version_hash": publication["version_hash"],
        "expected_imports": publication["imports"],
        "optimize": bool(level),
    }
    if expected is not None:
        args["expected_build_inputs"] = expected
    if stale_version is not None:
        refusal = client.call("build_package", {**args, "expected_version_hash": stale_version},
                              succeeds=False)
        assert refusal["code"] == "MissingDependency", refusal
        return None
    built = client.call("build_package", args)
    if expected is not None:
        assert built["build_inputs"] == expected, built["build_inputs"]
    return built


def checked_base(client, receipt, name, level):
    """Replay a regenerated provider and bind its symbols to the recorded export map."""
    publication = receipt["publications"][name]
    built = build(client, publication, level, expected=publication["build_inputs"][f"O{level}"])
    assert built["exports"] == publication["exports"], built["exports"]
    return built


def compile_rust(work, level, source, target, *args):
    """Build a witness for the same Linux x86-64 target as the restored artifacts."""
    compiled = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
        "-C", f"opt-level={level}", str(source), *args, "-o", str(target),
    ], cwd=work, capture_output=True, timeout=60)
    assert compiled.returncode == 0, compiled.stderr.decode("utf-8", errors="replace")


def observe(work, level, syscalls, stdlib):
    """Keep the checked CString alive through the exact openat call and close the acquired fd."""
    work.mkdir()
    openat = syscalls["exports"]["syscalls.openat"]
    close = syscalls["exports"]["syscalls.close"]
    c_string = stdlib["exports"]["stdlib.cstring_from_bytes"]

    # Both artifacts use the same Rust crate identity. The private shim
    # bridges only the borrowed C string and ordinary signed ABI results.
    bridge = work / "bridge.rs"
    bridge.write_text(f"""
use llmlang_native::{{{openat} as exact_openat, {close} as exact_close}};
use std::ffi::{{c_char, CStr}};

#[no_mangle]
pub unsafe extern "C" fn witness_open(path: *const c_char) -> i64 {{
    let path = unsafe {{ CStr::from_ptr(path) }};
    exact_openat(-100, path, 0x80000 | 0x800 | 0x100, 0).unwrap()
}}

#[no_mangle]
pub extern "C" fn witness_close(fd: u32) -> i64 {{
    exact_close(fd).unwrap()
}}
""", encoding="utf-8")
    compile_rust(work, level, bridge, work / "libopen_bridge.so", "--crate-type", "cdylib",
                 "--extern", f"llmlang_native={syscalls['artifact']}")

    driver = work / "driver.rs"
    driver.write_text(fr"""
use llmlang_native::{c_string} as c_string;
use std::ffi::{{c_char, NulError}};
use std::fs;
use std::os::unix::fs::MetadataExt;

extern "C" {{
    fn witness_open(path: *const c_char) -> i64;
    fn witness_close(fd: u32) -> i64;
    fn fcntl(fd: i32, command: i32, ...) -> i32;
}}

fn open(bytes: Vec<u8>, calls: &mut usize) -> Result<i64, NulError> {{
    let path = c_string(&bytes).unwrap()?;
    drop(bytes);
    *calls += 1;
    Ok(unsafe {{ witness_open(path.as_ptr()) }})
}}

fn main() {{
    let mut calls = 0;
    let fd = i32::try_from(open(b"regular".to_vec(), &mut calls).unwrap()).unwrap();
    assert!(fd >= 0);
    let descriptor_flags = unsafe {{ fcntl(fd, 1) }};
    let status_flags = unsafe {{ fcntl(fd, 3) }};
    assert_eq!(descriptor_flags & 1, 1);
    assert!(status_flags >= 0);
    assert_eq!(status_flags & (0x800 | 3), 0x800);
    let opened = fs::metadata(format!("/proc/self/fd/{{fd}}")).unwrap();
    let expected = fs::metadata("regular").unwrap();
    assert_eq!((opened.dev(), opened.ino()), (expected.dev(), expected.ino()));
    assert_eq!(unsafe {{ witness_close(fd as u32) }}, 0);
    assert_eq!(unsafe {{ fcntl(fd, 1) }}, -1);
    assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(9));

    assert_eq!(open(b"missing".to_vec(), &mut calls).unwrap(), -2);
    let invalid = open(b"regular\0tail".to_vec(), &mut calls).unwrap_err();
    assert_eq!(invalid.nul_position(), 7);
    assert_eq!(invalid.into_vec(), b"regular\0tail");
    assert_eq!(calls, 2);
}}
""", encoding="utf-8")
    executable = work / "witness"
    compile_rust(work, level, driver, executable, "--extern", f"llmlang_native={stdlib['artifact']}",
                 "-L", f"native={work}", "-l", "dylib=open_bridge",
                 "-C", f"link-arg=-Wl,-rpath,{work}")
    (work / "regular").write_bytes(b"checked acquisition\n")
    observed = subprocess.run([executable], cwd=work, capture_output=True, timeout=15)
    assert (observed.returncode, observed.stdout, observed.stderr) == (0, b"", b""), observed


def exercise(server, regenerated, work):
    """Reuse checked authoring and replay the exact acquisitions in cold File and SQLite stores."""
    receipt = json.loads((regenerated / "replay.json").read_text(encoding="utf-8"))
    for operation in ("openat", "close"):
        assert receipt["syscall_implementations"][operation]["status"] == "CONDITIONAL"
    with session(server, work / "author", "file", shutdown_timeout=60) as client:
        base, stdio = import_linux_stdio(client, regenerated)
        for level in LEVELS:
            checked_base(client, receipt, STDLIB, level)
        author_providers(client, builtin=base["builtin"], stdlib_workspace=open_workspace(client, STDLIB))
        stdlib = author_stdlib(client)
        assert stdlib["imports"]["syscalls:native_package"] == base["syscalls"]["version_hash"]
        assert stdlib["imports"]["builtin:native_package"] == base["builtin"]["version_hash"]
        receipts = {}
        for level in LEVELS:
            built = build(client, stdlib, level)
            check_stdio_build(built, stdio, level)
            assert "stdlib.io.open" not in built["exports"], built["exports"]
            receipts[level] = built["build_inputs"]

    packages = (base["builtin"], base["syscalls"], stdlib)
    paths = [clean_git_package(work / f"git-{package['package_name']}", package) for package in packages]
    for backend in ("file", "sqlite"):
        with session(server, work / f"cold-{backend}", backend, shutdown_timeout=60) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(paths[-1])}, succeeds=False)["code"] == "MissingDependency"
            for package, path in zip(packages, paths, strict=True):
                restored = client.call("import_package", {"path": str(path)})
                assert all(restored[key] == package[key] for key in ("version_hash", "imports")), restored
            build(client, stdlib, 0, stale_version=stdio["version_hash"])
            for level in LEVELS:
                checked_base(client, receipt, "builtin", level)
                syscalls = checked_base(client, receipt, "syscalls", level)
                for name in ("syscalls.stat", "syscalls.fstat"):
                    assert name not in syscalls["exports"], syscalls["exports"]
                built = build(client, stdlib, level, expected=receipts[level])
                check_stdio_build(built, stdio, level)
                observe(work / f"{backend}-O{level}", level, syscalls, built)
                print(f"{backend} O{level}: restored acquisition, flags, cleanup and path refusals passed",
                      flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("linux_io", type=Path, help="output of tools/bootstrap/regenerate_linux_io.py")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-open-acquisition-") as directory:
        exercise(args.server.resolve(strict=True), args.linux_io.resolve(strict=True), Path(directory))

"""Run with RUSTC=rustc python3 tools/bootstrap/host-boundary/check_exact_file_read.py.

Compares the counted C probe against the actual v24 read function, extracted
verbatim and compiled with a small process wrapper. Both run at O0 and O3.
"""

import ctypes
import errno
from hashlib import sha256
import os
from pathlib import Path
import signal
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DECLARATION = ROOT / "draft/build/server/tests/fixtures/bootstrap_rust_compiller/package.json"
DECLARATION_SHA = "e081dcd1ddace7dfabef90974d03cfa1512ea42048178cbd24d2bad8c9cfde79"
SENTINEL = 0xA5

RUST_WRAPPER = """
use std::io::{Read, Write};
use std::os::unix::{ffi::OsStringExt, fs::OpenOptionsExt};
use std::path::Path;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut path = args.next().unwrap().into_vec();
    let expected = args.next().unwrap().to_str().unwrap().parse().unwrap();
    if args.next().is_some() {
        path.push(0);
    }
    let path = std::ffi::OsString::from_vec(path);
    match read(Path::new(&path), expected) {
        Some(bytes) => std::io::stdout().write_all(&bytes).unwrap(),
        None => std::process::exit(1),
    }
}
"""


def build(work, level):
    library = work / f"exact-file-O{level}.so"
    subprocess.run([
        "cc", "-std=c11", "-D_POSIX_C_SOURCE=200809L", "-Wall", "-Wextra", "-Werror",
        f"-O{level}", "-shared", "-fPIC", HERE / "exact_file_read_probe.c", "-o", library,
    ], check=True, timeout=30)
    read = ctypes.CDLL(str(library), use_errno=True).llmlang_bootstrap_read_exact_file
    read.argtypes = [ctypes.c_char_p, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_uint64]
    read.restype = ctypes.c_int64

    transport = (HERE.parent / "v24_own_directory_io.rs").read_text()
    start = transport.index("    fn read(path: &Path, len: usize)")
    stop = transport.index("    fn push_frame(", start)
    source = work / "reference.rs"
    source.write_text(transport[start:stop] + RUST_WRAPPER)
    reference = work / f"reference-O{level}"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        str(source), "-o", reference,
    ], check=True, timeout=30)
    return read, reference


def check_case(read, reference, label, path, length, expected, payload=b""):
    scratch = (ctypes.c_ubyte * (length + 2))(*([SENTINEL] * (length + 2)))
    path = os.fsencode(path)
    # Check release before process exit, including refusals after open.
    # The alarm bounds a FIFO open regression in the C implementation.
    before = set(os.listdir("/proc/self/fd"))
    ctypes.set_errno(errno.EDOM)
    signal.alarm(5)
    try:
        result = read(path, len(path), ctypes.byref(scratch, 1), length)
    finally:
        signal.alarm(0)
    assert ctypes.get_errno() == errno.EDOM, label
    assert set(os.listdir("/proc/self/fd")) == before, label
    assert result == expected, (label, result, expected)
    assert scratch[0] == scratch[-1] == SENTINEL, label
    observed = bytes(scratch[1:1 + result]) if result >= 0 else b""
    assert observed == payload, label

    # exec argv cannot carry NUL, so the wrapper appends the same NUL byte.
    args = [reference, path, str(length)]
    if path.endswith(b"\0"):
        args[1] = path[:-1]
        args.append("--append-nul")
    child = subprocess.run(args, capture_output=True, timeout=5)
    expected_status = int(expected < 0)
    assert (child.returncode, child.stdout, child.stderr) == (expected_status, payload, b""), (
        label, child,
    )


def main():
    declaration = DECLARATION.read_bytes()
    assert sha256(declaration).hexdigest() == DECLARATION_SHA
    length = len(declaration)
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        byte_path = os.fsencode(work) + b"/row-\xff"
        with open(byte_path, "wb") as row:
            row.write(declaration)
        (work / "prefix").symlink_to(work, target_is_directory=True)
        (work / "final").symlink_to(DECLARATION)
        (work / "empty").touch()
        os.mkfifo(work / "fifo")
        cases = (
            ("package declaration", DECLARATION, length, length, declaration),
            ("non-UTF-8 pathname", byte_path, length, length, declaration),
            ("nonfinal symlink", work / "prefix/empty", 0, 0),
            ("zero-length exact", work / "empty", 0, 0),
            ("short read", DECLARATION, length + 1, -errno.EMSGSIZE),
            ("extra byte", DECLARATION, length - 1, -errno.EMSGSIZE),
            ("missing", work / "missing", length, -errno.ENOENT),
            ("directory", work, length, -errno.EINVAL),
            ("FIFO with no writer", work / "fifo", length, -errno.EINVAL),
            ("character device", "/dev/null", length, -errno.EINVAL),
            ("final symlink", work / "final", length, -errno.ELOOP),
            ("read error at unmapped offset zero", "/proc/self/mem", 1, -errno.EIO),
            ("NUL in counted path", byte_path + b"\0", length, -errno.EINVAL),
        )

        for level in (0, 3):
            read, reference = build(work, level)
            for case in cases:
                check_case(read, reference, *case)
            print(f"O{level}: {length} declaration bytes preserved; {len(cases)} cases matched v24; "
                  "caller bounds, errno and descriptor release checked")


if __name__ == "__main__":
    main()

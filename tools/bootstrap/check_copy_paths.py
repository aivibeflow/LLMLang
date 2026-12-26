"""Check bounded echo and copy fragments against the actual wave 10 Linux providers."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import fcntl
import os
import json
from pathlib import Path
import subprocess
import sys

from check_syscall_examples import (
    BASE, DRAFT, PROVIDERS, ROOT, VERSIONS, blocked, group, io, package_tables, selected_operands, session,
)
from active_linux_open_acquisition_e2e import compile_rust

COPY = "0005-syscall-copy"
ROLES = ("stdlib.cstring_from_bytes", "syscalls.openat", "syscalls.close", "syscalls.read", "syscalls.write")


def loop_sources():
    """Private Rust comparison only. Reuse both actual fragments up to their exit."""
    sources = []
    for name, signature, end, result in (
        ("0004-syscall-echo", "echo()", "let diagnostic =", "error"),
        (COPY, "copy(input: i64, output: i64)", "let output_closed =", "result"),
    ):
        row, = json.loads((DRAFT / "examples" / name / "functions.json").read_bytes())
        text = row["canonicalBody"]
        fragment = text[text.index("let mut buffer ="):text.index(end)]
        assert fragment.count("slice::len(buffer)") == 1
        fragment = fragment.replace("slice::len(buffer)", "buffer.len()")
        fragment = fragment.replace("Usize", "usize").replace("U32", "u32")
        sources.append(f"fn {signature} -> i64 {{ {fragment} {result} }}")
    return "\n".join(sources)


def echo_cases(folder, exe):
    # A regular input supplies the whole 8192-byte read. A single nonblocking
    # pipe page accepts exactly 4096, then refuses the suffix with EAGAIN.
    payload = bytes(range(256)) * 97 + b"tail"
    path = folder / "bytes"
    path.write_bytes(payload)
    def run(source, sink, expected):
        return subprocess.run([exe, str(expected)], cwd=folder, stdin=source,
                              stdout=sink, check=True, timeout=10).stdout
    with path.open("rb") as src:
        assert run(src, subprocess.PIPE, 0) == payload
        assert run(src, subprocess.PIPE, 0) == b""
        src.seek(0)
        with open("/dev/full", "wb") as full:
            run(src, full, -28)
        src.seek(0)
        r, w = os.pipe()
        with os.fdopen(r, "rb") as reader, os.fdopen(w, "wb") as writer:
            assert fcntl.fcntl(writer, fcntl.F_SETPIPE_SZ, 4096) == 4096
            os.set_blocking(w, False)
            run(src, writer, -11)
            writer.close()
            assert reader.read() == payload[:4096]
    with path.open("ab") as write_only:
        assert run(write_only, subprocess.PIPE, -9) == b""


def witness(folder, level, libs):
    folder.mkdir(parents=True)
    # Both rlibs have the same crate name. Borrow each CString only for
    # the dynamic duration of openat, with no pointer stored by the shim.
    syscalls = libs["syscalls"]["exports"]
    bridge = folder / "providers.rs"
    bridge.write_text(f"""
use llmlang_native::{{{syscalls['syscalls.openat']} as openat, {syscalls['syscalls.close']} as close}};
use std::ffi::{{c_char, CStr}};

#[no_mangle]
pub unsafe extern "C" fn exact_open(path: *const c_char, output: bool) -> i64 {{
    let path = unsafe {{ CStr::from_ptr(path) }};
    let (flags, mode) = if output {{ (1 | 0o100 | 0o200 | 0o2000000, 0o600) }}
                        else {{ (0o2000000, 0) }};
    openat(-100, path, flags, mode).unwrap()
}}

#[no_mangle]
pub extern "C" fn exact_close(fd: u32) -> i64 {{ close(fd).unwrap() }}

#[no_mangle]
pub unsafe extern "C" fn exact_read(fd: u32, dst: *mut u8, n: usize) -> i64 {{
    llmlang_native::{syscalls['syscalls.read']}(fd, std::slice::from_raw_parts_mut(dst, n), n as u64).unwrap()
}}

#[no_mangle]
pub unsafe extern "C" fn exact_write(fd: u32, src: *const u8, n: usize) -> i64 {{
    llmlang_native::{syscalls['syscalls.write']}(fd, std::slice::from_raw_parts(src, n), n as u64).unwrap()
}}
""")
    compile_rust(folder, level, bridge, folder / "libproviders.so", "--crate-type", "cdylib",
                 "--extern", "llmlang_native=" + libs["syscalls"]["artifact"])
    converter = libs["stdlib"]["exports"][ROLES[0]]
    source = folder / "driver.rs"
    source.write_text(f"use llmlang_native::{converter} as selected_convert;\n"
                      + Path(__file__).with_name("copy_paths_witness.rs").read_text() + loop_sources())
    exe = folder / "driver"
    compile_rust(folder, level, source, exe, "--extern", "llmlang_native=" + libs["stdlib"]["artifact"],
                 "-L", "native=" + str(folder), "-l", "dylib=providers", "-C", f"link-arg=-Wl,-rpath,{folder}")
    subprocess.run([exe], cwd=folder, timeout=20, check=True)
    echo_cases(folder, exe)
    return dict(
        status="unchecked", driver_sha256=sha256(source.read_bytes()).hexdigest(),
        bridge_sha256=sha256(bridge.read_bytes()).hexdigest(),
        acquisition=["arity", "first-nul", "second-nul", "missing", "exists", "success", "simulated-error"],
        echo=["multi-read", "empty", "ENOSPC", "4096-then-EAGAIN", "EBADF"],
        copy=["multi-read", "EISDIR"],
        copy_injected=["EINTR-and-capped-write", "zero", "write-and-close-errors", "both-close-errors", "input-close-error"],
    )


def replay(server, work, graph, store):
    evidence = {}
    with session(server, work / store, store, request_timeout=1200) as c:
        group.restore(c, graph)
        tables = {k: package_tables(c, k) for k in graph}
        selected_operands(c, tables)
        matrix = blocked(c, tables, mutations=True)
        evidence["transfers"] = {k: v["transfer"] for k, v in matrix.items() if "transfer" in v}
        assert len(evidence["transfers"]) == 2
        edges = matrix[COPY]["edges"]
        prior = json.loads((DRAFT / "reports/implementation-080-entry-matrix.json").read_bytes())[COPY]
        for role in ROLES:
            assert edges[role] == prior["edges"][role]
            assert edges[role]["public"] == edges[role]["provided"]
        evidence["edges"] = {role: edges[role] for role in ROLES}
        for level in (0, 3):
            libs = {name: io.build(c, graph[name], bool(level)) for name in ("syscalls", "stdlib")}
            for role in ROLES:
                name = role.split(".")[0]
                built = libs[name]
                assert built["verification_status"] == "unchecked"
                row = edges[role]
                assert dict(package_name=name, interface_hash=row["interface"],
                            impl_hash=row["selected"]) in built["build_inputs"]["bindings"]
            observations = witness(work / f"{store}-O{level}", level, libs)
            evidence.setdefault("native", {})[str(level)] = observations
            evidence[str(level)] = {k: v["build_inputs"] for k, v in libs.items()}
            print(store, level, "seven acquisition, five echo and seven copy cases passed", flush=True)
    return evidence


def main(server, work):
    work.mkdir(parents=True)
    graph = {}
    for name in (*group.raw.BASE, "stdlib", *VERSIONS):
        if name in VERSIONS:
            pub = dict(package_name=name, version_hash=VERSIONS[name], imports={}, package_path=ROOT / name)
        else:
            pub = dict(group.selected(name), package_path=(PROVIDERS if name == "stdlib" else BASE) / name)
        graph[name] = dict(pub, package_path=io.clean_git_package(work / "git" / name, pub))
    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(replay, server, work, graph, s) for s in ("file", "sqlite")]
        file, sqlite = [job.result() for job in jobs]
    assert file == sqlite
    assert file["native"]["0"] == file["native"]["3"]
    data = json.dumps(file, sort_keys=True, indent=2).encode()
    (work / "acquisition.json").write_bytes(data)
    print(sha256(data).hexdigest())


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())

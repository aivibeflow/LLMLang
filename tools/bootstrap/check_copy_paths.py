"""Bind the two-path acquisition witness to the actual wave 10 Linux providers."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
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
""")
    compile_rust(folder, level, bridge, folder / "libproviders.so", "--crate-type", "cdylib",
                 "--extern", "llmlang_native=" + libs["syscalls"]["artifact"])
    converter = libs["stdlib"]["exports"][ROLES[0]]
    source = folder / "driver.rs"
    source.write_text(f"use llmlang_native::{converter} as selected_convert;\n"
                      + Path(__file__).with_name("copy_paths_witness.rs").read_text())
    exe = folder / "driver"
    compile_rust(folder, level, source, exe, "--extern", "llmlang_native=" + libs["stdlib"]["artifact"],
                 "-L", "native=" + str(folder), "-l", "dylib=providers", "-C", f"link-arg=-Wl,-rpath,{folder}")
    subprocess.run([exe], cwd=folder, timeout=20, check=True)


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
            witness(work / f"{store}-O{level}", level, libs)
            evidence[str(level)] = {k: v["build_inputs"] for k, v in libs.items()}
            print(store, level, "seven acquisition and cleanup cases passed", flush=True)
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
    data = json.dumps(file, sort_keys=True, indent=2).encode()
    (work / "acquisition.json").write_bytes(data)
    print(sha256(data).hexdigest())


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())

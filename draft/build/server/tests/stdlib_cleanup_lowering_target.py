"""Check one native early return against the single-owner cleanup model.

This checks compiled operation identity and the release helper's state
transition. The verifier still needs a model of implicit native drops.
"""

import json
import os
from pathlib import Path
import re
import subprocess

from libc_fixtures import export, publish_package
from mcp_e2e import DRAFT, local
from run_timing import step


def linux_provider(package, version, name):
    def rows(table):
        return json.loads((package / f"{table}.json").read_text())

    interface, = (row["interfaceHash"] for row in rows("interfaces") if row["name"] == name)
    version_hash, = (row["versionHash"] for row in rows("versions") if row["version"] == version)
    implementation, = (row["implHash"] for row in rows("bindings")
                       if row["interfaceHash"] == interface and row["versionHash"] == version_hash
                       and (row["arch"], row["os"]) == ("x86_64", "linux"))
    return implementation


def mir_function(mir, name_pattern):
    body, = re.findall(rf"^fn {name_pattern}\([^\n]*\) -> [^\n]* \{{\n(.*?)^\}}", mir, re.M | re.S)
    return body


def check_lowered_cleanup(source, mir, record, dispose, close):
    # The return markers belong only to this fixture. Check the complete
    # straight-line suffix from each marker to the actual MIR return.
    main = mir_function(mir, "llmlang_main")
    blocks = {label: block.strip() for label, block in
              re.findall(r"^    (bb\d+): \{\n(.*?)^    \}", main, re.M | re.S)}
    acquire_failed, = (block for block in blocks.values() if "_0 = const 36_i32;" in block)
    failure_return = re.fullmatch(r"_0 = const 36_i32;\s+goto -> (bb\d+);", acquire_failed)
    assert failure_return and blocks[failure_return[1]] == "return;", acquire_failed

    early_exit, = (block for block in blocks.values() if "_0 = const 37_i32;" in block)
    cleanup_edge = re.fullmatch(r"_0 = const 37_i32;\s+goto -> (bb\d+);", early_exit)
    assert cleanup_edge, early_exit
    drop_block = blocks[cleanup_edge[1]]
    drop = re.fullmatch(r"drop\((_\d+)\) -> \[return: (bb\d+), unwind unreachable\];", drop_block)
    assert drop and blocks[drop[2]] == "return;", drop_block
    assert re.search(rf"let mut {drop[1]}: [\w:]*Record_{record};", main), drop[1]

    resource = rf"llmlang_resource_{record}::<impl[^\n]*>"
    destructor = mir_function(mir, resource + "::drop")
    assert destructor.count(f"::llmlang_source_{dispose}(copy _1)") == 1, destructor
    dispose_name = rf"\w+::llmlang_source_{dispose}"
    provider = mir_function(mir, dispose_name)
    assert provider.count(f"Record_{record}::__llmlang_resource_release::<") == 1, provider
    closure = mir_function(mir, dispose_name + r"::\{closure#0\}")
    assert closure.count(f"llmlang_syscall_close__{close}(") == 1, closure

    # The one generated release helper realizes the abstract transition:
    # take the descriptor and empty the field, skip empty, otherwise call once.
    compact = "".join(source.split())
    release = ("fn__llmlang_resource_release(&mutself,release:implFnOnce(i32)->isize,)->i64"
               "{letacquired=core::mem::replace(&mutself.fd,-1);"
               "ifacquired==-1{return0;}release(acquired)asi64}")
    assert compact.count("fn__llmlang_resource_release(") == 1
    assert release in compact, "generated resource release must empty the descriptor before calling close"


def check_stdio_cleanup_lowering(client, stdlib_version, syscalls_version):
    stdlib = DRAFT / "packages" / "stdlib"
    structures = json.loads((stdlib / "structures.json").read_text())
    record, = (row for row in structures if row["canonicalDeclaration"]["name"] == "stdlib.File")
    declaration = record["canonicalDeclaration"]
    assert declaration["resource"] == {"field": "fd", "profile": "linux_file_descriptor"}, declaration
    dispose = linux_provider(stdlib, stdlib_version, f"stdlib.File.{declaration['cleanup']}")
    close = linux_provider(DRAFT / "packages" / "syscalls", syscalls_version, "syscalls.close")
    snapshot = publish_package(client.call, "stdio_cleanup_lowering", {"stdlib": {"version": stdlib_version}}, [
        *export("main", "() -> ExitStatus", """{
            let mut file = match stdlib::io::stdin() {
                Ok(file) => file,
                Err(_) => return 36,
            };
            match stdlib::io::seek(&mut file, constant::stdlib::SeekFrom::Current(0i64)) {
                Err(constant::stdlib::IoError::Unsupported) => return 37,
                _ => return 38,
            }
        }"""),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])
    captured_source = Path(os.environ["LLMLANG_CAPTURE"])
    captured_source.unlink(missing_ok=True)
    client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "optimize": False,
    })
    mir = captured_source.with_name("stdio-cleanup.mir")
    with step("compiler", "stdio cleanup early-return MIR"):
        subprocess.run([
            os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--emit=mir", "-C", "panic=abort",
            "-A", "warnings", "--crate-name", "stdio_cleanup", captured_source, "-o", mir,
        ], check=True, timeout=30)
    check_lowered_cleanup(captured_source.read_text(), mir.read_text(), record["structImplHash"], dispose, close)

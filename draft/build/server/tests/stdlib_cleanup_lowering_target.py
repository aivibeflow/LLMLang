"""Check one native early return against the single-owner cleanup model.

Check the selected disposal and release in generated code, including
the direct-acquisition form and its ordinary imported-package caller.
"""

import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from associated_operations_target import version
from libc_fixtures import export, publish_package
from mcp_e2e import DRAFT, apply_request, local, scope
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

    check_release_lowering(source, mir, record, dispose, close)


def check_release_lowering(source, mir, record, dispose, close):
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


def linux_file_binding(stdlib):
    bindings = json.loads((stdlib / "structure_bindings.json").read_text())
    record, = (row["structImplHash"] for row in bindings
               if row["name"] == "stdlib.File" and (row["arch"], row["os"]) == ("x86_64", "linux"))
    return record


def check_stdio_cleanup_lowering(client, stdlib_version, syscalls_version):
    stdlib = DRAFT / "packages" / "stdlib"
    structures = json.loads((stdlib / "structures.json").read_text())
    selected = linux_file_binding(stdlib)
    record, = (row for row in structures if row["structImplHash"] == selected)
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


def check_direct_cleanup_lowering(client, stdlib_version, syscalls_version):
    stdlib = DRAFT / "packages" / "stdlib"
    metadata = json.loads((stdlib / "package.json").read_text())
    assert metadata["selection"]["version"] == stdlib_version
    record = linux_file_binding(stdlib)
    syscalls = DRAFT / "packages" / "syscalls"
    acquire = linux_provider(syscalls, syscalls_version, "syscalls.fcntl")
    close = linux_provider(syscalls, syscalls_version, "syscalls.close")
    dispose = linux_provider(stdlib, stdlib_version, "stdlib.File.dispose")
    workspace = client.call("open_workspace", {"snapshot_id": metadata["snapshot_id"]})
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "direct-cleanup-exit", [
            version(f"{stdlib_version}-direct-cleanup-test", stdlib_version),
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "probe", "signature": "safe () -> I32",
             "arch": "x86_64", "os": "linux", "provided_contract": local("plain"),
             "canonical_body": """{
                match resource::acquire(
                    record::stdlib::File { access: constant::stdlib::FileAccess::ReadOnly },
                    unsafe { syscalls::fcntl(0u32, 1030u32, 3u64) },
                ) {
                    Ok(file) => return 37i32,
                    Err(_) => return 36i32,
                }
             }"""},
            {"op": "put_interface", "id": "probe_api", "name": "stdlib.cleanup_edge_probe",
             "public_contract": local("plain")},
            {"op": "bind", "interface": local("probe_api"), "implementation": local("probe"),
             "expected_implementation": None, "arch": "x86_64", "os": "linux"},
        ],
    ))
    snapshot = client.call("commit_workspace", scope(edited))
    restored = client.call("import_package", {"path": snapshot["package_path"]})
    assert restored["snapshot_id"] == snapshot["snapshot_id"], restored
    assert linux_provider(Path(snapshot["package_path"]), restored["version"], "stdlib.File.dispose") == dispose
    consumer = publish_package(client.call, "direct_cleanup_caller", {
        "stdlib": {"version": restored["version"]}, "syscalls": {"version": syscalls_version},
    }, [
        *export("main", "(args: LaunchArgs) -> ExitStatus", """{
            if slice::len(args) != 0usize {
                let result = unsafe { syscalls::close(0u32) };
                if result as I64 != 0i64 { return 40; }
                return stdlib::cleanup_edge_probe();
            }
            let fd = unsafe { syscalls::fcntl(0u32, 1030u32, 3u64) } as I64;
            if fd < 3i64 { return 41; }
            let result = unsafe { syscalls::close(fd as U32) };
            if result as I64 != 0i64 { return 42; }
            let status = stdlib::cleanup_edge_probe();
            let flags = unsafe { syscalls::fcntl(fd as U32, 1u32, 0u64) };
            if flags as I64 != -9i64 { return 43; }
            status
        }"""),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])
    captured = Path(os.environ["LLMLANG_CAPTURE"])
    captured.unlink(missing_ok=True)
    built = client.call("build_package", {
        "snapshot_id": consumer["snapshot_id"], "target": "linux-x86_64", "optimize": False,
    })
    for args, status in (([], 37), (["closed-stdin"], 36)):
        result = subprocess.run([built["artifact"], *args], stdin=subprocess.DEVNULL,
                                capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (status, b"", b""), result

    source = captured.read_text()
    probe = edited["identities"]["probe"]
    compact = "".join(source.split())
    success_and_failure = ("Ok(file)=>{let__llmlang_exit_result=37i32;"
                           "::core::mem::drop(file);return__llmlang_exit_result;},Err(_)=>return36i32,")
    assert compact.count(success_and_failure) == 1, "bounded exit did not emit one explicit success drop"
    with TemporaryDirectory(prefix="stdlib-direct-cleanup-") as directory:
        mir = Path(directory) / "probe.mir"
        with step("compiler", "direct acquisition cleanup MIR"):
            subprocess.run([
                os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--emit=mir", "-C", "panic=abort",
                "-A", "warnings", "--crate-name", "direct_cleanup", captured, "-o", mir,
            ], check=True, timeout=30)
        compiled = mir.read_text()
    lowered_main = mir_function(compiled, "llmlang_main")
    assert lowered_main.count(f"llmlang_source_{probe}()") == 2, lowered_main
    lowered_probe = mir_function(compiled, f"llmlang_source_{probe}")
    assert lowered_probe.count(f"llmlang_syscall_fcntl__{acquire}(") == 1, lowered_probe
    assert lowered_probe.count(f"std::mem::drop::<Record_{record}>(") == 1, lowered_probe
    assert "drop(_" not in lowered_probe, lowered_probe
    check_release_lowering(source, compiled, record, dispose, close)

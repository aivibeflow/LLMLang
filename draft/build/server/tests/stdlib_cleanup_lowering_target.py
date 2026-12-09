"""Check one native early return against the single-owner cleanup model.

Check the selected disposal and release in generated code, including
the direct-acquisition form and its ordinary imported-package caller.
"""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from associated_operations_target import version
from libc_fixtures import export, publish_package
from mcp_e2e import DRAFT, apply_request, local, scope, server, shutdown_suite_daemons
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


def publish_direct_cleanup_provider(client, original):
    workspace = client.call("open_workspace", {"snapshot_id": original["snapshot_id"]})
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "direct-cleanup-exit", [
            version(f"{original['version']}-direct-cleanup-test", original["version"]),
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
    return client.call("commit_workspace", scope(edited)), edited["identities"]["probe"]


def check_direct_cleanup_lowering(client, stdlib_version, syscalls_version):
    stdlib = DRAFT / "packages" / "stdlib"
    metadata = json.loads((stdlib / "package.json").read_text())
    assert metadata["selection"]["version"] == stdlib_version
    structures = json.loads((stdlib / "structures.json").read_text())
    record, = (row["structImplHash"] for row in structures
               if row["canonicalDeclaration"]["name"] == "stdlib.File")
    syscalls = DRAFT / "packages" / "syscalls"
    acquire = linux_provider(syscalls, syscalls_version, "syscalls.fcntl")
    close = linux_provider(syscalls, syscalls_version, "syscalls.close")
    dispose = linux_provider(stdlib, stdlib_version, "stdlib.File.dispose")
    snapshot, probe = publish_direct_cleanup_provider(client, {
        "snapshot_id": metadata["snapshot_id"], "version": stdlib_version,
    })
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


def check_cleanup_proof_publication(executable, root):
    """Locate the cleanup obligation before a proof-bearing caller can be built."""
    packages = DRAFT / "packages"
    with server(executable, root / "provider") as author:
        dependencies = {
            name: author.call("import_package", {"path": str(packages / name)})["snapshot_id"]
            for name in ("builtin", "syscalls")
        }
        stdlib = author.call("import_package", {"path": str(packages / "stdlib")})
        provider, probe = publish_direct_cleanup_provider(author, stdlib)

    provider_path = Path(provider["package_path"])
    assert linux_provider(provider_path, provider["version"], "stdlib.cleanup_edge_probe") == probe
    records = json.loads((provider_path / "structures.json").read_text())
    record, = (row["structImplHash"] for row in records
               if row["canonicalDeclaration"]["name"] == "stdlib.File")

    with server(executable, root / "consumer") as consumer:
        for name, snapshot in dependencies.items():
            loaded = consumer.call("import_package", {"path": str(packages / name)})
            assert loaded["snapshot_id"] == snapshot, loaded
        imported = consumer.call("import_package", {"path": str(provider_path)})
        assert imported["snapshot_id"] == provider["snapshot_id"], imported

        for label, rules in (
            ("plain", []),
            ("requires_cleanup", [{"kind": "ensures", "predicate": "result >= 0"}]),
        ):
            workspace = consumer.call("create_package", {
                "name": "cleanup_proof_consumer", "language_version": "2.5.8.1.1",
            })
            entry = export("main", "() -> ExitStatus", "{ stdlib::cleanup_edge_probe() }")
            edited = consumer.call("apply_change_set", apply_request(
                workspace["workspace_id"], workspace["revision"], label, [
                    version(label),
                    {"op": "pin_dependency", "name": "stdlib", "version": imported["version"],
                     "expected_version": None},
                    {"op": "put_contract", "id": "plain", "rules": rules},
                    *entry,
                    {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
                ],
            ))
            verification = consumer.call("verify_workspace", scope(edited))["report"]
            if not rules:
                assert verification["ok"], verification
                committed = consumer.call("commit_workspace", scope(edited))
                built = consumer.call("build_package", {
                    "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
                })
                assert built["snapshot_id"] == committed["snapshot_id"], built
                continue

            # Ordinary publication uses target-independent verification. The
            # native filter has no emitted proof at this stage, and the build
            # API accepts only committed snapshots. This is an authoring refusal.
            unsupported = {
                "kind": "structure_cleanup",
                "implementation_hash": probe,
                "struct_impl_hash": record,
                "reason": "the verifier cannot model implicit structure cleanup",
            }
            report = verification["report"]
            assert not verification["ok"] and report["status"] == "UNSUPPORTED", verification
            assert unsupported in report["unsupported"], report["unsupported"]
            refused = consumer.call("commit_workspace", scope(edited), succeeds=False)
            assert refused["code"] == "VerificationFailed", refused["message"]
            assert unsupported in refused["verification"]["report"]["report"]["unsupported"], refused["message"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Check the stdlib cleanup proof publication boundary")
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="stdlib-cleanup-proof-") as directory:
        try:
            check_cleanup_proof_publication(args.server.resolve(), Path(directory))
        finally:
            shutdown_suite_daemons()
    print("Scoped cleanup authoring boundary passed")

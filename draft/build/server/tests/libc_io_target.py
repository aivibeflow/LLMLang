"""Check the first libc slice in hosted ELF and independent Linux startup."""

from pathlib import Path
import json
import os
import re
from shutil import copyfile
import subprocess

from mcp_e2e import apply_request, local, scope, server
from run_timing import step
from libc_fixtures import EDITION, ERRNO, export, load_libc, publish_package
from pthread_target import check_pthreads, run_posix_cancellation_control


READ = "(fd: I32, buffer: CMutPtr<U8>, count: U64) -> I64"


def check_libc_io(executable, root):
    # Import the committed snapshots again in the shared suite catalog.
    with server(executable, root) as client:
        packages = load_libc(client.call, key="libc-io")
        independent = author_independent(client, packages)
        task_local = author_task_local_errno(client, packages)
        observer = author_shared_observer(client, packages["libc"])
        reject_forged_primitives(client, packages["builtin"])
        renamed, erased = check_export_table(client, packages["libc"])
        for snapshot in (*packages.values(), independent, observer, task_local, renamed, erased):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]
        independent_text = []
        for optimize in (False, True):
            hosted = client.call("build_package", {
                "snapshot_id": packages["libc"]["snapshot_id"], "target": "linux-x86_64",
                "artifact_kind": "c_shared", "optimize": optimize,
            })
            run_hosted(root, hosted, optimize)
            for operation in ("seek", "openat", "truncate", "dup", "fchmod", "pread", "pwrite", "pipe2", "fsync"):
                run_file_fixture(root, hosted, optimize, operation)
            run_interrupted_io(root, hosted, optimize)
            run_posix_cancellation_control(root, hosted, optimize)
            run_file_fixture(root, hosted, optimize, "pthread_null_result")
            run_atomic_pipe_write(root, hosted, optimize)
            level = "O3" if optimize else "O0"
            run_late_loaded_tls(root, hosted, level)
            with step("scenario", f"build independent libc {level}"):
                output = client.call("build_package", {
                    "snapshot_id": independent["snapshot_id"],
                    "target": "linux-x86_64", "optimize": optimize,
                    "runtime_profile": "independent",
                })
            with step("process", f"run independent libc {level}"):
                run_independent(output)
            independent_text.append(subprocess.check_output(
                ["readelf", "--hex-dump=.text", output["artifact"]], text=True,
            ))
            tasks = client.call("build_package", {
                "snapshot_id": task_local["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            subprocess.run([tasks["artifact"]], check=True, timeout=10)
            shared = client.call("build_package", {
                "snapshot_id": observer["snapshot_id"], "target": "linux-x86_64",
                "artifact_kind": "c_shared", "optimize": optimize,
            })
            run_shared_observer(root, shared)
            check_export_artifacts(root, client, hosted, renamed, erased, optimize)
        assert independent_text[0] != independent_text[1], "the independent optimization flag did not affect code"
    check_pthreads(executable, root, packages)


def run_file_fixture(root, output, optimize, operation):
    source = Path(__file__).with_name("fixtures") / f"libc_{operation}.c"
    level = "O3" if optimize else "O0"
    binary = root / f"libc_{operation}_{level}"
    feature_macro = "-D_GNU_SOURCE" if operation in ("dup", "pipe2") else "-D_POSIX_C_SOURCE=200809L"
    with step("compiler", f"cc-libc-{operation}-{level}"):
        subprocess.run([
            "cc", "-std=c17", feature_macro, "-Wall", "-Wextra", "-Werror",
            f"-{level}", "-include", output["header"], source, output["artifact"], "-o", binary,
        ], check=True, timeout=30)
    with step("command", f"run-libc-{operation}-{level}"):
        subprocess.run([binary], cwd=root, check=True, timeout=10)


def run_late_loaded_tls(root, output, level):
    source = Path(__file__).with_name("fixtures") / "libc_late_loaded_tls.c"
    binary = root / f"libc_late_loaded_tls_{level}"
    with step("compiler", f"cc-libc-late-loaded-tls-{level}"):
        subprocess.run([
            "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-{level}",
            "-pthread", source, "-ldl", "-o", binary,
        ], check=True, timeout=30)
    with step("command", f"run-libc-late-loaded-tls-{level}"):
        subprocess.run([
            binary, output["artifact"], output["runtime_provider"]["artifact"],
        ], check=True, timeout=10)


def run_interrupted_io(root, output, optimize):
    source = Path(__file__).with_name("fixtures") / "posix_interrupt_io.c"
    level = "O3" if optimize else "O0"
    binary = root / f"posix_interrupt_io_{level}"
    with step("compiler", f"cc-posix-interrupt-io-{level}"):
        subprocess.run([
            "cc", "-std=c17", "-D_GNU_SOURCE", "-Wall", "-Wextra", "-Werror",
            f"-{level}", "-include", output["header"],
            source, output["artifact"], "-o", binary,
        ], check=True, timeout=30)
    with step("command", f"run-posix-interrupt-io-{level}"):
        subprocess.run([binary], check=True, timeout=15)


def run_atomic_pipe_write(root, output, optimize):
    source = Path(__file__).with_name("fixtures") / "posix_atomic_pipe_write.c"
    level = "O3" if optimize else "O0"
    binary = root / f"posix_atomic_pipe_write_{level}"
    with step("compiler", f"cc-posix-atomic-pipe-write-{level}"):
        subprocess.run([
            "cc", "-std=c17", "-D_GNU_SOURCE", "-Wall", "-Wextra", "-Werror",
            f"-{level}", "-include", output["header"],
            source, output["artifact"], "-o", binary,
        ], check=True, timeout=30)
    with step("command", f"run-posix-atomic-pipe-write-{level}"):
        subprocess.run([binary], check=True, timeout=10)


def check_export_table(client, libc):
    from mcp_e2e import read_object

    directory = Path(libc["package_path"])
    assert json.loads((directory / "manifest.json").read_text())["profile"] == "llmlang.spg.tables.v15"
    initial = client.call("open_workspace", {"snapshot_id": libc["snapshot_id"]})
    interface = next(row["interface_hash"] for row in initial["exports"] if row["name"] == "errno_location")
    uri = f"llmlang://workspace/{initial['workspace_id']}/object"
    version, = json.loads((directory / "versions.json").read_text())
    version_hash = version["versionHash"]
    persisted_export, = [
        row for row in json.loads((directory / "exports.json").read_text())
        if (row["versionHash"], row["interfaceHash"]) == (version_hash, interface)
    ]
    assert persisted_export["declaration"] == {
        "abi": "linux-x86_64-sysv",
        "symbol": "llmlang_c_errno_location",
        "signature": {"result": {"type": "int_ptr"}},
    }, persisted_export
    declaration = read_object(client, f"{uri}/exports/{version_hash}:{interface}")
    original = read_object(client, f"{uri}/interfaces/{interface}")["row"]
    assert declaration["row"]["declaration"]["symbol"] == "llmlang_c_errno_location", declaration
    assert declaration["outgoing"] == [
        {"relation": "Version", "uri": f"{uri}/versions/{version_hash}"},
        {"relation": "Interface", "uri": f"{uri}/interfaces/{interface}"},
    ], declaration
    assert "c_export" not in original, original
    rename = {"op": "put_export", "interface": interface,
              "declaration": {**declaration["row"]["declaration"], "symbol": "llmlang_c_current_errno"}}
    bad = client.call("apply_change_set", apply_request(initial["workspace_id"], initial["revision"], "bad-c-alias", [
        {**rename, "declaration": {**rename["declaration"], "signature": {"parameters": [], "result": "int"}}},
    ]), succeeds=False)
    assert "C type int requires LLMLang I32" in bad["message"], bad
    edited = client.call("apply_change_set", apply_request(initial["workspace_id"], initial["revision"], "rename", [
        {"op": "set_version", "version": "rename-errno", "expected_version": initial["version"]},
        rename,
    ]))
    assert read_object(client, f"{uri}/interfaces/{interface}")["row"] == original
    renamed = client.call("commit_workspace", scope(edited))
    branch = client.call("open_workspace", {"snapshot_id": renamed["snapshot_id"]})
    edited = client.call("apply_change_set", apply_request(branch["workspace_id"], branch["revision"], "remove", [
        {"op": "set_version", "version": "remove-errno", "expected_version": "rename-errno"},
        {"op": "remove_export", "interface": interface},
    ]))
    erased = client.call("commit_workspace", scope(edited))
    return renamed, erased


def check_export_artifacts(root, client, original, renamed, erased, optimize):
    level = "O3" if optimize else "O0"
    outputs = []
    for package, removed_symbol in ((renamed, False), (erased, True)):
        output = client.call("build_package", {
            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
            "artifact_kind": "c_shared", "optimize": optimize,
        })
        symbols = set(output["exports"].values())
        assert "llmlang_c_errno_location" not in symbols, symbols
        assert ("llmlang_c_current_errno" not in symbols) == removed_symbol, symbols
        with step("command", f"inspect-export-symbols-{package['version']}-{level}"):
            dynamic_symbols = {line.split()[-1] for line in subprocess.check_output(
                ["nm", "-D", "--defined-only", output["artifact"]], text=True, timeout=30,
            ).splitlines() if line}
        assert "llmlang_c_errno_location" not in dynamic_symbols, dynamic_symbols
        assert ("llmlang_c_current_errno" not in dynamic_symbols) == removed_symbol, dynamic_symbols
        header = Path(output["header"]).read_text()
        assert "llmlang_c_errno_location(" not in header, header
        assert ("llmlang_c_current_errno(" not in header) == removed_symbol, header
        outputs.append(output)

    renamed_output, erased_output = outputs
    source = Path(__file__).with_name("fixtures") / "libc_export_rename.c"
    binary = root / f"libc_export_rename_{level}"
    with step("compiler", f"cc-libc-export-rename-{level}"):
        subprocess.run([
            "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-{level}",
            "-include", renamed_output["header"], source, renamed_output["artifact"],
            "-ldl", "-o", binary,
        ], check=True, timeout=30)
    with step("command", f"run-libc-export-rename-{level}"):
        subprocess.run([
            binary, original["artifact"], renamed_output["artifact"], erased_output["artifact"],
        ], check=True, timeout=10)

    run_relocated_libc(root, original, renamed_output, level)


def run_relocated_libc(root, original, renamed, level):
    source = Path(__file__).with_name("fixtures") / "libc_relocated_errno.c"
    binary = root / f"libc_relocated_errno_{level}"
    with step("compiler", f"cc-libc-relocated-errno-{level}"):
        subprocess.run([
            "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-{level}",
            source, "-ldl", "-o", binary,
        ], check=True, timeout=30)

    relocation = root / f"libc_relocated_{level}"
    relocation.mkdir()
    original_path = copyfile(original["artifact"], relocation / "original.so")
    renamed_path = copyfile(renamed["artifact"], relocation / "renamed.so")
    provider = original["runtime_provider"]
    soname = provider["soname"]
    assert renamed["runtime_provider"]["soname"] == soname
    provider_path = relocation / soname
    command = [binary, original_path, renamed_path, provider_path]

    # Exercise the artifact's own loader paths regardless of local overrides.
    env = {key: value for key, value in os.environ.items()
           if key not in {"LD_LIBRARY_PATH", "LD_PRELOAD", "LD_AUDIT"}}
    with step("command", f"run-libc-relocated-errno-without-provider-{level}"):
        missing = subprocess.run(command, env=env, capture_output=True, text=True, timeout=10)
        assert missing.returncode == 1 and f"{soname}:" in missing.stderr, missing
    copyfile(provider["artifact"], provider_path)
    with step("command", f"run-libc-relocated-errno-{level}"):
        subprocess.run(command, env=env, check=True, timeout=10)


def author_shared_observer(client, libc):
    return publish_package(client.call, "libc_observer", {"libc": libc}, [
        *export("errno_location", ERRNO, "{ unsafe { libc::errno_location() } }", c_symbol="llmlang_c_errno_location",
                c_signature={"parameters": [], "result": "int_ptr"}),
        *export("read", READ, "{ unsafe { libc::read(fd, buffer, count) } }", c_symbol="llmlang_c_read",
                c_signature={"parameters": ["int", "void_ptr", "size_t"], "result": "ssize_t"}),
        *export("observe", "(slot: CMutPtr<I32>, expected: I32) -> Bool", """{
            unsafe {
                let current = libc::errno_location();
                current == slot && *current == expected && libc::errno_get() == expected
            }
        }""", c_symbol="llmlang_c_observe"),
    ])


def author_task_local_errno(client, packages):
    return publish_package(client.call, "task_errno", {
        "builtin": packages["builtin"], "libc": packages["libc"],
    }, [
        *export("nested", "async (expected: I32) -> I64", """{
            if libc::errno_get() != expected { return -1i64; }
            builtin::task_yield().await;
            if libc::errno_get() != expected { return -2i64; }
            expected as I64
        }"""),
        *export("child", "async (value: I32) -> I64", """{
            if libc::errno_get() != 0i32 { return -3i64; }
            libc::errno_set(value);
            let nested = task_errno::nested(value).await;
            if libc::errno_get() != value { return -4i64; }
            nested
        }"""),
        *export("main", "() -> ExitStatus", """{
            let slot = unsafe { libc::errno_location() };
            libc::errno_set(87i32);
            if libc::errno_get() != 87i32 { return 1; }
            let result = builtin::task_run_pair_i64(task_errno::child(9i32), task_errno::child(11i32));
            match result {
                Some(pair) => { if pair.first != 9i64 || pair.second != 11i64 { return 2; } },
                None => return 3,
            }
            if libc::errno_get() != 87i32 { return 4; }
            if unsafe { libc::errno_location() != slot || *slot != 87i32 } { return 5; }
            0
        }"""),
    ])


def run_shared_observer(root, output):
    header = Path(output["header"])
    library = Path(output["artifact"])
    source = root / "libc_observer.c"
    source.write_text(f"""
#include <assert.h>
#include <errno.h>
#include "{header.name}"

int main(void) {{
    int *slot = llmlang_c_errno_location();
    LLMLANG_ERRNO = 17;
    assert(llmlang_c_observe(slot, 17));
    assert(llmlang_c_read(-1, NULL, 0) == -1);
    assert(llmlang_c_observe(slot, EBADF));
    assert(LLMLANG_ERRNO == EBADF);
}}
""")
    binary = root / "libc_observer"
    subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror",
                    "-I", header.parent, source, library, "-o", binary],
                   check=True, timeout=30)
    subprocess.run([binary], check=True, timeout=10)


def reject_forged_primitives(client, builtin):
    workspace = client.call("open_workspace", {"snapshot_id": builtin["snapshot_id"]})
    error = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "forge-errno-slot", [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "forged_errno_slot", "signature": "() -> CMutPtr<I32>",
             "canonical_body": "{ builtin__libc_thread_errno_slot(); builtin__libc_thread_errno_slot() }",
             "provided_contract": local("plain"),
             "arch": "x86_64", "os": "linux"},
        ]), succeeds=False)
    assert "requires its exact registered Linux x86-64 declaration" in error["message"], error


def author_independent(client, packages):
    workspace = client.call("create_package", {"name": "independent_libc", "language_version": EDITION})
    source = """{
        let mut buffer = [0u8; 4096];
        let first = &mut buffer[0] as CMutPtr<U8>;
        unsafe {
            let slot = libc::errno_location();
            if c_is_null(slot) || *slot != 0i32 || libc::errno_get() != 0i32 { return 11; }
            libc::errno_set(76i32);
            if syscalls::read(-1i32 as U32, first, 4u64 as Usize) as I64 != -9i64 { return 12; }
            if *slot != 76i32 || libc::errno_get() != 76i32 { return 13; }
            if libc::read(-1i32, first, 4u64) != -1i64 || *slot != 9i32 { return 14; }
            *slot = 45i32;
            let count = libc::read(0i32, first, 4096u64);
            if (count != 3i64 && count != 4096i64) || *slot != 45i32 { return 15; }
            let mut expected = [0u8; 4096];
            expected[0] = 97u8;
            expected[1] = 98u8;
            expected[2] = 99u8;
            if buffer != expected { return 38; }
            let first = &mut buffer[0] as CMutPtr<U8>;
            if libc::write(1i32, first as CConstPtr<U8>, 3u64) != 3i64 || *slot != 45i32 { return 16; }
            if libc::read(0i32, first, 4u64) != 0i64 || *slot != 45i32 { return 17; }
            if libc::errno_location() != slot { return 18; }
            if libc::close(1i32) != 0i32 || *slot != 45i32 { return 19; }
            if syscalls::close(1u32) as I64 != -9i64 || *slot != 45i32 { return 20; }
            if libc::close(1i32) != -1i32 || *slot != 9i32 { return 21; }
            *slot = 34i32;
            if syscalls::lseek(-1i32 as U32, 0i64, 1u32) as I64 != -9i64 || *slot != 34i32 { return 22; }
            if libc::lseek(-1i32, 0i64, 1i32) != -1i64 || *slot != 9i32 { return 23; }
            let path = b"llmlang-openat-probe\\0";
            let path_pointer = &path[0] as CConstPtr<U8>;
            *slot = 34i32;
            if syscalls::openat(-1i32, path_pointer as CConstPtr<U8>, 0i32, 0u16) as I64 != -9i64
                || *slot != 34i32 { return 24; }
            if libc::openat(-1i32, path_pointer, 0i32, 0u32) != -1i32 || *slot != 9i32 { return 25; }
            *slot = 34i32;
            if syscalls::ftruncate(-1i32 as U32, 0i64) as I64 != -9i64 || *slot != 34i32 { return 26; }
            if libc::ftruncate(-1i32, 0i64) != -1i32 || *slot != 9i32 { return 27; }
            let empty_path = b"\\0";
            let empty = &empty_path[0] as CConstPtr<U8>;
            *slot = 34i32;
            if syscalls::truncate(empty as CConstPtr<U8>, 0i64) as I64 != -2i64 || *slot != 34i32 { return 28; }
            if libc::truncate(empty, 0i64) != -1i32 || *slot != 2i32 { return 29; }
            *slot = 34i32;
            if syscalls::dup(-1i32 as U32) as I64 != -9i64 || *slot != 34i32 { return 30; }
            if libc::dup(-1i32) != -1i32 || *slot != 9i32 { return 31; }
            *slot = 34i32;
            if libc::dup(0i32) != 1i32 || *slot != 34i32 { return 32; }
            if libc::close(1i32) != 0i32 || *slot != 34i32 { return 33; }
            if syscalls::dup3(0u32, 0u32, 0i32) as I64 != -22i64 || *slot != 34i32 { return 34; }
            if libc::dup3(0i32, 0i32, 0i32) != -1i32 || *slot != 22i32 { return 35; }
            if libc::dup3(0i32, 1i32, 0i32) != 1i32 || *slot != 22i32 { return 36; }
            if libc::close(1i32) != 0i32 || *slot != 22i32 { return 37; }
            *slot = 34i32;
            if syscalls::fchmod(-1i32 as U32, 0u16) as I64 != -9i64 || *slot != 34i32 { return 39; }
            if libc::fchmod(-1i32, 0u32) != -1i32 || *slot != 9i32 { return 40; }
            *slot = 34i32;
            if syscalls::pread64(-1i32 as U32, first, 4u64 as Usize, 0i64) as I64 != -9i64
                || *slot != 34i32 { return 41; }
            if libc::pread(-1i32, first, 4u64, 0i64) != -1i64 || *slot != 9i32 { return 42; }
            *slot = 34i32;
            let source = first as CConstPtr<U8>;
            if syscalls::pwrite64(-1i32 as U32, source, 4u64 as Usize, 0i64) as I64 != -9i64
                || *slot != 34i32 { return 43; }
            if libc::pwrite(-1i32, source, 4u64, 0i64) != -1i64 || *slot != 9i32 { return 44; }
            let mut pipe = [-1i32, -2i32];
            let ends = &mut pipe[0] as CMutPtr<I32>;
            *slot = 34i32;
            if syscalls::pipe2(ends, -1i32) as I64 != -22i64 || *slot != 34i32 { return 45; }
            if libc::pipe2(ends, -1i32) != -1i32 || *slot != 22i32 { return 46; }
            if pipe[0] != -1i32 || pipe[1] != -2i32 { return 47; }
            *slot = 34i32;
            if syscalls::fsync(-1i32 as U32) as I64 != -9i64 || *slot != 34i32 { return 48; }
            if libc::fsync(-1i32) != -1i32 || *slot != 9i32 { return 49; }
        }
        0
    }"""
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "io", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *({"op": "pin_dependency", "name": name, "version": packages[name]["version"],
           "expected_version": None} for name in ("libc", "syscalls")),
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": source, "provided_contract": local("plain")},
        {"op": "put_interface", "id": "main_api", "name": "main", "public_contract": local("plain")},
        {"op": "bind", "interface": local("main_api"), "implementation": local("main"),
         "expected_implementation": None},
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]["report"]
    assumed = {row["primitive"]: row["primitive_contract"]
               for row in report["primitive_boundaries"] if row["status"] == "ASSUMED"}
    assert "builtin__syscall" in assumed, assumed
    syscall_numbers = {
        row["syscall_contract"]["entry"]["syscall"]: row["syscall_contract"]["entry"]["number"]
        for row in report["syscall_boundaries"] if row["status"] == "ASSUMED"
    }
    assert syscall_numbers == {
        "read": 0, "write": 1, "close": 3, "lseek": 8, "pread64": 17, "pwrite64": 18, "dup": 32,
        "fsync": 74, "truncate": 76, "ftruncate": 77, "fchmod": 91, "openat": 257, "dup3": 292, "pipe2": 293,
    }, syscall_numbers
    assert {"builtin__libc_task_errno_slot", "builtin__libc_thread_errno_slot"} <= assumed.keys(), assumed
    return client.call("commit_workspace", scope(edited))


def run_independent(output):
    artifact = Path(output["artifact"])
    segments = subprocess.check_output(["readelf", "--program-headers", "--wide", artifact], text=True)
    dynamic = subprocess.check_output(["readelf", "--dynamic", "--wide", artifact], text=True)
    assert "INTERP" not in segments and "DYNAMIC" not in segments, segments
    assert "(NEEDED)" not in dynamic and "runtime_provider" not in output, output
    for data, status, stdout in (
        (b"abc", 0, b"abc"),
        (b"abx", 38, b""),
        (b"abc" + bytes(4093), 0, b"abc"),
        (b"abc" + bytes(4092) + b"\xff", 38, b""),
    ):
        result = subprocess.run([artifact], input=data, capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (status, stdout, b""), result


def run_hosted(root, output, optimize):
    header = Path(output["header"])
    library = Path(output["artifact"])
    level = "O3" if optimize else "O0"
    parameter_names = {
        "read": ("fd", "buf", "count"),
        "pread": ("fd", "buf", "count", "offset"),
        "write": ("fd", "buf", "count"),
        "pwrite": ("fd", "buf", "count", "offset"),
        "close": ("fd",),
        "pipe2": ("pipefd", "flags"),
        "fsync": ("fd",),
        "errno_location": (),
        "lseek": ("fd", "offset", "whence"),
        "openat": ("dirfd", "path", "flags", "mode"),
        "ftruncate": ("fd", "length"),
        "fchmod": ("fd", "mode"),
        "truncate": ("path", "length"),
        "dup": ("oldfd",),
        "dup3": ("oldfd", "newfd", "flags"),
        "pthread_create": ("thread", "attr", "start_routine", "arg"),
        "pthread_join": ("thread", "retval"),
    }
    assert set(output["exports"].values()) == {f"llmlang_c_{name}" for name in parameter_names}
    prototypes = header.read_text()
    for name, expected in parameter_names.items():
        prototype = re.search(rf"\bllmlang_c_{name}\(([^()]*)\);", prototypes)
        assert prototype, name
        parameters = prototype[1]
        actual = () if parameters == "void" else tuple(
            parameter.split()[-1] for parameter in parameters.split(",")
        )
        assert actual == expected, (name, actual, expected)
    with step("command", f"inspect-hosted-libc-elf-{level}"):
        symbols = subprocess.check_output(["readelf", "--syms", "--wide", library], text=True, timeout=5)
        relocations = subprocess.check_output(["readelf", "--relocs", "--wide", library], text=True, timeout=5)
        for slot in ("task", "thread"):
            symbol = f"__llmlang_context_v1_{slot}_errno_slot"
            assert re.search(rf"\bFUNC\s+GLOBAL\s+DEFAULT\s+UND\s+{symbol}\b", symbols), symbols
            assert re.search(rf"\bR_X86_64_(?:GLOB_DAT|JUMP_SLOT)\b[^\n]*\b{symbol}\b", relocations), relocations
        provider = output["runtime_provider"]
        dynamic = subprocess.check_output(["readelf", "--dynamic", "--wide", library], text=True, timeout=5)
        assert re.findall(r"\(NEEDED\)[^\n]*\[([^]]+)\]", dynamic).count(provider["soname"]) == 1, dynamic
        assert "(TEXTREL)" not in dynamic
        provider_symbols = subprocess.check_output(["readelf", "--syms", "--wide", provider["artifact"]],
                                                   text=True, timeout=5)
        assert re.search(r"\bTLS\s+LOCAL\s+DEFAULT\s+\d+\s+\S*THREAD_ERRNO", provider_symbols), provider_symbols
    source = root / "libc_consumer.c"
    source.write_text(f"""
#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int *host_errno_address(void) {{ return &errno; }}
#define LLMLANG_USE_LIBC_ERRNO
#include "{header.name}"

static pthread_barrier_t rendezvous;
static uintptr_t peer_address;
static volatile sig_atomic_t delivered_signal;

static void record_signal(int signal) {{
    delivered_signal = signal;
}}

static void check_broken_pipe(void) {{
    int pipefd[2];
    assert(pipe(pipefd) == 0);
    assert(close(pipefd[0]) == 0);

    struct sigaction action = {{.sa_handler = record_signal}};
    struct sigaction previous;
    sigset_t old_mask;
    sigset_t signals;
    assert(sigemptyset(&action.sa_mask) == 0);
    assert(sigaction(SIGPIPE, &action, &previous) == 0);
    assert(sigemptyset(&signals) == 0);
    assert(sigaddset(&signals, SIGPIPE) == 0);
    assert(pthread_sigmask(SIG_UNBLOCK, &signals, &old_mask) == 0);

    errno = EINVAL;
    *host_errno_address() = EDOM;
    delivered_signal = 0;
    assert(llmlang_c_write(pipefd[1], "x", 1) == -1);
    assert(delivered_signal == SIGPIPE);
    assert(errno == EPIPE && *host_errno_address() == EDOM);

    errno = EINVAL;
    *host_errno_address() = EDOM;
    delivered_signal = 0;
    assert(write(pipefd[1], "x", 1) == -1);
    assert(delivered_signal == SIGPIPE);
    assert(errno == EINVAL && *host_errno_address() == EPIPE);

    assert(close(pipefd[1]) == 0);
    assert(pthread_sigmask(SIG_SETMASK, &old_mask, NULL) == 0);
    assert(sigaction(SIGPIPE, &previous, NULL) == 0);
}}

static void check_zero_pipe_io(ssize_t (*read_bytes)(int, void *, size_t),
                               ssize_t (*write_bytes)(int, const void *, size_t),
                               int *error, int *other_error) {{
    int pipefd[2];
    assert(pipe2(pipefd, O_NONBLOCK) == 0);
    uint8_t received = 0x5a;
    const uint8_t queued = 0xa7;
    *error = EINVAL;
    *other_error = EDOM;

    assert(read_bytes(pipefd[0], &received, 0) == 0 && received == 0x5a);
    assert(*error == EINVAL && *other_error == EDOM);
    assert(write_bytes(pipefd[1], &queued, 0) == 0);
    assert(*error == EINVAL && *other_error == EDOM);
    assert(read_bytes(pipefd[0], NULL, 0) == 0);
    assert(write_bytes(pipefd[1], NULL, 0) == 0);
    assert(*error == EINVAL && *other_error == EDOM);
    assert(read_bytes(pipefd[0], &received, 1) == -1 && received == 0x5a);
    assert(*error == EAGAIN && *other_error == EDOM);

    *error = EINVAL;
    assert(write_bytes(pipefd[1], &queued, 1) == 1);
    assert(read_bytes(pipefd[0], &received, 0) == 0 && received == 0x5a);
    assert(*error == EINVAL && *other_error == EDOM);
    assert(read_bytes(pipefd[0], &received, 1) == 1 && received == queued);
    assert(*error == EINVAL && *other_error == EDOM);

    assert(close(pipefd[1]) == 0);
    *error = EINVAL;
    *other_error = EDOM;
    assert(read_bytes(pipefd[0], &received, 1) == 0 && received == queued);
    assert(*error == EINVAL && *other_error == EDOM);
    assert(close(pipefd[0]) == 0);
}}

static void *peer(void *unused) {{
    (void)unused;
    int *slot = &errno;
    assert(*slot == 0);
    uint8_t byte;
    assert(llmlang_c_read(-1, &byte, 1) == -1 && errno == EBADF);
    errno = 23;
    peer_address = (uintptr_t)slot;
    pthread_barrier_wait(&rendezvous);
    pthread_barrier_wait(&rendezvous);
    assert(&errno == slot && errno == 23);
    return NULL;
}}

static void verify_provider(const void *address, const char *path) {{
    Dl_info info;
    assert(dladdr(address, &info) == 1);
    assert(strcmp(info.dli_fname, path) == 0);
}}

int main(int argc, char **argv) {{
    assert(argc == 2);
    verify_provider((const void *)llmlang_c_read, argv[1]);
    verify_provider((const void *)llmlang_c_write, argv[1]);
    verify_provider((const void *)llmlang_c_close, argv[1]);
    verify_provider((const void *)llmlang_c_errno_location, argv[1]);
    ssize_t (*read_bytes)(int, void *, size_t) = llmlang_c_read;
    ssize_t (*write_bytes)(int, const void *, size_t) = llmlang_c_write;
    int *(*locate)(void) = llmlang_c_errno_location;
    int *slot = locate();
    assert(slot == &errno && errno == 0);
    *host_errno_address() = EDOM;
    assert(slot != host_errno_address());

    int pipefd[2];
    assert(pipe(pipefd) == 0);
    uint8_t buffer[4] = {{0}};
    errno = 81;
    assert(write_bytes(pipefd[1], (const uint8_t *)"xyz", 3) == 3 && errno == 81);
    assert(read_bytes(pipefd[0], buffer, sizeof buffer) == 3 && errno == 81);
    assert(memcmp(buffer, "xyz", 3) == 0);
    assert(llmlang_c_close(pipefd[1]) == 0 && errno == 81);
    assert(read_bytes(pipefd[0], buffer, sizeof buffer) == 0 && errno == 81);
    assert(llmlang_c_close(pipefd[1]) == -1 && errno == EBADF);
    assert(*host_errno_address() == EDOM);
    assert(close(pipefd[0]) == 0);
    errno = 81;
    assert(read_bytes(-1, buffer, sizeof buffer) == -1 && errno == EBADF);
    assert(write_bytes(-1, buffer, sizeof buffer) == -1 && LLMLANG_ERRNO == EBADF);
    assert(*host_errno_address() == EDOM);

    assert(pipe2(pipefd, O_NONBLOCK) == 0);
    assert(read_bytes(pipefd[0], buffer, sizeof buffer) == -1 && errno == EAGAIN);
    int capacity = fcntl(pipefd[1], F_GETPIPE_SZ);
    assert(capacity > 0);
    size_t size = (size_t)capacity + 4096;
    uint8_t *large = calloc(size, 1);
    assert(large);
    errno = 24;
    assert(write_bytes(pipefd[1], large, size) == capacity && errno == 24);
    free(large);
    assert(close(pipefd[0]) == 0 && close(pipefd[1]) == 0);

    pthread_t thread;
    assert(pthread_barrier_init(&rendezvous, NULL, 2) == 0);
    assert(pthread_create(&thread, NULL, peer, NULL) == 0);
    pthread_barrier_wait(&rendezvous);
    assert(peer_address != (uintptr_t)slot && peer_address != 0);
    assert(&errno == slot && errno == 24);
    pthread_barrier_wait(&rendezvous);
    assert(pthread_join(thread, NULL) == 0);
    assert(pthread_barrier_destroy(&rendezvous) == 0);
    check_broken_pipe();
    check_zero_pipe_io(read_bytes, write_bytes, slot, host_errno_address());
    check_zero_pipe_io(read, write, host_errno_address(), slot);
}}
""")
    probe = root / f"libc_consumer_{level}"
    with step("compiler", f"cc-hosted-libc-consumer-{level}"):
        subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-pthread",
                        f"-{level}", "-I", header.parent, source, library, "-ldl", "-o", probe],
                       check=True, timeout=30)
    with step("command", f"run-hosted-libc-consumer-{level}"):
        subprocess.run([probe, library], check=True, timeout=10)

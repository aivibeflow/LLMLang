"""Reject forged, mutated, and prematurely released stdlib file owners."""

import subprocess

from associated_operations_target import PLAIN, function, publish_as, version
from libc_fixtures import export, publish_package
from mcp_e2e import apply_request, scope
from stdlib_cleanup_lowering_target import check_direct_cleanup_lowering, check_stdio_cleanup_lowering


def check_resource_ownership(client, stdlib_version, syscalls_version, package_enums):
    open_file = """
        let options = OpenOptions { access: FileAccess::ReadOnly,
            creation: FileCreation::OpenExisting, truncate: false, append: false };
        let mut file = match stdlib::io::open(b"/etc/passwd", options) {
            Ok(file) => file, Err(_) => return 1,
        };
    """
    if package_enums:
        open_file = (open_file.replace("OpenOptions {", "record::stdlib::OpenOptions {")
                     .replace("FileAccess::", "constant::stdlib::FileAccess::")
                     .replace("FileCreation::", "constant::stdlib::FileCreation::"))
    acquire = """
        let acquired = resource::acquire(
            record::stdlib::File { access: 0u8 },
            unsafe { syscalls::openat(-100i32, c"/dev/null", 0i32, 0u16) },
        );
    """
    cases = [
        ("raw-scalar", "let forged = record::stdlib::File { fd: 3i32, access: 0u8 };",
         "resource::acquire", "apply"),
        ("invented-acquisition", acquire.replace(
            'syscalls::openat(-100i32, c"/dev/null", 0i32, 0u16)', "3i32"),
         "direct unsafe descriptor acquisition", "apply"),
        ("implicit-call", open_file + "stdlib::File::dispose(&mut file);",
         "resource cleanup is called only by destruction", "apply"),
        ("raw-write", open_file + "file.fd = 3i32;", "private", "build"),
        ("foreign-acquisition", acquire, "__llmlang_resource_acquire", "build"),
        ("foreign-release", open_file + "resource::release(&mut file, |fd| unsafe {"
         " syscalls::close(fd) });", "__llmlang_resource_release", "build"),
        ("numeric-read", open_file + "if resource::get(&file) < 0 { return 2; }", "", "ok"),
    ]
    for label, fragment, diagnostic, stage in cases:
        if package_enums:
            fragment = fragment.replace("access: 0u8", "access: constant::stdlib::FileAccess::ReadOnly")
        name = "resource_enum_probe" if package_enums else "resource_probe"
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        operations = [
            version(label), PLAIN,
            {"op": "pin_dependency", "name": "stdlib", "version": stdlib_version, "expected_version": None},
            {"op": "pin_dependency", "name": "syscalls", "version": syscalls_version, "expected_version": None},
            {**function("main", "() -> ExitStatus", "{" + fragment + "0}"), "arch": "x86_64", "os": "linux"},
            *publish_as("main"),
        ]
        operations[-1].update(arch="x86_64", os="linux")
        edited = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, label, operations,
        ), succeeds=stage != "apply")
        if stage == "apply":
            assert diagnostic in edited["message"], edited
            continue
        committed = client.call("commit_workspace", scope(edited))
        built = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=stage == "ok")
        if stage == "build":
            assert diagnostic in built["message"] and "private" in built["message"], built
        else:
            subprocess.run([built["artifact"]], check=True, timeout=10)

    if package_enums:
        check_stdio_early_exit(client, stdlib_version, syscalls_version)
        check_stdio_cleanup_lowering(client, stdlib_version, syscalls_version)
        check_direct_cleanup_lowering(client, stdlib_version, syscalls_version)


def check_stdio_early_exit(client, stdlib_version, syscalls_version):
    exit_scope = """{
        let mut file = match stdlib::io::stdin() {
            Ok(file) => file,
            Err(_) => return -1i32,
        };
        let descriptor = resource::get(&file);
        // Linux F_GETFD reports FD_CLOEXEC while the duplicate is owned.
        if (unsafe { syscalls::fcntl(descriptor as U32, 1u32, 0u64) } as I64) != 1i64 {
            return -2i32;
        }
        if explicit {
            match stdlib::io::close(file) {
                Ok(()) => return descriptor,
                Err(_) => return -3i32,
            }
        }
        match stdlib::io::seek(&mut file, constant::stdlib::SeekFrom::Current(0i64)) {
            Err(constant::stdlib::IoError::Unsupported) => return descriptor,
            _ => return -4i32,
        }
    }"""
    main = """{
        let mut peer = match stdlib::io::stdin() {
            Ok(file) => file,
            Err(_) => return 1,
        };
        let first = stdio_cleanup_probe::exit_scope(false);
        if first <= 2i32 || first == resource::get(&peer) { return 2; }
        if (unsafe { syscalls::fcntl(first as U32, 1u32, 0u64) } as I64) != -9i64 { return 3; }
        let second = stdio_cleanup_probe::exit_scope(true);
        if second != first { return 4; }
        if (unsafe { syscalls::fcntl(second as U32, 1u32, 0u64) } as I64) != -9i64 { return 5; }
        let mut byte = [0u8; 1];
        match stdlib::io::read_exact(&mut peer, &mut byte) {
            Ok(()) => (),
            Err(_) => return 6,
        }
        if byte[0usize] != 255u8 { return 7; }
        match stdlib::io::close(peer) {
            Ok(()) => 0,
            Err(_) => 8,
        }
    }"""
    dependencies = {"stdlib": {"version": stdlib_version}, "syscalls": {"version": syscalls_version}}
    entry = {"op": "set_entry_point", "implementation": {"local": "main"}, "expected_implementation": None}
    for valid in (True, False):
        # Consuming only on one branch is safe when that branch returns.
        # Falling through its success arm would borrow a consumed owner.
        name = "stdio_cleanup_probe" if valid else "stdio_cleanup_invalid"
        body = exit_scope if valid else exit_scope.replace("Ok(()) => return descriptor,", "Ok(()) => (),")
        snapshot = publish_package(client.call, name, dependencies, [
            *export("exit_scope", "safe (explicit: Bool) -> I32", body),
            *export("main", "() -> ExitStatus", main.replace("stdio_cleanup_probe", name)),
            entry,
        ])
        restored = client.call("import_package", {"path": snapshot["package_path"]})
        assert restored["snapshot_id"] == snapshot["snapshot_id"], restored
        for optimize in ((False, True) if valid else (False,)):
            output = client.call("build_package", {
                "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            }, succeeds=valid)
            if valid:
                subprocess.run([output["artifact"]], input=b"\xff", check=True, timeout=10)
            else:
                assert "borrow of moved value" in output["message"], output

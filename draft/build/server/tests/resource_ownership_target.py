"""Reject forged, mutated, and prematurely released stdlib file owners."""

import subprocess

from associated_operations_target import PLAIN, function, publish_as, version
from mcp_e2e import apply_request, scope


def check_resource_ownership(client, stdlib_version):
    open_file = """
        let options = OpenOptions { access: FileAccess::ReadOnly,
            creation: FileCreation::OpenExisting, truncate: false, append: false };
        let mut file = match stdlib::io::open(b"/etc/passwd", options) {
            Ok(file) => file, Err(_) => return 1,
        };
    """
    package_enums = stdlib_version == "0.9.0"
    if package_enums:
        open_file = (open_file.replace("OpenOptions {", "record::stdlib::OpenOptions {")
                     .replace("FileAccess::", "constant::stdlib::FileAccess::")
                     .replace("FileCreation::", "constant::stdlib::FileCreation::"))
    acquire = """
        let acquired = resource::acquire(
            record::stdlib::File { access: 0u8 },
            unsafe { linux::syscalls::openat(-100i32, c"/dev/null", 0i32, 0u16) },
        );
    """
    cases = [
        ("raw-scalar", "let forged = record::stdlib::File { fd: 3i32, access: 0u8 };",
         "resource::acquire", "apply"),
        ("invented-acquisition", acquire.replace(
            'linux::syscalls::openat(-100i32, c"/dev/null", 0i32, 0u16)', "3i32"),
         "direct unsafe openat", "apply"),
        ("implicit-call", open_file + "stdlib::File::dispose(&mut file);",
         "resource cleanup is called only by destruction", "apply"),
        ("raw-write", open_file + "file.fd = 3i32;", "private", "build"),
        ("foreign-acquisition", acquire, "__llmlang_resource_acquire", "build"),
        ("foreign-release", open_file + "resource::release(&mut file, |fd| unsafe {"
         " linux::syscalls::close(fd) });", "__llmlang_resource_release", "build"),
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
            {"op": "pin_dependency", "name": "linux.syscalls", "version": "v6.12-5", "expected_version": None},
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

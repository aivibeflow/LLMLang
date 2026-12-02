"""Exercise automatic and explicit release through native record lowering."""

import ctypes
import subprocess

from associated_operations_target import PLAIN, borrow, function, publish_as, version
from c_import_target import binding, declaration, file_digest, make_archive
from mcp_e2e import apply_request, local, scope, server


def check_structure_cleanup(executable, root, python):
    archive = make_archive(root, "cleanup_observer", """
#include <unistd.h>

static int attempts;
int acquire(int fd) { return dup(fd); }
int release(int fd) { ++attempts; return close(fd); }
int release_attempts(int unused) { (void)unused; return attempts; }
""")
    name = "cleanup_resources"
    structure = f"{name}.Descriptor"
    descriptor = f"Structure<{structure}>"
    holder = f"Structure<{name}.Holder>"
    record = {
        "op": "put_structure", "id": "descriptor", "name": structure,
        "fields": [{"name": "fd", "type": "I32"}], "parents": [],
        "copy_policy": "forbidden", "cleanup": "dispose",
    }
    bind_descriptor = {
        "op": "bind_structure", "name": structure, "structure": local("descriptor"),
        "expected_structure": None,
    }
    with server(executable, root / "structure-cleanup-author", python) as client:
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        workspace_id = workspace["workspace_id"]
        denied = client.call("apply_change_set", apply_request(workspace_id, 0, "copyable", [
            version("1"), PLAIN, {**record, "copy_policy": "copyable"},
        ]), succeeds=False)
        assert "copy policy forbidden" in denied["message"], denied

        operations = [
            version("1"), PLAIN, record, bind_descriptor,
            {"op": "put_structure", "id": "holder", "name": f"{name}.Holder",
             "fields": [{"name": "descriptor", "type": {"struct_impl_hash": local("descriptor")}}],
             "parents": [], "copy_policy": "forbidden"},
            {"op": "bind_structure", "name": f"{name}.Holder", "structure": local("holder"),
             "expected_structure": None},
        ]
        for foreign in ("acquire", "release", "release_attempts"):
            imported = declaration(foreign, foreign, archive)
            if foreign == "release":
                imported["signature"] = "unsafe " + imported["signature"]
            operations.extend([imported, *binding(foreign, target=True)])
        denied = client.call("apply_change_set", apply_request(workspace_id, 0, "unsafe-caller", [
            *operations,
            function("invalid", "safe () -> I32", "{ cleanup_resources::release(-1i32) }"),
            *publish_as("invalid"),
        ]), succeeds=False)
        assert "calls to unsafe functions require an unsafe block" in denied["message"], denied
        denied = client.call("apply_change_set", apply_request(workspace_id, 0, "legacy-unsafe-body", [
            *operations,
            function("legacy", "() -> I32", "{ unsafe { cleanup_resources::release(-1i32) } }"),
            *publish_as("legacy"),
            function("invalid", "safe () -> I32", "{ cleanup_resources::legacy() }"),
            *publish_as("invalid"),
        ]), succeeds=False)
        assert "calls to unsafe functions require an unsafe block" in denied["message"], denied
        operations.extend([
            function("dispose", f"safe (self: {borrow(descriptor, 'exclusive')}) -> Unit", """{
                if self.fd != -1i32 {
                    let fd = self.fd;
                    self.fd = -1i32;
                    let ignored = unsafe { cleanup_resources::release(fd) };
                }
            }"""),
            *publish_as("dispose", f"{structure}.dispose"),
            function("close", f"safe (self: {descriptor}) -> I32", """{
                let fd = self.fd;
                self.fd = -1i32;
                unsafe { cleanup_resources::release(fd) }
            }"""),
            *publish_as("close", f"{structure}.close"),
            function("move_owner", f"(value: {descriptor}) -> {descriptor}", "{ value }"),
            *publish_as("move_owner"),
            function("early", f"(value: {holder}) -> I32", "{ return 7i32; }"),
            *publish_as("early"),
            function("exercise", "() -> I32", """{
                let fd = cleanup_resources::acquire(1i32);
                if fd < 0i32 { return 1i32; }
                let owner = record::cleanup_resources::Descriptor { fd: fd };
                let moved = cleanup_resources::move_owner(owner);
                if cleanup_resources::release_attempts(0i32) != 0i32 { return 2i32; }
                let holder = record::cleanup_resources::Holder { descriptor: moved };
                if cleanup_resources::early(holder) != 7i32 { return 3i32; }
                if cleanup_resources::release_attempts(0i32) != 1i32 { return 4i32; }
                let owner = record::cleanup_resources::Descriptor {
                    fd: cleanup_resources::acquire(1i32)
                };
                if owner.close() != 0i32 { return 5i32; }
                if cleanup_resources::release_attempts(0i32) != 2i32 { return 6i32; }
                let invalid = record::cleanup_resources::Descriptor { fd: -2i32 };
                if invalid.close() != -1i32 { return 7i32; }
                if cleanup_resources::release_attempts(0i32) != 3i32 { return 8i32; }
                0i32
            }"""),
            *binding("exercise", exported=True),
            function("main", "() -> ExitStatus", "{ cleanup_resources::exercise() }"),
            *publish_as("main"),
        ])
        edited = client.call("apply_change_set", apply_request(workspace_id, 0, "release", operations))
        snapshot = client.call("commit_workspace", scope(edited))
    with server(executable, root / "structure-cleanup-import", python) as client:
        restored = client.call("import_package", {"path": snapshot["package_path"]})
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64",
                "optimize": optimize, "native_archives": {file_digest(archive): str(archive)},
            })
            subprocess.run([built["artifact"]], check=True, timeout=10)
        # A C build exports only exercise. The cleanup provider must be found
        # through record reachability, even though no body calls it explicitly.
        shared = client.call("build_package", {
            "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64",
            "artifact_kind": "c_shared", "native_archives": {file_digest(archive): str(archive)},
        })
        library = ctypes.CDLL(shared["artifact"])
        assert library.llmlang_c_exercise() == 0

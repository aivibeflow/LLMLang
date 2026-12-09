"""Exercise automatic and explicit release through native record lowering."""

import ctypes
import subprocess

from associated_operations_target import PLAIN, borrow, function, publish_as, version
from c_import_target import binding, declaration, file_digest, make_archive
from mcp_e2e import apply_request, local, scope, server
import run_timing


def check_single_owner_cleanup_obligation(client):
    # Model an owner and attempted releases after lowering scope exits.
    # The close outcome is an input. Kernel effects and native Drop are outside this proof.
    model = """{
        if acquired == 0i64 { return FINISH(0i64, 0i64); }
        let live = 1i64;
        if explicit == 1i64 {
            let consumed = 0i64;
            let attempted = 1i64;
            if close_failed == 1i64 { return FINISH(consumed, attempted); }
            return CLEANUP(consumed, attempted);
        }
        return CLEANUP(live, 0i64);
    }"""
    cases = [
        ("valid", model, None),
        ("retained-on-error",
         model.replace("FINISH(consumed, attempted)", "FINISH(live, attempted)"),
         ("callee-precondition", 1)),
        ("double-release", model.replace("CLEANUP(consumed, attempted)", "CLEANUP(live, attempted)"),
         ("body-postcondition", 0)),
    ]
    for label, body, expected_failure in cases:
        workspace = client.call("create_package", {
            "name": "single_owner_cleanup", "language_version": "2.5.8.1.1",
        })
        workspace_id = workspace["workspace_id"]
        first = client.call("apply_change_set", apply_request(workspace_id, 0, label, [
            version(label),
            {"op": "put_contract", "id": "empty", "rules": [
                {"kind": "requires", "predicate": "live == 0"},
                {"kind": "ensures", "predicate": "result == releases"},
            ]},
            function("finish", "(live: I64, releases: I64) -> I64", "{ return releases; }", local("empty")),
            *publish_as("finish", contract=local("empty")),
        ]))
        finish = first["identities"]["finish"]
        empty = first["identities"]["empty"]
        finish_call = f'call("{finish}", "{empty}", '
        cleanup = client.call("apply_change_set", apply_request(workspace_id, first["revision"],
                                                                f"{label}-cleanup", [
            {"op": "put_contract", "id": "cleanup_contract", "rules": [
                {"kind": "requires", "predicate": "0 <= live <= 1"},
                {"kind": "requires", "predicate": "0 <= releases <= 1"},
                {"kind": "ensures", "predicate": "result == live + releases"},
            ]},
            function("cleanup", "(live: I64, releases: I64) -> I64", """{
                if live == 1i64 { return FINISH(0i64, releases + 1i64); }
                return FINISH(live, releases);
            }""".replace("FINISH(", finish_call), local("cleanup_contract")),
            *publish_as("cleanup", contract=local("cleanup_contract")),
        ]))
        cleanup_impl = cleanup["identities"]["cleanup"]
        cleanup_contract = cleanup["identities"]["cleanup_contract"]
        body = body.replace("FINISH(", finish_call).replace(
            "CLEANUP(", f'call("{cleanup_impl}", "{cleanup_contract}", ')
        updated = client.call("apply_change_set", apply_request(workspace_id, cleanup["revision"],
                                                                f"{label}-paths", [
            {"op": "put_contract", "id": "release_once", "rules": [
                *({"kind": "requires", "predicate": f"0 <= {name} <= 1"}
                  for name in ("acquired", "explicit", "close_failed")),
                {"kind": "ensures", "predicate": "result == acquired"},
            ]},
            function("release_paths", "(acquired: I64, explicit: I64, close_failed: I64) -> I64",
                     body, local("release_once")),
            *publish_as("release_paths", contract=local("release_once")),
        ]))
        if expected_failure is None:
            verified = client.call("verify_workspace", scope(updated))
            assert verified["report"]["ok"] and not verified["failures"], verified
            calls = verified["report"]["report"]["calls"]
            release_paths = updated["identities"]["release_paths"]
            for caller, callee, contract in (
                (release_paths, finish, empty),
                (release_paths, cleanup_impl, cleanup_contract),
                (cleanup_impl, finish, empty),
            ):
                assert {"caller_impl_hash": caller, "callee_impl_hash": callee,
                        "required_contract_hash": contract} in calls, verified
        else:
            commit = client.call("commit_workspace", scope(updated), succeeds=False)
            assert commit["code"] == "VerificationFailed", commit
            failures = commit["verification"]["failures"]
            kind, close_failed = expected_failure
            assert any(failure["kind"] == kind
                       and failure["evidence"]["status"] == "confirmed-source"
                       and failure["evidence"]["arguments"]["acquired"] == 1
                       and failure["evidence"]["arguments"]["explicit"] == 1
                       and failure["evidence"]["arguments"]["close_failed"] == close_failed
                       for failure in failures), commit


def check_structure_cleanup(executable, root):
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
    # The author and import blocks share the suite catalog.
    with server(executable, root) as client:
        run_timing.scenario(check_single_owner_cleanup_obligation, client)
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


def check_parent_cleanup(executable, root):
    # Initialization emits 1 through 5. Part cleanup emits 5 through 7,
    # and the completed nested and outer owners emit 8 and 9 respectively.
    with run_timing.step("compiler", "parent-cleanup/trace archive"):
        archive = make_archive(root, "parent_cleanup_trace", """
#include <limits.h>

static int trace;

int remember(int event)
{
    if (trace >= 0 && event >= 0 && event <= 9 && trace <= (INT_MAX - event) / 10)
        trace = trace * 10 + event;
    else
        trace = -1;
    return event;
}

int take_trace(int unused)
{
    int events = trace;
    (void)unused;
    trace = 0;
    return events;
}
""")
    package = "ordered_parent_cleanup"
    part = f"{package}.Part"
    owner = f"{package}.Owner"
    branch = f"{package}.NestedParent"
    nested_owner = f"{package}.NestedOwner"
    part_type = {"struct_impl_hash": local("part")}
    with server(executable, root) as client:
        workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "cleanup", [
            version("1"), PLAIN,
            {"op": "put_structure", "id": "part", "name": part, "parents": [],
             "fields": [{"name": "marker", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
            {"op": "put_structure", "id": "owner", "name": owner, "copy_policy": "forbidden", "cleanup": "dispose",
             "parents": [{"name": name, "struct_impl_hash": local("part")} for name in ("z_parent", "a_parent")],
             "fields": [{"name": "first_own", "type": part_type}, {"name": "tail", "type": "I32"}]},
            {"op": "bind_structure", "name": part, "structure": local("part"), "expected_structure": None},
            {"op": "bind_structure", "name": owner, "structure": local("owner"), "expected_structure": None},
            {"op": "put_structure", "id": "nested_parent", "name": branch,
             "copy_policy": "forbidden", "cleanup": "dispose",
             "parents": [{"name": "inner_parent", "struct_impl_hash": local("part")}],
             "fields": [{"name": "inner_own", "type": part_type}, {"name": "finish_marker", "type": "I32"}]},
            {"op": "put_structure", "id": "nested_owner", "name": nested_owner,
             "copy_policy": "forbidden", "cleanup": "dispose",
             "parents": [{"name": "z_prior", "struct_impl_hash": local("part")},
                         {"name": "a_branch", "struct_impl_hash": local("nested_parent")}],
             "fields": [{"name": "exit_marker", "type": "I32"}]},
            {"op": "bind_structure", "name": branch, "structure": local("nested_parent"),
             "expected_structure": None},
            {"op": "bind_structure", "name": nested_owner, "structure": local("nested_owner"),
             "expected_structure": None},
            declaration("remember", "remember", archive), *binding("remember", target=True),
            declaration("take_trace", "take_trace", archive), *binding("take_trace", target=True),
            function("part_dispose", f"safe (self: {borrow(f'Structure<{part}>', 'exclusive')}) -> Unit",
                     "{ let ignored = ordered_parent_cleanup::remember(self.marker + 4i32); }"),
            *publish_as("part_dispose", f"{part}.dispose"),
            function("owner_dispose", f"safe (self: {borrow(f'Structure<{owner}>', 'exclusive')}) -> Unit",
                     "{ let ignored = ordered_parent_cleanup::remember(self.tail + 4i32); }"),
            *publish_as("owner_dispose", f"{owner}.dispose"),
            function("nested_parent_dispose", f"safe (self: {borrow(f'Structure<{branch}>', 'exclusive')}) -> Unit",
                     "{ let ignored = ordered_parent_cleanup::remember(self.finish_marker + 4i32); }"),
            *publish_as("nested_parent_dispose", f"{branch}.dispose"),
            function("nested_owner_dispose", f"safe (self: {borrow(f'Structure<{nested_owner}>', 'exclusive')}) -> Unit",
                     "{ let ignored = ordered_parent_cleanup::remember(self.exit_marker + 4i32); }"),
            *publish_as("nested_owner_dispose", f"{nested_owner}.dispose"),
            function("construct", "(stop: I32) -> I32", """{
                let value = record::ordered_parent_cleanup::Owner {
                    z_parent: record::ordered_parent_cleanup::Part { marker: {
                        if stop == 1i32 { return 1i32; }
                        ordered_parent_cleanup::remember(1i32)
                    } },
                    a_parent: record::ordered_parent_cleanup::Part { marker: {
                        if stop == 2i32 { return 2i32; }
                        ordered_parent_cleanup::remember(2i32)
                    } },
                    first_own: record::ordered_parent_cleanup::Part { marker: {
                        if stop == 3i32 { return 3i32; }
                        ordered_parent_cleanup::remember(3i32)
                    } },
                    tail: {
                        if stop == 4i32 { return 4i32; }
                        ordered_parent_cleanup::remember(4i32)
                    },
                };
                if value.tail == 4i32 { 0i32 } else { -1i32 }
            }"""),
            *publish_as("construct"),
            function("construct_nested", "(stop: I32) -> I32", """{
                let value = record::ordered_parent_cleanup::NestedOwner {
                    exit_marker: {
                        if stop == 5i32 { return 5i32; }
                        ordered_parent_cleanup::remember(5i32)
                    },
                    a_branch: record::ordered_parent_cleanup::NestedParent {
                        finish_marker: {
                            if stop == 4i32 { return 4i32; }
                            ordered_parent_cleanup::remember(4i32)
                        },
                        inner_own: record::ordered_parent_cleanup::Part {
                            marker: ordered_parent_cleanup::remember(3i32)
                        },
                        inner_parent: record::ordered_parent_cleanup::Part {
                            marker: ordered_parent_cleanup::remember(2i32)
                        },
                    },
                    z_prior: record::ordered_parent_cleanup::Part {
                        marker: ordered_parent_cleanup::remember(1i32)
                    },
                };
                if value.exit_marker == 5i32 { 0i32 } else { -1i32 }
            }"""),
            *publish_as("construct_nested"),
            function("main", "() -> ExitStatus", """{
                if ordered_parent_cleanup::construct(1i32) != 1i32
                    || ordered_parent_cleanup::take_trace(0i32) != 0i32 { return 1i32; }
                if ordered_parent_cleanup::construct(2i32) != 2i32
                    || ordered_parent_cleanup::take_trace(0i32) != 15i32 { return 2i32; }
                if ordered_parent_cleanup::construct(3i32) != 3i32
                    || ordered_parent_cleanup::take_trace(0i32) != 1265i32 { return 3i32; }
                if ordered_parent_cleanup::construct(4i32) != 4i32
                    || ordered_parent_cleanup::take_trace(0i32) != 123765i32 { return 4i32; }
                if ordered_parent_cleanup::construct(0i32) != 0i32
                    || ordered_parent_cleanup::take_trace(0i32) != 12348567i32 { return 5i32; }
                if ordered_parent_cleanup::construct_nested(4i32) != 4i32
                    || ordered_parent_cleanup::take_trace(0i32) != 123765i32 { return 6i32; }
                if ordered_parent_cleanup::construct_nested(5i32) != 5i32
                    || ordered_parent_cleanup::take_trace(0i32) != 12348675i32 { return 7i32; }
                if ordered_parent_cleanup::construct_nested(0i32) != 0i32
                    || ordered_parent_cleanup::take_trace(0i32) != 1234595867i32 { return 8i32; }
                0i32
            }"""),
            *publish_as("main"),
        ]))
        verified = client.call("verify_workspace", scope(edited))
        assert verified["report"]["ok"], verified
        snapshot = client.call("commit_workspace", scope(edited))

    with server(executable, root / "ordered-parent-cleanup-fresh") as client:
        restored = client.call("import_package", {"path": snapshot["package_path"]})
        assert restored["snapshot_id"] == snapshot["snapshot_id"], restored
        for optimize in (False, True):
            level = 3 if optimize else 0
            with run_timing.step("scenario", f"parent-cleanup/build O{level}"):
                built = client.call("build_package", {
                    "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                    "native_archives": {file_digest(archive): str(archive)},
                })
            with run_timing.step("scenario", f"parent-cleanup/execution O{level}"):
                subprocess.run([built["artifact"]], check=True, timeout=10)

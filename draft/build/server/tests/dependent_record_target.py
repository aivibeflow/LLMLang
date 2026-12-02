"""Exercise owned parent subobjects across an exact package dependency."""

import subprocess

from associated_operations_target import EDITION, PLAIN, borrow, function, publish_as, version
from mcp_e2e import apply_request, local, read_object, scope, server


OWNER = "parent_records"


def author_records(client):
    workspace = client.call("create_package", {"name": OWNER, "language_version": EDITION})
    child = f"Structure<{OWNER}.Child>"
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "records", [
        version("1"), PLAIN,
        {"op": "put_structure", "id": "base", "name": f"{OWNER}.Base", "parents": [],
         "fields": [{"name": "amount", "type": "I64"}], "copy_policy": "copyable"},
        {"op": "put_structure", "id": "child", "name": f"{OWNER}.Child",
         "parents": [
             {"name": "left", "struct_impl_hash": local("base")},
             {"name": "right", "struct_impl_hash": local("base")},
         ],
         "fields": [{"name": "tag", "type": "I64"}], "copy_policy": "forbidden"},
        *({"op": "bind_structure", "name": f"{OWNER}.{name}", "structure": local(name.lower()),
           "expected_structure": None} for name in ("Base", "Child")),
        function("inspect", f"(value: {borrow(child, 'shared')}) -> I64",
                 "{ value.left.amount * 100i64 + value.right.amount * 10i64 + value.tag }"),
        *publish_as("inspect"),
    ]))
    return client.call("commit_workspace", scope(edited)), edited["identities"]


def author_consumer(client, name, dependency, body):
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "consumer", [
        version("1"), PLAIN,
        {"op": "pin_dependency", "name": OWNER, "version": dependency["version"],
         "expected_version": None},
        function("main", "() -> ExitStatus", body), *publish_as("main"),
    ]))
    node = read_object(
        client, f"llmlang://workspace/{workspace_id}/object/functions/{edited['identities']['main']}",
    )
    return client.call("commit_workspace", scope(edited)), node


def check_dependent_records(executable, root, python):
    initializer = f"""record::{OWNER}::Child {{
        left: record::{OWNER}::Base {{ amount: 2i64 }},
        right: record::{OWNER}::Base {{ amount: 3i64 }},
        tag: 4i64,
    }}"""
    with server(executable, root / "dependent-records-author", python) as client:
        dependency, pins = author_records(client)
        accepted, node = author_consumer(client, "dependent_record_ok", dependency, f"""{{
            let mut item = {initializer};
            item.left.amount = item.left.amount + 5i64;
            item.tag = item.tag + 1i64;
            let moved = item;
            if moved.left.amount == 7i64 && moved.right.amount == 3i64 && moved.tag == 5i64
                && {OWNER}::inspect(&moved) == 735i64 {{ 0 }} else {{ 1 }}
        }}""")
        for name in ("base", "child"):
            pin = pins[name]
            assert f"Record_{pin}" in node["row"]["canonical_body"], node
            assert any(edge["uri"].endswith(f"/structures/{pin}") for edge in node["outgoing"]), node
        refused, _ = author_consumer(client, "dependent_record_moved", dependency, f"""{{
            let item = {initializer};
            let moved = item;
            if moved.left.amount == item.right.amount {{ 0 }} else {{ 1 }}
        }}""")

    with server(executable, root / "dependent-records-import", python) as fresh:
        for snapshot in (dependency, accepted, refused):
            restored = fresh.call("import_package", {"path": snapshot["package_path"]})
            assert restored["snapshot_id"] == snapshot["snapshot_id"], restored
        for optimize in (False, True):
            built = fresh.call("build_package", {
                "snapshot_id": accepted["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            subprocess.run([built["artifact"]], check=True, timeout=10)
        failure = fresh.call("build_package", {
            "snapshot_id": refused["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert "use of moved value" in failure["message"], failure

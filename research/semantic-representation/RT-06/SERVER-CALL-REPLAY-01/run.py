"""Compare production Toolchain call evidence with a separate branch and binding oracle."""

import argparse
import ctypes
from hashlib import sha256
import json
from pathlib import Path
import platform
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

BASELINE = "3a4c5ab8731b097006fc61433a699377cf48122f"
TARGET = "linux-x86_64"


def declaration(role, signature, body, contract, export=False, namespace="graphbench"):
    """Author a source function and its stable exposed name."""
    interface = local(f"{role}_api")
    ops = [
        {"op": "put_function", "id": role, "signature": signature,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": f"{role}_api", "name": f"{namespace}.{role}", "public_contract": contract},
        {"op": "bind", "interface": interface, "implementation": local(role), "expected_implementation": None},
    ]
    if export:
        ops.append({"op": "put_export", "interface": interface,
                    "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_graph_{role}"}})
    return ops


def edit(client, workspace, key, operations):
    """Use one exact expected workspace revision for an authoring operation."""
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                        key, operations))


def apply_first(client):
    """Create branch providers followed by direct and abstract caller bodies."""
    workspace = client.call("create_package", {"name": "graphbench", "language_version": "2.5.8.1.1"})
    providers = edit(client, workspace, "initial-providers", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "bound", "rules": [{"kind": "ensures", "predicate": "0 <= result <= 10"}]},
        *declaration("left", "() -> I64", "{ return 3; }", local("bound")),
        *declaration("right", "() -> I64", "{ return 7; }", local("bound")),
    ])
    keys = providers["identities"]
    contract = keys["bound"]
    pinned = f'''{{
        if gate {{ return call("{keys['left']}", "{contract}"); }}
        return call("{keys['right']}", "{contract}");
    }}'''
    abstract = "{ if gate { return graphbench::left(); } return graphbench::right(); }"
    callers = edit(client, providers, "initial-callers", [
        *declaration("pinned", "(gate: Bool) -> I64", pinned, contract, export=True),
        *declaration("selected", "(gate: Bool) -> I64", abstract, contract, export=True),
    ])
    return callers, keys | callers["identities"]


def rebind(client, workspace, keys):
    """Replace only the left interface's active provider."""
    reopened = client.call("open_workspace", {"snapshot_id": workspace["snapshot_id"]})
    edited = edit(client, reopened, "rebind-left", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        {"op": "put_function", "id": "left_v2", "signature": "() -> I64",
         "canonical_body": "{ return 4; }", "provided_contract": keys["bound"]},
        {"op": "bind", "interface": keys["left_api"], "implementation": local("left_v2"),
         "expected_implementation": keys["left"]},
    ])
    return edited, keys | edited["identities"]


def add_unused(client, workspace, keys):
    """Add a source-only row with no callers or interface."""
    reopened = client.call("open_workspace", {"snapshot_id": workspace["snapshot_id"]})
    return edit(client, reopened, "unused", [
        {"op": "set_version", "version": "3", "expected_version": "2"},
        {"op": "put_function", "id": "unused", "signature": "() -> I64",
         "canonical_body": "{ return 9; }", "provided_contract": keys["bound"]},
    ])


def snapshot(client, workspace, keys, title):
    """Verify the real workspace and recover its call and source object evidence."""
    summary = client.call("verify_workspace", scope(workspace))["report"]
    assert summary["ok"], (title, summary)
    proof = summary["report"]
    assert proof["status"] == "VERIFIED", proof
    callers = (keys["pinned"], keys["selected"])
    bound = keys["bound"]
    direct = (keys["left"], keys["right"])
    selected = (keys.get("left_v2", keys["left"]), keys["right"])
    expected = {(caller, callee, bound) for caller, choices in zip(callers, (direct, selected), strict=True)
                for callee in choices}
    actual = {(row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
              for row in proof["calls"]}
    assert expected == actual, (title, expected, actual)
    nodes = {}
    for role in ("pinned", "selected"):
        path = f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{keys[role]}"
        node = read_object(client, path)
        nodes[role] = {"row": node["row"], "content_hash": node["content_hash"],
                       "callee_edges": sorted(edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"]
                                              if edge["relation"] == "Callee")}
    assert nodes["pinned"]["callee_edges"] == sorted(direct), nodes
    assert nodes["selected"]["callee_edges"] == sorted(selected), nodes
    published = client.call("commit_workspace", scope(workspace))
    return published, {"calls": sorted(actual), "objects": nodes, "snapshot": published["snapshot_id"]}


def native_projection(client, label, expected):
    """Lower an explicit-pin counterpart for the independently observed selection."""
    name = f"materialized_{label}"
    w = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    selected = expected["selected"][0]
    values = {"left": 3, "right": 7}
    if selected != 3:
        values["revised_left"] = selected
    ops = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "bound", "rules": [{"kind": "ensures", "predicate": "0 <= result <= 10"}]},
    ]
    for role, value in values.items():
        ops.extend(declaration(role, "() -> I64", f"{{ return {value}; }}", local("bound"), namespace=name))
    first = edit(client, w, "native-inputs", ops)
    pins = first["identities"]
    callers = []
    for role, left in (("pinned", "left"), ("selected", "left" if selected == 3 else "revised_left")):
        required = pins["bound"]
        body = (f'{{ if gate {{ return call("{pins[left]}", "{required}"); }} '
                f'return call("{pins["right"]}", "{required}"); }}')
        callers.extend(declaration(role, "(gate: Bool) -> I64", body, required, export=True, namespace=name))
    workspace = edit(client, first, "materialize-callers", callers)
    verified = client.call("verify_workspace", scope(workspace))["report"]
    assert verified["ok"] and verified["report"]["status"] == "VERIFIED", verified
    published = client.call("commit_workspace", scope(workspace))
    built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": TARGET,
                                         "artifact_kind": "c_shared", "optimize": False})
    shared = ctypes.CDLL(built["artifact"])
    rows = {}
    for role in ("pinned", "selected"):
        function = getattr(shared, f"llmlang_c_graph_{role}")
        function.argtypes = (ctypes.c_bool,)
        function.restype = ctypes.c_int64
        rows[role] = [function(True), function(False)]
    assert rows == expected, rows
    return {"outcomes": rows, "provider_pins": {role: pins[role] for role in values},
            "snapshot": published["snapshot_id"]}


def probe_production(client, package):
    """Keep a real lowering failure separate from source verification."""
    imported = client.call("import_package", {"path": package["package_path"]})
    assert imported["snapshot_id"] == package["snapshot_id"]
    built = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": TARGET,
                                         "artifact_kind": "c_shared", "optimize": False}, succeeds=False)
    assert built["code"] == "BuildFailed", built
    error = "expected `i64`, found `Result<i64, LlmlangError>`"
    assert "error[E0308]: mismatched types" in built["message"] and error in built["message"], built
    return {"code": built["code"], "compiler": "E0308", "classification": error}


def run(server_path, root):
    """Use normal authoring, verification, publication and fresh import entry points."""
    with server(server_path, root / "author") as client:
        edited, keys = apply_first(client)
        first, reference = snapshot(client, edited, keys, "base")
        replacement, revised_keys = rebind(client, first, keys)
        second, updated = snapshot(client, replacement, revised_keys, "rebind")
        unrelated = add_unused(client, second, revised_keys)
        third, unused = snapshot(client, unrelated, revised_keys, "unrelated")
        for role in ("pinned", "selected"):
            for field in ("row", "content_hash"):
                assert reference["objects"][role][field] == updated["objects"][role][field] == unused["objects"][role][field]
        assert reference["calls"] != updated["calls"] == unused["calls"]
    with server(server_path, root / "consumer") as client:
        for row, package, left, label in ((reference, first, 3, "base"), (updated, second, 4, "rebind"),
                                         (unused, third, 4, "unused")):
            row["production_build"] = probe_production(client, package)
            row["native_projection"] = native_projection(client, label, {"pinned": [3, 7], "selected": [left, 7]})
            assert {edge[1] for edge in row["calls"]} == set(row["native_projection"]["provider_pins"].values())
    return [reference, updated, unused]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda p: Path(p).resolve())
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    args = parser.parse_args()
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-deps-") as directory:
        try:
            observations = run(args.server, Path(directory))
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "schema": "llmlang-server-call-replay/1", "baseline": BASELINE, "target": TARGET,
        "python": platform.python_version(), "kernel": platform.release(), "machine": platform.machine(),
        "server_sha256": sha256(args.server.read_bytes()).hexdigest(),
        "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "stages": ("base", "left-provider-rebind", "unused-row"), "rows": observations,
    }, indent=2))


if __name__ == "__main__":
    main()

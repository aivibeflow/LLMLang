"""Capture ordinary modular state-write checks and actual selected SMT inputs."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {key: value["canonicalBody"] for key, value in json.loads((HERE / "bodies.json").read_bytes()).items()}
NAME = "vcg_cross_parent"
TESTS = "draft/build/server/tests"
PINNED_TOOLS = {
    "server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
    "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
}


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def state_field(*path):
    return {"op": "field", "role": "self", "path": path, "state": "current"}


def integer(value):
    return {"op": "int", "value": value}


def rule(boundary, operator, left, right):
    return {
        "kind": "invariant", "check_boundary": boundary,
        "predicate": {"op": "binary", "operator": operator, "left": left, "right": right},
    }


def state_contract(name, paths, rules):
    return {
        "op": "put_state_contract", "id": name, "kind": "structure",
        "state_signature": {"compatibility": "static", "roles": [{"name": "self", "shape": {
            "fields": [{"path": path, "type": "I64"} for path in paths],
        }}]},
        "rules": rules,
    }


def fixture(label, i):
    from associated_operations_target import PLAIN, borrow, function, publish_as, version
    from mcp_e2e import local
    owner = f"Structure<{NAME}.Owner>"
    left, right, stamp = state_field("left", "amount"), state_field("right", "amount"), state_field("stamp")
    parent = state_contract("parent_rules", [("amount",)], [rule("write", "ge", state_field("amount"), integer(0))])
    enclosing = state_contract("owner_rules", [left["path"], right["path"], stamp["path"]], [
        rule("operation_exit", "le", left, integer(1)),
        rule("write", "le", left, right),
        rule("write", "eq", stamp, integer(7)),
    ])
    records = []
    for key, fields, parents, contract in (
        ("parent", [("amount", "I64")], [], "parent_rules"),
        ("owner", [("stamp", "I64")], ["left", "right", "spare"], "owner_rules"),
    ):
        full_name = f"{NAME}.{key.title()}"
        records.extend((
            {"op": "put_structure", "id": key, "name": full_name, "copy_policy": "copyable",
             "fields": [{"name": name, "type": sort} for name, sort in fields],
             "parents": [{"name": name, "struct_impl_hash": local("parent")} for name in parents],
             "contract_hash": local(contract)},
            {"op": "bind_structure", "name": full_name, "structure": local(key), "expected_structure": None},
        ))
    return [version(str(i)), PLAIN, parent, enclosing, *records,
            function("make", f"() -> {owner}", BODIES["make"]), *publish_as("make"),
            function("update", f"(self: {borrow(owner, 'exclusive')}) -> Unit", BODIES[label]), *publish_as("update")]


def wires_since(streams, offsets):
    wires = []
    for path in streams.iterdir():
        raw = path.read_bytes()[offsets.get(path, 0):]
        for fragment in raw.split(b"(reset)\n")[1:]:
            check = re.match(rb"(?:\(set-option :[^\n]+\)\n)*\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n", fragment, re.DOTALL)
            if check:
                wires.append(check[1].decode())
    return wires


def ordinary(client, streams, label, i):
    from associated_operations_target import EDITION
    from mcp_e2e import apply_request, scope

    workspace = client.call("create_package", {"name": NAME, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    operations = fixture(label, i)
    authored = client.call("apply_change_set", apply_request(workspace_id, workspace["revision"], label, operations))
    ids = authored["identities"]
    graph = client.call("inspect_spg", {"workspace_id": workspace_id})["tables"]
    update = graph["functions"][ids["update"]]
    assert update["canonicalBody"] == BODIES[label]
    selected = {
        "update": update, "make": graph["functions"][ids["make"]],
        "owner": graph["structures"][ids["owner"]], "parent": graph["structures"][ids["parent"]],
        "owner_rules": graph["contracts"][ids["owner_rules"]],
        "parent_rules": graph["contracts"][ids["parent_rules"]],
        "rules": {key: row for key, row in graph["contract_rules"].items()
                  if row["contractHash"] in (ids["owner_rules"], ids["parent_rules"])},
    }
    offsets = {path: path.stat().st_size for path in streams.iterdir()}
    reply = client.call("verify_workspace", scope(authored))
    wires = wires_since(streams, offsets)
    rows = reply["report"]["report"]["state_mutation_checks"]
    assert wires, label
    assert all(row["implementation_hash"] == ids["update"] for row in rows)
    accepted = label == "reference"
    assert reply["report"]["ok"] == accepted
    committed = client.call("commit_workspace", scope(authored), succeeds=accepted)
    gate = "published" if accepted else committed["code"]
    assert accepted or gate == "VerificationFailed"
    return {"ids": ids, "subject": selected, "state_mutation_checks": rows, "wires": wires,
            "gate": gate, "failures": reply["failures"]}, committed if accepted else None


def native(client, root, publication, rustc):
    imported = client.call("import_package", {"path": publication["package_path"]})
    assert imported["snapshot_id"] == publication["snapshot_id"]
    snapshots = []
    for level in (0, 3):
        built = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                              "optimize": level == 3})
        make, update = (built["exports"][f"{NAME}.{name}"] for name in ("make", "update"))
        source = root / "probe.rs"
        output = root / "probe"
        source.write_text(f"""fn main() {{
    let mut owner = llmlang_native::{make}();
    println!("{{:?}}", (owner.left.amount, owner.right.amount, owner.spare.amount, owner.stamp));
    llmlang_native::{update}(&mut owner);
    println!("{{:?}}", (owner.left.amount, owner.right.amount, owner.spare.amount, owner.stamp));
}}
""")
        subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={level}", "--extern",
                        f"llmlang_native={built['artifact']}", source, "-o", output], check=True, timeout=30)
        observed = subprocess.check_output([output], text=True, timeout=10).splitlines()
        assert observed == ["(0, 0, 0, 7)", "(1, 2, 0, 7)"]
        snapshots.append({"optimization": level, "snapshot": imported["snapshot_id"], "exports": [make, update],
                          "probe_sha256": digest(source), "observed": observed})
    return snapshots


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", *PINNED_TOOLS):
        parser.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    pins = (f"{TESTS}/mcp_e2e.py", f"{TESTS}/associated_operations_target.py", f"{TESTS}/state_composition_target.py",
            f"{TESTS}/package_certificates_target.py", "draft/src/server/state_verification.rs",
            "draft/src/server/state_solver.rs", "draft/src/server/z3_solver.rs")
    sources = {}
    for name in pins:
        content = subprocess.check_output(["git", "-C", args.checkout, "show", f"{PLAN['repository_baseline']}:{name}"])
        assert (args.checkout / name).read_bytes() == content
        sources[name] = hashlib.sha256(content).hexdigest()
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"],
                                        PLAN["repository_baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    assert {key: digest(getattr(args, key)) for key in PINNED_TOOLS} == PINNED_TOOLS
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3

    with TemporaryDirectory(prefix="llmlang-cross-parent-") as directory:
        root = Path(directory)
        try:
            with patch.dict(os.environ, Z3=str(args.z3), RUSTC=str(args.rustc), LC_ALL="C"):
                proxy, streams = traced_z3(root)
                with patch.dict(os.environ, Z3=str(proxy)):
                    with server(args.server, root / "author") as client:
                        outcomes = {}
                        package = None
                        for i, label in enumerate(("reference", "reordered", "redirected", "negative_parent"), 1):
                            outcomes[label], published = ordinary(client, streams, label, i)
                            package = published if label == "reference" else package
                    with server(args.server, root / "import") as client:
                        executions = native(client, root, package, args.rustc)
        finally:
            shutdown_suite_daemons()

    files = {name: digest(HERE / name) for name in ("check.py", "bodies.json", "protocol.json")}
    print(json.dumps({"baseline": PLAN["repository_baseline"], "source_sha256": sources, "tools": PINNED_TOOLS,
                      "inputs": files, "ordinary": outcomes, "native": executions}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

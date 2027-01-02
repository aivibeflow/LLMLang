"""Exercise ordinary scalar, mutable-sequence and state-transition proof routes."""
import argparse
import ctypes
import gzip
import hashlib
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
TESTS = "draft/build/server/tests"
BOOGIE_CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
Z3_CAPTURE = f"{BENCH}/POB025-GUARDED-INDEX-01/capture-z3.sh"
SLICES = ("slice_ref", "slice_whole", "slice_frame")
SCALARS = ("scalar_ref", "scalar_whole")


def digest(content):
    return hashlib.sha256(content).hexdigest()


def scalar_rules():
    require = ("0 <= n <= 3", "0 <= start <= end", "end <= n", *(
        f"-1 <= {cell} <= 1" for cell in "abc"))
    clauses = []
    for end in range(4):
        for start in range(end + 1):
            names = list("abc")
            names[start:end] = reversed(names[start:end])
            left, middle, right = names
            clauses.append(f"(start != {start} or end != {end} or result == "
                           f"({left} + 1) * 9 + ({middle} + 1) * 3 + {right} + 1)")
    return [{"kind": "requires", "predicate": text} for text in require] + [
            {"kind": "ensures", "predicate": text} for text in clauses]


def operations(name, strong):
    goal = f"{name}_contract"
    interface = f"{name}_api"
    fixture = BODIES[name]
    return [
        {"op": "put_contract", "id": goal, "rules": scalar_rules() if strong else []},
        {"op": "put_function", "id": name, "signature": fixture["signature"],
         "canonical_body": fixture["canonicalBody"], "provided_contract": local(goal)},
        {"op": "put_interface", "id": interface, "name": name, "public_contract": local(goal)},
        {"op": "bind", "interface": local(interface), "implementation": local(name), "expected_implementation": None},
        {"op": "put_export", "interface": local(interface),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_pob004_{name}"}},
    ]


def offer(client, label, changes):
    workspace = client.call("create_package", {"name": f"pob004_{label}", "language_version": "2.5.8.1.1"})
    request = apply_request(workspace["workspace_id"], 0, label, [
        {"op": "set_version", "version": "1", "expected_version": None}, *changes])
    response = client.client.call_tool("apply_change_set", request)
    if response.get("isError", False):
        return {"authoring": response.get("structuredContent") or json.loads(response["content"][0]["text"]),
                "request": changes}
    return response["structuredContent"]


def graph(client, workspace, name, strong):
    ids = workspace["identities"]
    rows = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    function = rows["functions"][ids[name]]
    interface = ids[f"{name}_api"]
    contract = ids[f"{name}_contract"]
    bound, = [item for item in rows["bindings"].values() if item["interfaceHash"] == interface]
    rules = sorted((item["kind"], item["predicate"]["expression"])
                   for item in rows["contract_rules"].values() if item["contractHash"] == contract)
    assert bound["implHash"] == ids[name]
    assert function["canonicalBody"] == BODIES[name]["canonicalBody"]
    assert function["providedContractHash"] == rows["interfaces"][interface]["publicContractHash"] == contract
    assert rules == sorted((rule["kind"], rule["predicate"]) for rule in (scalar_rules() if strong else []))
    return {"implementation": ids[name], "interface": interface, "contract": contract,
            "canonicalBody": function["canonicalBody"], "rules": rules}


def verify(client, workspace):
    result = client.call("verify_workspace", scope(workspace))
    root = f"llmlang://workspace/{workspace['workspace_id']}/object"
    saved = []
    for run_id in result.get("run_ids", []):
        run = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{root}/verification_obligations/{run['obligation_hash']}")["row"]
        saved.append({"status": run["status"], "obligation": obligation})
    return {"report": result["report"]["report"], "ok": result["report"]["ok"],
            "failures": result["failures"], "runs": sorted(saved, key=lambda item: item["obligation"]["obligation_hash"])}


def commit(client, workspace, report):
    result = client.call("commit_workspace", scope(workspace), succeeds=report["ok"])
    if not report["ok"]:
        assert result["code"] == "VerificationFailed", result
    return result


def packed_proofs(client):
    results = {}
    for name in (*SCALARS, *SLICES):
        workspace = offer(client, name, operations(name, True))
        if "authoring" in workspace:
            assert workspace["authoring"]["code"] == "ValidationFailed", workspace
            results[name] = workspace
            continue
        record = graph(client, workspace, name, True)
        proof = verify(client, workspace)
        publication = commit(client, workspace, proof)
        results[name] = {"graph": record, "proof": proof,
                         "gate": "published" if proof["ok"] else publication["code"]}
    return results


def record_proof(client, name):
    label = f"pob004_{name}"
    qualified = f"{label}.Cells"
    fields = [{"name": name, "type": "I64"} for name in "abc"]
    shape = {"fields": [{"type": row["type"], "path": [row["name"]]} for row in fields]}
    inside = binary("and", binary("eq", field("a", "after"), field("b", "before")),
                    binary("eq", field("b", "after"), field("a", "before")))
    frame = binary("eq", field("c", "after"), field("c", "before"))
    transition_rules = [{"kind": "transition", "check_boundary": "operation_exit", "predicate": predicate}
                        for predicate in (inside, frame)]
    declaration = {"op": "put_structure", "id": "cells", "name": qualified, "parents": [],
                   "fields": fields, "copy_policy": "copyable", "contract_hash": local("reverse_rules")}
    exact = f"(self: {borrow(f'Structure<{qualified}>', 'exclusive')}) -> Unit"
    workspace = offer(client, name, [
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_state_contract", "id": "reverse_rules", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": shape}]}, "rules": transition_rules},
        declaration, {"op": "bind_structure", "name": qualified, "structure": local("cells"),
                      "expected_structure": None},
        function("reverse", exact, BODIES[name]["canonicalBody"]),
        *publish_as("reverse", f"{qualified}.reverse"),
    ])
    if "authoring" in workspace:
        return workspace
    proof = verify(client, workspace)
    publication = commit(client, workspace, proof)
    return {"identities": workspace["identities"], "rules": transition_rules, "proof": proof,
            "gate": "published" if proof["ok"] else publication["code"]}


def publish_native(client):
    workspace = offer(client, "native", [operation for name in SLICES for operation in operations(name, False)])
    assert "authoring" not in workspace, workspace
    selected = {name: graph(client, workspace, name, False) for name in SLICES}
    proof = verify(client, workspace)
    assert proof["ok"] and proof["report"]["status"] == "NO_OBLIGATIONS", proof
    return commit(client, workspace, proof), selected


def native(client, package):
    loaded = client.call("import_package", {"path": package["package_path"]})
    assert loaded["snapshot_id"] == package["snapshot_id"]
    results = {}
    for level, optimize in (("O0", False), ("O3", True)):
        response = client.call("build_package", {"snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
        artifact, header = (Path(response[key]) for key in ("artifact", "header"))
        try:
            assert response["verification_status"] == "unchecked"
            library = ctypes.CDLL(str(artifact))
            exports = {name: getattr(library, f"llmlang_c_pob004_{name}") for name in SLICES}
            for entry in exports.values():
                entry.argtypes, entry.restype = (ctypes.c_int64,) * 6, ctypes.c_int64
            rows = []
            for n in range(4):
                for start in range(n + 1):
                    for end in range(start, n + 1):
                        for cells in itertools.product((-1, 0, 1), repeat=3):
                            inputs = (n, start, end, *cells)
                            rows.append([*inputs, *(exports[name](*inputs) for name in SLICES)])
            results[level] = {"artifact_sha256": digest(artifact.read_bytes()),
                              "header_sha256": digest(header.read_bytes()),
                              "verification": response["verification_status"],
                              "columns": ["n", "start", "end", "a", "b", "c", *SLICES], "rows": rows}
        finally:
            artifact.unlink()
            header.unlink()
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("checkout", "server", "boogie", "z3", "wire"):
        parser.add_argument(arg, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    sources = {}
    for name in (f"{BENCH}/{PLAN['case']}", BOOGIE_CAPTURE, Z3_CAPTURE,
                 f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
                 f"{TESTS}/associated_operations_target.py", f"{TESTS}/state_mutation_target.py",
                 "draft/build/server/mcp_client.py"):
        contents = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{name}"], cwd=args.checkout)
        assert (args.checkout / name).read_bytes() == contents
        sources[name] = digest(contents)
    assert not subprocess.check_output(
        ["git", "diff", "--name-only", PLAN["server_source"], PLAN["baseline"], "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], cwd=args.checkout)
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "boogie", "z3")}
    assert tools["server"] == PLAN["server_sha256"]
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    global apply_request, local, scope, read_object, borrow, function, publish_as, field, binary
    from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
    from associated_operations_target import borrow, function, publish_as
    from state_mutation_target import binary, field

    args.wire.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="pob004-reversal-") as temporary:
        work = Path(temporary)
        raw = work / "wire"
        raw.mkdir()
        env = {"BOOGIE": str(args.checkout / BOOGIE_CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
               "LLMLANG_BPL_CAPTURE": str(raw), "Z3": str(args.checkout / Z3_CAPTURE),
               "LLMLANG_REAL_Z3": str(args.z3), "LLMLANG_Z3_CAPTURE": str(raw), "TMPDIR": str(work)}
        try:
            with patch.dict(os.environ, env):
                with server(args.server, work / "author") as client:
                    packed = packed_proofs(client)
                    frames = {name: record_proof(client, name) for name in ("record_ref", "record_frame")}
                    package, subjects = publish_native(client)
                with server(args.server, work / "fresh") as client:
                    execution = native(client, package)
        finally:
            shutdown_suite_daemons()
        captures = {}
        for path in sorted(raw.iterdir()):
            content = path.read_bytes()
            key = digest(content) + path.suffix
            captures[key] = captures.get(key, 0) + 1
            if path.suffix == ".bpl":
                (args.wire / key).write_bytes(content)
            else:
                (args.wire / (key + ".gz")).write_bytes(gzip.compress(content, mtime=0))
    print(json.dumps({"sources": sources, "tools": tools, "captures": captures, "packed": packed,
                      "frames": frames, "native_subjects": subjects, "native": execution,
                      "files": {file: digest((HERE / file).read_bytes()) for file in
                                ("protocol.json", "bodies.json", "check.py")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

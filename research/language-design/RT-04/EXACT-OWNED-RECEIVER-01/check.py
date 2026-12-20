"""Compare v16 private owned observation across exact layouts and provider rebinds."""
import argparse
import ctypes
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BODIES = {name: value["canonicalBody"] for name, value in json.loads((HERE / "bodies.json").read_text()).items()}
TESTS = "draft/build/server/tests"
NAME = "exact_receivers"
RECORD = f"{NAME}.Pair"
FIELDS = ("left", "right")


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def contract():
    constant = {"op": "int", "value": 1}
    positive = [binary("ge", field(name), constant) for name in FIELDS]
    return {"op": "put_state_contract", "id": "invariant", "kind": "structure",
            "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                {"path": [name], "type": "U16"} for name in FIELDS
            ]}}]}, "rules": [
                {"kind": "invariant", "check_boundary": "operation_exit",
                 "predicate": binary("and", *positive)}
            ]}


def declarations(selected, copy_policy):
    shape = {"op": "put_structure", "id": "pair", "name": RECORD, "parents": [],
             "copy_policy": copy_policy, "contract_hash": local("invariant"),
             "fields": [{"name": name, "type": "U16"} for name in FIELDS]}
    host = {"op": "put_structure_layout", "id": "host_layout", "structure": local("pair"),
            "target_abi_profile": TARGET, "fields": []}
    network = {**host, "id": "network_layout", "fields": [
        {"name": name, "options": [{"byte_order": "net"}]} for name in FIELDS
    ]}
    return [
        version("1"), PLAIN, contract(), shape, host, network,
        *({"op": "put_structure_type", "id": f"{layout}_type", "layout": local(f"{layout}_layout")}
          for layout in ("host", "network")),
        {"op": "bind_structure_type", "name": RECORD, "target_abi_profile": TARGET,
         "chosen_type": local(f"{selected}_type"), "expected_type": None},
    ]


def attempt(client, tool, request):
    raw = client.client.call_tool(tool, request)
    if raw.get("isError", False):
        return False, raw.get("structuredContent") or json.loads(raw["content"][0]["text"])
    return True, raw["structuredContent"]


def edit(client, workspace, name, changes, succeeds=True):
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], name, changes), succeeds=succeeds)


def provider(identifier, body, parameter="receiver", type_text=f"Structure<{RECORD}>"):
    return {"op": "put_function", "id": identifier, "signature": f"({parameter}: {type_text}) -> U16",
            "canonical_body": BODIES[body], "provided_contract": local("plain"), **SCOPE}


def source(key, provider_impl, required):
    return BODIES[key].replace("$IMPLEMENTATION", provider_impl).replace("$CONTRACT", required)


def wrapper(name, key, provider_impl, required):
    return {"op": "put_function", "id": name, "signature": "() -> U16",
            "canonical_body": source(key, provider_impl, required), "provided_contract": required, **SCOPE}


def exposed(operation, required):
    name = operation["id"]
    interface = f"{name}_api"
    return [
        operation,
        {"op": "put_interface", "id": interface, "name": name, "public_contract": required},
        {"op": "bind", "interface": local(interface), "implementation": local(name),
         "expected_implementation": None, **SCOPE},
        {"op": "put_export", "interface": local(interface),
         "declaration": {"abi": TARGET["abi"], "symbol": f"llmlang_c_exact_receivers_{name}"}},
    ]


def read_declarations(client, workspace, ids):
    base = f"llmlang://workspace/{workspace['workspace_id']}/object"
    structure = read_object(client, f"{base}/structures/{ids['pair']}")["row"]
    layouts = {}
    for name in ("host", "network"):
        type_hash = ids[f"{name}_type"]
        layout_hash = ids[f"{name}_layout"]
        layout = read_object(client, f"{base}/structure_layouts/{layout_hash}")["row"]
        kind = read_object(client, f"{base}/structure_types/{type_hash}")["row"]
        assert kind["type_hash"] == type_hash and kind["layout_hash"] == layout_hash
        assert layout["struct_impl_hash"] == ids["pair"]
        layouts[name] = {"kind": kind, "layout": layout}
    return {"structure": structure, "layouts": layouts}


def read_signature(client, workspace, function, layout_type):
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    row = read_object(client, f"{uri}/functions/{function}")["row"]
    signature = read_object(client, f"{uri}/function_signatures/{row['function_signature_hash']}")
    assert any(edge["uri"].endswith(f"/structure_types/{layout_type}") for edge in signature["outgoing"])
    return signature["row"]


def observe_proof(client, changed, ids, layout, name, projection):
    response = client.call("verify_workspace", scope(changed))
    report = response["report"]["report"]
    assert response["report"]["ok"] and report["status"] == "VERIFIED", (name, response)
    caller = changed["identities"][name]
    row, = [observation for observation in report["state_construction_checks"]
            if observation["implementation_hash"] == caller and observation["check_boundary"] == "observation"]
    assert row["reads"] == [[projection]] and row["state"] == PLAN["expected"]
    assert row["type_hash"] == ids[f"{layout}_type"] and row["layout_hash"] == ids[f"{layout}_layout"]
    assert row["callee_impl_hash"] == ids[projection] and row["required_contract_hash"] == ids["plain"]
    assert row["struct_impl_hash"] == ids["pair"] and row["contract_hash"] == ids["invariant"]
    return row, client.call("commit_workspace", scope(changed))


def control_disposition(client, workspace, label, operations):
    ok, outcome = attempt(client, "apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], label, operations))
    if not ok:
        return {"stage": "apply_change_set", "error": outcome}
    ok, receipt = attempt(client, "commit_workspace", scope(outcome))
    assert not ok, (label, receipt)
    return {"stage": "commit_workspace", "error": receipt}


def author(client, layout):
    workspace = client.call("create_package", {"name": NAME, "language_version": EDITION})
    other = "network" if layout == "host" else "host"
    definition = edit(client, workspace, "define", [*declarations(layout, "copyable"),
                                                         *(provider(field, field) for field in FIELDS)])
    ids = definition["identities"]
    storage = read_declarations(client, definition, ids)
    signatures = {name: read_signature(client, definition, ids[name], ids[f"{layout}_type"]) for name in FIELDS}
    reserved = edit(client, definition, "reserved", [PLAIN, provider("using_self", "reserved_receiver", parameter="self")],
                    succeeds=False)
    assert "require a regular synchronous Linux x86-64 function" in reserved["message"], reserved
    mismatch_provider = provider("other", "left", type_text=json.dumps({"type_hash": ids[f"{other}_type"]}, separators=(",", ":")))
    declared = edit(client, definition, "other", [PLAIN, mismatch_provider])
    wrong_signature = read_signature(client, declared, declared["identities"]["other"], ids[f"{other}_type"])
    mismatch = control_disposition(client, declared, "other-layout", exposed(
        wrapper("wrong_layout", "call", declared["identities"]["other"], ids["plain"]), ids["plain"],
    ))
    current = edit(client, declared, "left", exposed(wrapper("read", "call", ids["left"], ids["plain"]), ids["plain"]))
    left_proof, first = observe_proof(client, current, ids, layout, "read", "left")
    opened = client.call("open_workspace", {"snapshot_id": first["snapshot_id"]})
    rejected = edit(client, opened, "bad-unread", [
        version("bad", "1"), *exposed(wrapper("bad_right", "invalid_invariant", ids["left"], ids["plain"]), ids["plain"]),
    ])
    refusal = client.call("commit_workspace", scope(rejected), succeeds=False)
    assert refusal["code"] == "VerificationFailed", refusal
    failure, = refusal["verification"]["failures"]
    assert failure["evidence"]["state"] == {"left": PLAN["expected"]["left"], "right": 0}, failure
    assert failure["evidence"]["implementation_hash"] == rejected["identities"]["bad_right"], failure
    opened = client.call("open_workspace", {"snapshot_id": first["snapshot_id"]})
    right = edit(client, opened, "right", [
        version("2", "1"), wrapper("right_entry", "call", ids["right"], ids["plain"]),
        {"op": "bind", "interface": current["identities"]["read_api"], "implementation": local("right_entry"),
         "expected_implementation": current["identities"]["read"], **SCOPE},
    ])
    right_proof, second = observe_proof(client, right, ids, layout, "right_entry", "right")
    return (first, second), {"types": ids, "storage": storage, "signatures": signatures, "reserved": reserved,
                             "wrong_layout": {"offered_receiver": wrong_signature, **mismatch},
                             "bad_unread": failure, "proofs": {"left": left_proof, "right": right_proof},
                             "version_snapshots": [row["snapshot_id"] for row in (first, second)]}


def noncopy(client, layout):
    workspace = client.call("create_package", {"name": NAME, "language_version": EDITION})
    ok, initial = attempt(client, "apply_change_set", apply_request(
        workspace["workspace_id"], 0, "noncopy", [*declarations(layout, "forbidden"), provider("left", "left")]))
    if not ok:
        return {"stage": "apply_change_set", "error": initial}
    identities = initial["identities"]
    disposition = control_disposition(client, initial, "noncopy-call", exposed(
        wrapper("unmodeled", "call", identities["left"], identities["plain"]), identities["plain"],
    ))
    return {"identities": identities, "storage": read_declarations(client, initial, identities), **disposition}


def execute(client, packages):
    output = {}
    for projection, snapshot in zip(FIELDS, packages, strict=True):
        loaded = client.call("import_package", {"path": snapshot["package_path"]})
        assert loaded["snapshot_id"] == snapshot["snapshot_id"]
        runs = []
        for optimize in (False, True):
            build = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                                                 "artifact_kind": "c_shared", "optimize": optimize})
            artifact, header = (Path(build[key]) for key in ("artifact", "header"))
            try:
                library = ctypes.CDLL(str(artifact))
                entry = library.llmlang_c_exact_receivers_read
                entry.argtypes, entry.restype = (), ctypes.c_uint16
                value = entry()
                assert value == PLAN["expected"][projection], (projection, value)
                runs.append({"optimize": optimize, "value": value, "elf_sha256": sha(artifact),
                             "verification": build["verification_status"]})
            finally:
                artifact.unlink()
                header.unlink()
        output[projection] = runs
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("checkout", "server"):
        parser.add_argument(arg, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    assert sha(args.server) == PLAN["server_sha256"]
    assert not subprocess.check_output(
        ["git", "diff", "--name-only", PLAN["server_source"], PLAN["baseline"], "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], cwd=args.checkout)
    inputs = {}
    for name in ("mcp_e2e", "mcp_test_daemon", "exact_layout_target", "exact_state_contract_target",
                 "exact_private_observation_target", "state_mutation_target", "associated_operations_target"):
        file = f"{TESTS}/{name}.py"
        raw = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{file}"], cwd=args.checkout)
        assert (args.checkout / file).read_bytes() == raw
        inputs[file] = hashlib.sha256(raw).hexdigest()
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    global local, scope, read_object, apply_request, PLAIN, version, binary, field, EDITION, SCOPE, TARGET
    from mcp_e2e import local, scope, read_object, apply_request, server, shutdown_suite_daemons, stop_suite_daemon
    from associated_operations_target import PLAIN, version
    from state_mutation_target import binary, field
    from exact_layout_target import EDITION, SCOPE, TARGET

    result = {}
    with TemporaryDirectory(prefix="rt04-exact-receiver-") as temporary:
        work = Path(temporary)
        try:
            for layout in ("host", "network"):
                with TemporaryDirectory(prefix=layout + "-", dir=work) as target:
                    root = Path(target)
                    with server(args.server, root / "author") as client:
                        packages, receipt = author(client, layout)
                        receipt["noncopy"] = noncopy(client, layout)
                    stop_suite_daemon(root / "author")
                    with server(args.server, root / "fresh") as client:
                        receipt["native"] = execute(client, packages)
                    stop_suite_daemon(root / "fresh")
                    result[layout] = receipt
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"inputs": inputs, "server": sha(args.server), "layouts": result,
                      "source_hashes": {name: sha(HERE / name) for name in ("protocol.json", "bodies.json", "check.py")}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

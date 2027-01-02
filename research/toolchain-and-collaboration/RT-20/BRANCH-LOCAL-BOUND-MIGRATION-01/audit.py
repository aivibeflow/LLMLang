"""Rebuild the selected contract, binding, implementation and obligation identities."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {key: row["canonicalBody"] for key, row in json.loads((HERE / "bodies.json").read_bytes()).items()}
PROVIDER = "rt20_branch_provider"
TARGET = ("x86_64", "linux")
INPUTS = (-(1 << 63), -1, 0, (1 << 63) - 1)


def serialized(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def object_hash(key, content):
    domain = b"llmlang-spg-content/v1\x00"
    return sha256(domain + serialized({"key": key, "content": content})).hexdigest()


def server_hash(key, content):
    return sha256(serialized([key, content])).hexdigest()


def logical(row):
    return {re.sub(r"([A-Z])", lambda match: "_" + match[0].lower(), key): value for key, value in row.items()}


def canonical_signature(signature):
    plain = signature["functionSignatureContent"]
    if plain == "(choice: I64) -> I64":
        return {"parameters": [{"name": "choice", "type": "I64"}], "result": "I64"}
    matched = re.fullmatch(r"safe \(self: (\{.*\})\) -> I64", plain)
    assert matched is not None, plain
    receiver = json.loads(matched[1])
    assert receiver["borrow"] == "shared" and set(receiver["type"]) == {"struct_impl_hash"}
    return {"parameters": [{"name": "self", "type": receiver}], "result": "I64", "safety": "safe"}


def implementation_hash(function, signature):
    assert function["functionSignatureHash"] == signature["functionSignatureHash"]
    fields = {"signature": canonical_signature(signature), "body": function["canonicalBody"],
              "provided_contract_hash": function["providedContractHash"]}
    if (function["arch"], function["os"]) != ("", ""):
        fields |= {"arch": function["arch"], "os": function["os"]}
    value = object_hash("llmlang-server-implementation-v1", fields)
    assert value == function["implHash"], (value, function["implHash"])
    return value


def contract_hash(manifest):
    return object_hash("llmlang-server-contract-v3", {
        "kind": "function", "state_signature": None, "language_version": manifest["language_version"],
        "language_component_registry_digest": "sha256:" + manifest["language_component_registry_digest"],
        "rules": [],
    })


def check_version(row, number):
    provider, consumer = row["provider"], row["consumer"]
    version = provider["version"]
    assert version["version"] == consumer["version"] == str(number)
    assert version["versionHash"] == object_hash("llmlang-server-version-v1", {"version": str(number)})
    manifest = consumer["manifest"]
    assert manifest["dependencies"] == {PROVIDER: str(number)}
    assert provider["manifest"]["language_component_registry_digest"] == manifest["language_component_registry_digest"]
    assert provider["manifest"]["language_version"] == manifest["language_version"] == "2.5.8.1.1"

    (structure,) = provider["selected_structure_bindings"]
    assert structure["versionHash"] == version["versionHash"] and structure["name"] == f"{PROVIDER}.Entry"
    selected_bindings = sorted((method["binding"] for method in provider["methods"].values()),
                               key=lambda binding: (binding["interfaceHash"], binding["arch"], binding["os"]))
    assert version["bindingHash"] == object_hash("llmlang-server-bindings-v4", {
        "bindings": [logical(binding) for binding in selected_bindings],
        "structure_bindings": [logical(structure)],
    })

    caller = consumer["caller"]
    caller_id = implementation_hash(caller, consumer["signature"])
    assert (caller["arch"], caller["os"]) == TARGET
    required = contract_hash(manifest)
    assert caller["providedContractHash"] == required
    source = caller["canonicalBody"]
    assert source == consumer["resource_canonical_body"]
    initializer = re.search(rf"Record_{structure['structImplHash']} \{{ value\s*:\s*([0-9]+)i64 \}}", source)
    assert initializer is not None and int(initializer[1]) == 5
    assert re.search(r'if choice < 0i64.*"read_left".*call_bound.*else.*"read_right".*call_bound', source)

    results = {}
    for slot in ("left", "right"):
        name = f"read_{slot}"
        method = provider["methods"][name]
        interface, binding, function = method["interface"], method["binding"], method["function"]
        assert interface["name"] == f"{PROVIDER}.Entry.{name}"
        assert interface["publicContractHash"] == function["providedContractHash"] == required
        assert method["contracts"] == [{"contractHash": required, "contractKind": "function"}] and method["rules"] == []
        assert interface["interfaceHash"] == object_hash("llmlang-server-interface-v1", {
            "name": interface["name"], "public_contract_hash": required,
        })
        assert binding["interfaceHash"] == interface["interfaceHash"]
        assert (binding["arch"], binding["os"]) == (function["arch"], function["os"]) == ("", "")
        assert canonical_signature(method["signature"])["parameters"][0]["type"]["type"] == {
            "struct_impl_hash": structure["structImplHash"],
        }
        assert binding["versionHash"] == version["versionHash"]
        callee_id = implementation_hash(function, method["signature"])
        assert binding["implHash"] == callee_id
        assert {callee_id, required} <= set(consumer["resource_outgoing_ids"])
        assert function["canonicalBody"] == BODIES[f"provider_left_v{number}" if slot == "left" else "provider_right"]
        offset = re.fullmatch(r"\{ self\.value \+ ([0-9]+)i64 \}", function["canonicalBody"])
        assert offset is not None

        pin = {"name": interface["name"], "version_hash": binding["versionHash"],
               "interface_hash": interface["interfaceHash"], "required_contract_hash": required}
        resolved = {"target_arch": TARGET[0], "target_os": TARGET[1],
                    "binding_arch": binding["arch"], "binding_os": binding["os"], "interface": pin}
        context = server_hash("llmlang-verification-context/v1", {
            "language_version": manifest["language_version"],
            "language_component_registry_digest": manifest["language_component_registry_digest"],
            "caller_provided_contract_hash": required, "callee_provided_contract_hash": required, "binding": resolved,
        })
        subject = {"kind": "call_compatibility", "callee_impl_hash": callee_id, "caller_impl_hash": caller_id,
                   "caller_required_contract_hash": required, "verification_context_hash": context}
        expected = server_hash("llmlang-verification-obligation/v1", subject)
        (actual,) = [logical(item) for item in consumer["obligations"] if item["calleeImplHash"] == callee_id]
        assert actual == subject | {"obligation_hash": expected}
        assert {"caller": caller_id, "callee": callee_id, "required_contract_hash": required} in consumer["graph_edges"]
        results[slot] = {"callee": callee_id, "required_contract": required, "interface": interface["interfaceHash"],
                         "version_pin": pin["version_hash"], "context": context, "obligation": expected,
                         "native_value": int(initializer[1]) + int(offset[1])}

    assert len(consumer["graph_edges"]) == len(consumer["obligations"]) == len(results) == 2
    assert row["provider_verdict"] == row["consumer_verdict"] == "NO_OBLIGATIONS"
    assert consumer["call_specific_runs"] == []
    expected_rows = [[value, results["left" if value < 0 else "right"]["native_value"]] for value in INPUTS]
    assert [trial["optimize"] for trial in row["native"]] == [False, True]
    for trial in row["native"]:
        assert trial["native_rows"] == expected_rows and trial["verification"] == "unchecked"
        assert trial["symbol"] == "llmlang_c_rt20_branch_choose"
    return {"caller": caller_id, "required_contract": required, "results": results,
            "provider_binding": version["bindingHash"], "structure": structure["structImplHash"],
            "native_inputs": len(expected_rows), "builds": len(row["native"]), "compatibility_runs": 0}


def analyze(path):
    archive = json.loads(path.read_bytes())
    assert archive["baseline"] == PROTOCOL["baseline"] and archive["server_sha256"] == PROTOCOL["server_sha256"]
    assert archive["inputs"] == {f"{name}_sha256": sha256((HERE / file).read_bytes()).hexdigest()
                                 for name, file in (("bodies", "bodies.json"), ("observer", "observe.c"))}
    assert archive["prior_snapshot_rechecked"]
    old, new = [check_version(row, number) for number, row in enumerate(archive["versions"], 1)]
    assert (old["caller"], old["required_contract"], old["structure"]) == (
        new["caller"], new["required_contract"], new["structure"])
    assert old["provider_binding"] != new["provider_binding"]
    for role, changed in (("left", True), ("right", False)):
        before, after = old["results"][role], new["results"][role]
        assert before["interface"] == after["interface"]
        assert (before["callee"] != after["callee"]) == changed
        assert (before["native_value"] != after["native_value"]) == changed
        assert all(before[key] != after[key] for key in ("version_pin", "context", "obligation"))

    controls = archive["controls"]
    joined = controls["joined_value"]
    assert (joined["code"], joined["revision"], joined["workspace_and_graph_unchanged"]) == ("ValidationFailed", 0, True)
    assert joined["message"] == "call_bound requires a local bound method value"
    repin = controls["dependency_only"]
    assert (repin["code"], repin["revision_before"], repin["revision_after"]) == ("accepted_edit_only", 0, 1)
    assert repin["dependencies"] == {PROVIDER: "2"}
    assert repin["edges"] == archive["versions"][1]["consumer"]["graph_edges"]
    # A temporary link path can change the exact ELF bytes across repeat processes.
    normalized = deepcopy(archive)
    for item in normalized["versions"]:
        for native in item["native"]:
            del native["artifact"]["sha256"]
    return {"versions": [old, new], "controls": controls}, normalized


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", nargs="*", type=Path, default=sorted(HERE.glob("evidence-*.json")))
    args = parser.parse_args()
    replays = [analyze(path) for path in args.inputs]
    first, second = replays
    assert first == second
    result, _ = first
    versions = [row for summary, _ in replays for row in summary["versions"]]
    result |= {
        "real_replays": len(replays),
        "native_builds": sum(row["builds"] for row in versions),
        "raw_native_calls": sum(row["builds"] * row["native_inputs"] for row in versions),
        "distinct_version_optimization_input_cases": sum(
            row["builds"] * row["native_inputs"] for row in result["versions"]),
    }
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

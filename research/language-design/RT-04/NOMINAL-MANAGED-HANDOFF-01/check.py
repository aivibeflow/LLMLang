"""Replay nominal managed handoff boundaries and a caller-owned re-admission."""

import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
from string import Template
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BODIES = {key: row["canonicalBody"] for key, row in json.loads((HERE / "bodies.json").read_text()).items()}
ROOT = Path(os.environ.get("LLMLANG_REPO", HERE.parents[3])).resolve()
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
from region_package_read_target import managed_argument

PACKAGE = "nominal_rt04"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
MAPS = {"open": {"payer": "left", "payee": "right"},
        "settled": {"debit_role": "debit", "credit_role": "credit"}}


def digest(path):
    """Identify exact tools and artifact bytes."""
    return sha256(Path(path).read_bytes()).hexdigest()


def apply(client, workspace, revision, label, operations, succeeds=True):
    """Invoke ordinary atomic authoring."""
    return client.call("apply_change_set", apply_request(workspace, revision, label, operations),
                       succeeds=succeeds)


def record(key, fields):
    """Declare and bind an exact copyable backing record."""
    name = PACKAGE + "." + key.capitalize()
    return [
        {"op": "put_structure", "id": key, "name": name, "copy_policy": "copyable",
         "parents": [], "fields": fields},
        {"op": "bind_structure", "name": name, "structure": local(key), "expected_structure": None},
    ]


def domain(stage):
    """Require conserving total and add a distinct destination floor in Settled."""
    role_names = tuple(MAPS[stage])

    def balance(role):
        return {"op": "field", "role": role, "state": "current", "path": ["balance"]}

    def binary(operator, left, right):
        return {"op": "binary", "operator": operator, "left": left, "right": right}

    left, right = map(balance, role_names)
    predicates = [binary("eq", binary("add", left, right), {"op": "int", "value": 13})]
    if stage == "settled":
        predicates.append(binary("ge", right, {"op": "int", "value": 7}))
    return {"op": "put_state_contract", "id": stage + "_domain", "kind": "domain",
            "state_signature": {"compatibility": "runtime", "roles": [
                {"name": role, "shape": {"struct_impl_hash": local("account")}} for role in role_names]},
            "rules": [{"kind": "invariant", "check_boundary": "transaction_commit",
                       "predicate": predicate} for predicate in predicates]}


def inspect(client, snapshot, impl, descriptor_pins):
    """Bind exact typed signature rows to the stored function and graph relations."""
    uri = f"llmlang://snapshot/{snapshot}/object"
    node = read_object(client, f"{uri}/functions/{impl}")
    signature_hash = node["row"]["function_signature_hash"]
    signature = read_object(client, f"{uri}/function_signatures/{signature_hash}")
    edges = {(edge["relation"], edge["uri"].split("/")[-1]) for edge in signature["outgoing"]}
    assert descriptor_pins <= edges, (descriptor_pins, edges)
    return {"signature_hash": signature_hash, "signature": signature["row"]["function_signature_content"],
            "canonicalBody": node["row"]["canonical_body"]}


def provider(client):
    """Try two unsupported nominal result surfaces and publish distinct receiver projections."""
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})["workspace_id"]
    account = {"struct_impl_hash": local("account")}
    declared = apply(client, workspace, 0, "declare", [
        version("1"), PLAIN, *record("account", [{"name": "balance", "type": "I64"}]),
        *record("open", [{"name": name, "type": account} for name in ("left", "right")]),
        *record("settled", [{"name": "pad", "type": "I64"}] +
                [{"name": name, "type": account} for name in ("credit", "debit")]),
        domain("open"), domain("settled"),
    ])
    ids = declared["identities"]
    pins = {"open_domain": ids["open_domain"], "open_record": ids["open"],
            "settled_domain": ids["settled_domain"], "settled_record": ids["settled"],
            "account_record": ids["account"]}
    assert pins["open_domain"] != pins["settled_domain"] and pins["open_record"] != pins["settled_record"]
    descriptors = {
        (stage, mode): managed_argument({"domain": pins[stage + "_domain"], "record": pins[stage + "_record"]},
                                        mode, MAPS[stage])
        for stage in MAPS for mode in ("owned", "shared")
    }
    revision = declared["revision"]
    settled_option = json.dumps({"option": json.loads(descriptors["settled", "owned"])},
                                sort_keys=True, separators=(",", ":"))
    cases = {
        "distinct-return": (f"(receiver: {descriptors['open', 'owned']}) -> {descriptors['settled', 'owned']}",
                            BODIES["forward"], "identical owned region parameter"),
        "parameterized-factory": (f"(input: I64) -> {settled_option}",
                                  Template(BODIES["literal_factory"]).substitute(pins), "factory takes no parameters"),
    }
    refused = {}
    for label, (signature, body, diagnostic) in cases.items():
        result = apply(client, workspace, revision, label, [function("refused", signature, body, ids["plain"])], succeeds=False)
        assert result["code"] in ("InvalidArguments", "ValidationFailed") and diagnostic in result["message"], result
        refused[label] = {"signature": signature, "canonicalBody": body, "code": result["code"],
                          "diagnostic": result["message"]}

    edits = []
    functions = []
    for stage in MAPS:
        for operation in ("source", "destination", "consume"):
            key = stage + "_" + operation
            mode = "owned" if operation == "consume" else "shared"
            signature = f"(receiver: {descriptors[stage, mode]}) -> I64"
            edits.extend([function(key, signature, BODIES[key], ids["plain"]), *publish_as(key, contract=ids["plain"])])
            functions.append((stage, key, signature))
    edited = apply(client, workspace, revision, "providers", edits)
    snapshot, report = publish(client, edited)
    signatures = {}
    for stage, key, expected in functions:
        signatures[key] = inspect(client, snapshot["snapshot_id"], edited["identities"][key], {
            ("ManagedDomain", pins[stage + "_domain"]), ("Structure", pins[stage + "_record"])})
        assert signatures[key]["signature"] == expected and signatures[key]["canonicalBody"] == BODIES[key]
    return snapshot, pins, {key: edited["identities"][key] for _, key, _ in functions}, {
        "report": report, "refusals": refused, "descriptors": signatures, "pins": pins}


def publish(client, change):
    """Keep ordinary verification, publication and reimport in the measured route."""
    verifier = client.call("verify_workspace", scope(change))["report"]
    assert verifier["ok"], verifier
    package = client.call("commit_workspace", scope(change))
    imported = client.call("import_package", {"path": package["package_path"]})
    assert imported["snapshot_id"] == package["snapshot_id"]
    return package, verifier["report"]["status"]


def oracle(mode, drift):
    """Compute the separate nominal domain predicates and expected observation fields."""
    amount = PLAN["proposal_by_mode"][str(mode)]
    source, destination = 9, 4
    debit, credit = source - amount, destination + amount + drift
    valid_total = debit + credit == 13
    valid_floor = credit >= 7
    admitted = valid_total and valid_floor
    expected = [source, destination, source, debit, credit, int(admitted)]
    return (expected + ([debit, credit, debit] if admitted else [0, 0, 0]),
            {"sum_preserved": valid_total, "floor_met": valid_floor})


def consumer(client, provider_package, pins, implementations):
    """Build once, call the normal ABI and compare each field to the independent oracle."""
    workspace = client.call("create_package", {"name": "nominal_rt04_caller", "language_version": EDITION})
    body = Template(BODIES["entry"]).substitute(pins)
    change = apply(client, workspace["workspace_id"], 0, "caller", [
        version("1"), PLAIN,
        {"op": "pin_dependency", "name": PACKAGE, "version": provider_package["version"], "expected_version": None},
        function("entry", "(mode: I64, drift: I64) -> I64", body), *publish_as("entry"),
        {"op": "put_export", "interface": local("entry_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_nominal_rt04"}},
    ])
    native, publication = publish(client, change)
    entry = change["identities"]["entry"]
    uri = f"llmlang://snapshot/{native['snapshot_id']}/object/functions/{entry}"
    node = read_object(client, uri)
    canonical = node["row"]["canonical_body"]
    for stage in MAPS:
        assert f'"{pins[stage + "_domain"]}"' in canonical
        assert f'Record_{pins[stage + "_record"]}' in canonical
    assert canonical.count(f'Record_{pins["account_record"]}') == 4
    assert canonical.index(":: open_consume") < canonical.index(f'"{pins["settled_domain"]}"')
    assert canonical.index(f'"{pins["settled_domain"]}"') < canonical.index(":: settled_consume")
    edges = {edge["uri"].split("/")[-1] for edge in node["outgoing"] if edge["relation"] == "Callee"}
    assert edges == set(implementations.values()), (edges, implementations)
    built = client.call("build_package", {"snapshot_id": native["snapshot_id"], "target": "linux-x86_64",
                                           "artifact_kind": "c_shared", "optimize": True})
    artifact = Path(built["artifact"])
    try:
        query = ctypes.CDLL(str(artifact)).llmlang_c_nominal_rt04
        query.argtypes = [ctypes.c_int64, ctypes.c_int64]
        query.restype = ctypes.c_int64
        observations = []
        for mode, drift in PLAN["cases"]:
            word = query(mode, drift)
            assert 0 <= word < 16**9, word
            values = [(word >> (4 * point)) & 15 for point in range(9)]
            expected, independent = oracle(mode, drift)
            assert values == expected, (mode, drift, values, expected)
            observations.append({"mode": mode, "drift": drift, "packed": word, "observed": values,
                                 "independent_predicates": independent})
        return {"verification": publication, "build_verification": built["verification_status"],
                "submittedBody": body, "canonicalBody": canonical, "callees": implementations, "observations": observations,
                "artifact_sha256": digest(artifact), "artifact_bytes": artifact.stat().st_size}
    finally:
        artifact.unlink()


def main():
    """Pin source and executable inputs, then run the prior declared test."""
    binary = Path(os.environ["LLMLANG_SERVER_RESEARCH"])
    assert digest(binary) == SERVER_SHA
    paths = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    assert not subprocess.check_output(["git", "-C", ROOT, "diff", "--name-only",
                                        SERVER_SOURCE, PLAN["baseline"], "--", *paths])
    inputs = {}
    prior = ("draft/build/server/tests/mcp_e2e.py", "draft/build/server/tests/mcp_test_daemon.py",
             "draft/build/server/mcp_client.py", "draft/build/server/tests/associated_operations_target.py",
             "draft/build/server/tests/region_package_read_target.py")
    for name in prior:
        original = subprocess.check_output(["git", "-C", ROOT, "show", PLAN["baseline"] + ":" + name])
        assert original == (ROOT / name).read_bytes()
        inputs[name] = sha256(original).hexdigest()
    flags = {"server_sha256": SERVER_SHA, "baseline": PLAN["baseline"], "pinned_inputs": inputs,
             "protocol_sha256": digest(HERE / "protocol.json"), "body_templates_sha256": digest(HERE / "bodies.json"),
             "rustc": subprocess.check_output([os.environ.get("RUSTC", "rustc"), "--version"], text=True).strip()}
    with TemporaryDirectory(prefix="managed-nominal-handoff-") as scratch:
        try:
            with server(binary, Path(scratch)) as client:
                snapshot, pins, implementations, controls = provider(client)
                result = consumer(client, snapshot, pins, implementations)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({**flags, "provider": controls, "caller": result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

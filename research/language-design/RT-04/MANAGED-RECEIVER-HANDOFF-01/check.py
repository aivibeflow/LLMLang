"""Compare exact owned managed-region handoffs across record layouts and provider revisions."""
import ctypes
from hashlib import file_digest
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
from region_package_read_target import managed_argument

PLAN = json.loads((HERE / "preregister.json").read_text())


def sha(path):
    with Path(path).open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def workspace(client, name):
    response = client.call("create_package", {"name": name, "language_version": EDITION})
    return response["workspace_id"]


def apply(client, work, revision, label, operations, succeeds=True):
    return client.call("apply_change_set", apply_request(work, revision, label, operations), succeeds=succeeds)


def publish(client, change):
    report = client.call("verify_workspace", scope(change))["report"]
    assert report["ok"], report
    package = client.call("commit_workspace", scope(change))
    imported = client.call("import_package", {"path": package["package_path"]})
    assert imported["snapshot_id"] == package["snapshot_id"]
    return package, report["report"]


def record(package, key, name, fields):
    qualified = f"{package}.{name}"
    return [
        {"op": "put_structure", "id": key, "name": qualified, "copy_policy": "copyable",
         "parents": [], "fields": fields},
        {"op": "bind_structure", "name": qualified, "structure": local(key), "expected_structure": None},
    ]


def balance(role):
    return {"op": "field", "role": role, "state": "current", "path": ["balance"]}


def provider(client, tag, layout):
    name = "receivers_" + tag
    work = workspace(client, name)
    mapping = {role: layout[role] for role in ("source", "destination")}
    account_fields = [{"name": field_name, "type": {"struct_impl_hash": local("account")}}
                      for field_name in mapping.values()]
    if layout["spare"]:
        account_fields = [{"name": "marker", "type": "I64"}, *reversed(account_fields),
                          {"name": "padding", "type": "I64"}]
    domain = {"op": "put_state_contract", "id": "domain", "kind": "domain",
              "state_signature": {"compatibility": "runtime", "roles": [
                  {"name": role, "shape": {"struct_impl_hash": local("account")}} for role in mapping]},
              "rules": [{"kind": "invariant", "check_boundary": "transaction_commit",
                         "predicate": {"op": "binary", "operator": "eq", "right": {"op": "int", "value": 13},
                                       "left": {"op": "binary", "operator": "add",
                                                "left": balance("source"), "right": balance("destination")}}}]}
    declared = apply(client, work, 0, "domain", [version("1"), PLAIN, domain,
                     *record(name, "account", "Account", [{"name": "balance", "type": "I64"}]),
                     *record(name, "record", "Ledger", account_fields)])
    ids = declared["identities"]
    shared, owned = [managed_argument(ids, mode, mapping) for mode in ("shared", "owned")]
    reversed_roles = {"source": mapping["destination"], "destination": mapping["source"]}
    swapped = managed_argument(ids, "owned", reversed_roles)
    source, destination = (mapping[role] for role in ("source", "destination"))
    operations = [
        ("source_balance", f"(receiver: {shared}) -> I64", "{ region_read(receiver, |view| view." + source + ".balance) }"),
        ("dest_balance", f"(receiver: {shared}) -> I64", "{ region_read(receiver, |view| view." + destination + ".balance) }"),
        ("handoff", f"(receiver: {owned}) -> {owned}", "{ return receiver; }"),
        ("consume", f"(receiver: {owned}) -> I64", "{ region_read(&receiver, |view| view." + source + ".balance) }"),
        ("propose", "safe () -> I64", f"{{ return {PLAN['provider_versions']['1']}i64; }}"),
    ]
    failures = {}
    for label, signature, body, needle in (
        ("reserved-receiver-name", f"(self: {shared}) -> I64",
         "{ region_read(self, |view| view." + source + ".balance) }",
         "self must be the first parameter with an exact owned or borrowed structure type"),
        ("relabel-owner", f"(receiver: {owned}) -> {swapped}", "{ return receiver; }", "identical owned region parameter"),
        ("typed-shared-write", f"(receiver: {shared}) -> I64",
         "{ region_update_shared(&receiver, 0i64, |draft, amount| { true }); 0i64 }",
         "must directly read"),
    ):
        error = apply(client, work, declared["revision"], label,
                      [function("refused", signature, body, ids["plain"])], succeeds=False)
        assert needle in error["message"], error
        failures[label] = error
    authored = apply(client, work, declared["revision"], "providers", [
        operation for key, signature, body in operations
        for operation in [function(key, signature, body, ids["plain"]), *publish_as(key, contract=ids["plain"])]
    ])
    base, initial_report = publish(client, authored)
    hashes = authored["identities"]
    next_workspace = client.call("open_workspace", {"snapshot_id": base["snapshot_id"]})
    edited = apply(client, next_workspace["workspace_id"], next_workspace["revision"], "provider-revision", [
        version("2", "1"), function("proposal_2", "safe () -> I64", f"{{ return {PLAN['provider_versions']['2']}i64; }}", ids["plain"]),
        {"op": "bind", "interface": hashes["propose_api"], "implementation": local("proposal_2"),
         "expected_implementation": hashes["propose"]},
    ])
    next_version, revised_report = publish(client, edited)
    aliases = {key: hashes[key] for key, *_ in operations if key != "propose"}
    signatures = {}
    for key, signature, _ in operations[:-1]:
        uri = f"llmlang://snapshot/{base['snapshot_id']}/object"
        function_row = read_object(client, f"{uri}/functions/{hashes[key]}")
        identity = function_row["row"]["function_signature_hash"]
        signature_node = read_object(client, f"{uri}/function_signatures/{identity}")
        assert signature_node["row"]["function_signature_content"] == signature
        assert all(any(edge["relation"] == relation and edge["uri"].endswith(ids[pin])
                       for edge in signature_node["outgoing"])
                   for relation, pin in (("ManagedDomain", "domain"), ("Structure", "record")))
        signatures[key] = {"hash": identity, "signature": signature}
    authored_providers = ((base, dict(aliases, propose=hashes["propose"]), initial_report),
                          (next_version, dict(aliases, propose=edited["identities"]["proposal_2"]), revised_report))
    return name, ids, mapping, authored_providers, failures, signatures


def admission(name, ids, layout, mapping, destination=4, reverse=False):
    fields = [f"{mapping['source']}: record::{name}::Account {{ balance: 9i64 }}",
              f"{mapping['destination']}: record::{name}::Account {{ balance: {destination}i64 }}"]
    if layout["spare"]:
        fields += ["marker: 91i64", "padding: 127i64"]
    fields = ", ".join(fields)
    first, second = (mapping[role] for role in ("source", "destination"))
    if reverse:
        first, second = second, first
    return (f'region_admit("{ids["domain"]}", "{ids["record"]}", record::{name}::Ledger {{ {fields} }}, '
            f'[("source", "{first}"), ("destination", "{second}")])')


def consumer_source(name, ids, layout, mapping):
    first, second = (mapping[role] for role in ("source", "destination"))
    values = [
        "initial_src", "initial_dest", "refused_src", "refused_dest",
        "ready_src", "ready_dest", "moved_src", "moved_dest", "terminal",
    ]
    # Pack one four-bit field per observed point for an ordinary portable scalar ABI.
    packed = " + ".join(f"{key} * {16 ** i}i64" for i, key in enumerate(values))
    return f"""{{
        if let Some(_) = {admission(name, ids, layout, mapping, destination=3)} {{ return -1i64; }}
        let Some(mut owner) = {admission(name, ids, layout, mapping)} else {{ return -2i64; }};
        let initial_src = {name}::source_balance(&owner);
        let initial_dest = {name}::dest_balance(&owner);
        let requested = {name}::propose();
        if region_update(&mut owner, requested, |draft, request| {{
            draft.{first}.balance = draft.{first}.balance - request;
            true
        }}) {{ return -3i64; }}
        let refused_src = {name}::source_balance(&owner);
        let refused_dest = {name}::dest_balance(&owner);
        if !region_update(&mut owner, requested, |draft, request| {{
            draft.{first}.balance = draft.{first}.balance - request;
            draft.{second}.balance = draft.{second}.balance + request;
            true
        }}) {{ return -4i64; }}
        let ready_src = {name}::source_balance(&owner);
        let ready_dest = {name}::dest_balance(&owner);
        let transferred = {name}::handoff(owner);
        let moved_src = {name}::source_balance(&transferred);
        let moved_dest = {name}::dest_balance(&transferred);
        let terminal = {name}::consume(transferred);
        return {packed};
    }}"""


def consumer(client, name, provider, body, label):
    work = workspace(client, f"{name}_{label}")
    select = {"op": "pin_dependency", "name": name, "version": provider["version"], "expected_version": None}
    exported = {"op": "put_export", "interface": local("entry_api"),
                "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_witness"}}
    edits = [version("1"), PLAIN, select, function("entry", "() -> I64", body), *publish_as("entry"), exported]
    changed = apply(client, work, 0, "consumer", edits)
    package, report = publish(client, changed)
    entry = changed["identities"]["entry"]
    uri = f"llmlang://snapshot/{package['snapshot_id']}/object/functions/{entry}"
    node = read_object(client, uri)
    observed = {edge["uri"].split("/")[-1] for edge in node["outgoing"] if edge["relation"] == "Callee"}
    return package, report, entry, observed


def build(client, package, optimize, succeeds=True):
    return client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": PLAN["target"],
                                         "artifact_kind": "c_shared", "optimize": optimize}, succeeds=succeeds)


def observe(client, package, amount):
    # Independently model the approved invariant, refused debit, offsetting changes and single owner transfer.
    initial = [9, 4]
    revised = [initial[0] - amount, initial[1] + amount]
    expected = initial + initial + revised + revised + revised[:1]
    rows = []
    for optimize in PLAN["optimize"]:
        artifact = Path(build(client, package, optimize)["artifact"])
        try:
            probe = ctypes.CDLL(str(artifact)).llmlang_c_witness
            probe.argtypes = []
            probe.restype = ctypes.c_int64
            packed = probe()
            assert 0 <= packed < 16**len(expected), packed
            observed = [(packed >> (4 * point)) & 15 for point in range(len(expected))]
            assert observed == expected, observed
            rows.append({"optimize": optimize, "artifact_sha256": sha(artifact), "observed": observed})
        finally:
            artifact.unlink()
    return rows


def control(client, name, provider, body, label):
    published, _, _, _ = consumer(client, name, provider, body, "refuse_" + label)
    error = build(client, published, False, succeeds=False)
    text = error["message"]
    diagnostic = re.findall(r"^error\[(E\d+)\]: (.+)$", text, re.MULTILINE)
    assert diagnostic and error["code"] == "BuildFailed", error
    expected = "E0308" if label == "wrong_mapping" else "E0382"
    assert diagnostic[0][0] == expected, error
    references = sorted({line.strip() for line in text.splitlines()
                         if "borrow of moved value" in line
                         or (("expected" in line or "found" in line) and "Region<" in line)})
    return {"code": error["code"], "compiler_errors": diagnostic, "witnesses": references}


def report_scope(report):
    return {"status": report["status"], "primitive_boundaries": report.get("primitive_boundaries", []),
            "state_mutation_checks": report.get("state_mutation_checks", [])}


def experiment(client, tag, layout):
    name, ids, mapping, providers, admission_refusals, signatures = provider(client, tag, layout)
    body = consumer_source(name, ids, layout, mapping)
    evidence = {"pins": {key: ids[key] for key in ("domain", "record")}, "mapping": mapping,
                "authoring_refusals": admission_refusals, "signature_pins": signatures, "provider_arms": {}}
    for package, identities, provider_report in providers:
        chosen = package["version"]
        full, report, entry, edges = consumer(client, name, package, body, "v" + chosen)
        assert edges == set(identities.values()), (edges, identities)
        evidence["provider_arms"][chosen] = {"provider_snapshot": package["snapshot_id"], "consumer_snapshot": full["snapshot_id"],
                                              "provider_verify": report_scope(provider_report), "verify": report_scope(report),
                                              "providers": identities, "caller": entry,
                                              "runs": observe(client, full, PLAN["provider_versions"][chosen])}
    last, _, _ = providers[-1]
    altered = {
        "old_owner": body.replace(f"{name}::source_balance(&transferred)", f"{name}::source_balance(&owner)"),
        "terminal_owner": body.replace("return initial_src", f"let invalid = {name}::source_balance(&transferred); return initial_src"),
        "wrong_mapping": body.replace(admission(name, ids, layout, mapping),
                                      admission(name, ids, layout, mapping, reverse=True)),
    }
    assert all(source != body for source in altered.values())
    evidence["native_refusals"] = {label: control(client, name, last, source, label)
                                   for label, source in altered.items()}
    return evidence


def main():
    binary = os.environ["LLMLANG_SERVER_RESEARCH"]
    assert sha(binary) == PLAN["server_sha256"]
    result = {"server_sha256": sha(binary),
              "rustc": subprocess.check_output([os.environ.get("RUSTC", "rustc"), "--version"], text=True).strip()}
    with TemporaryDirectory(prefix="managed-receiver-handoff-") as scratch:
        try:
            with server(binary, Path(scratch)) as client:
                result["layouts"] = {key: experiment(client, key, fixture)
                                     for key, fixture in PLAN["representations"].items()}
        finally:
            shutdown_suite_daemons()
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

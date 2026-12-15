"""Replay a shipped balance-transfer edge through unified HTTP MCP replacement."""

import argparse
import itertools
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session


EXAMPLE = DRAFT / "examples/0010-balance-transfer"
CALLER = "3f1cb476211d4d615cc7407fad48364c796fc0c7a4db50c03d2ca97fab13acd4"
CALLEE = "4265de94a835a9225e386969cd7fa421dd10c36117eb39ed4e6b01aca102f613"
PROVIDER = "balance_helper"
CONSUMER = "balance_replay"
API = f"{PROVIDER}.transfer"
BUILD = {"target": "linux-x86_64", "package_name": CONSUMER}


def archived(table):
    return json.loads((EXAMPLE / f"{table}.json").read_bytes())


def original_edge():
    functions = {row["implHash"]: row for row in archived("functions")}
    caller, callee = functions[CALLER], functions[CALLEE]
    assert caller["functionSignatureHash"] == callee["functionSignatureHash"]
    signature, = (row["functionSignatureContent"] for row in archived("function_signatures")
                  if row["functionSignatureHash"] == caller["functionSignatureHash"])
    contract = callee["providedContractHash"]
    edge, = (row for row in archived("verification_obligations") if row.get("callerImplHash") == CALLER)
    assert (edge["calleeImplHash"], edge["callerRequiredContractHash"]) == (CALLEE, contract)
    contracts = []
    for identifier, identity in (("balance", contract), ("caller", caller["providedContractHash"])):
        rules = [dict(kind=row["kind"], predicate=row["predicate"]["expression"]) for row in archived("contract_rules")
                 if row["contractHash"] == identity]
        assert len(rules) == (3 if identifier == "balance" else 2)
        contracts.append({"op": "put_contract", "id": identifier, "rules": rules})
    old_call = f'call("{CALLEE}", "{contract}", source, destination, amount, recipient)'
    assert caller["canonicalBody"].count(old_call) == 1
    return signature, contract, contracts, caller["canonicalBody"], callee["canonicalBody"], old_call


def function(signature, contract, body, name="transfer"):
    return {"op": "put_function", "id": name, "signature": signature,
            "provided_contract": contract, "canonical_body": body}


def interface(name, signature, contract):
    return {"op": "put_interface", "id": "api", "name": name, "signature": signature,
            "public_contract": contract}


def bind(api, implementation, *, expected=None):
    return {"op": "bind", "interface": api, "implementation": implementation,
            "expected_implementation": expected}


def slot(version):
    return {"op": "put_import", "type": "native_package", "library": PROVIDER, "version": version}


def native_observations(work, label, build, *, unified):
    name = f"{CONSUMER}.transfer"
    symbol = build["exports"][name]
    value = f"llmlang_native::{symbol}(source, destination, amount, recipient)"
    if unified:
        value += ".unwrap()"
    data = [0, 1, 2, 30, 50, 100, 2**64 - 2, 2**64 - 1]
    cases = []
    for source, destination, amount, recipient in itertools.product(data, data, data, (False, True)):
        expected = destination if recipient else source
        if amount <= source and destination + amount < 2**64:
            expected = destination + amount if recipient else source - amount
        cases.append(f"({source}u64,{destination}u64,{amount}u64,{str(recipient).lower()},{expected}u64)")
    source_file = work / f"{label}.rs"
    source_file.write_text(f"""fn main() {{
    for (source, destination, amount, recipient, expected) in [{','.join(cases)}] {{
        assert_eq!({value}, expected);
    }}
}}
""", encoding="utf-8")
    executable = work / label
    compiled = subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", str(source_file),
                               "--extern", f"llmlang_native={build['artifact']}", "-o", str(executable)],
                              timeout=60, capture_output=True)
    assert compiled.returncode == 0, compiled.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)
    return len(cases)


def historical(client, data, work):
    signature, contract, contracts, caller, provider, _ = data
    workspace = client.call("create_package", {"name": CONSUMER, "language_version": "2.5.8.1.1"})
    api = interface(f"{CONSUMER}.transfer", signature, local("caller"))
    del api["signature"]
    staged = apply(client, workspace, "historical", *contracts,
                   function(signature, local("balance"), provider, "provider"),
                   function(signature, local("caller"), caller), api, bind(local("api"), local("transfer")),
                   {"op": "set_version", "version": "1", "expected_version": None})
    assert staged["identities"]["provider"] == CALLEE and staged["identities"]["transfer"] == CALLER
    assert staged["identities"]["balance"] == contract
    verify(client, staged)
    published = client.call("commit_workspace", scope(staged))
    for level in (0, 3):
        build = client.call("build_package", {"target": BUILD["target"],
                            "snapshot_id": published["snapshot_id"], "optimize": bool(level)})
        native_observations(work, f"historical_{level}", build, unified=True)


def check_replacement(client, data, work):
    signature, contract, contracts, caller, provider, old_call = data
    required = interface(API, signature, local("balance"))
    initial = apply(client, create(client, PROVIDER), "provider", contracts[0], required,
                    function(signature, local("balance"), provider), bind(local("api"), local("transfer")))
    assert initial["identities"]["balance"] == contract
    old = publish(client, initial)
    imported = apply(client, create(client, CONSUMER), "require", *contracts, required,
                     slot(old["version_hash"]))
    source = caller.replace(old_call, f"{PROVIDER}::transfer(source, destination, amount, recipient)")
    caller_contract = imported["identities"]["caller"]
    selected = apply(client, imported, "caller", function(signature, caller_contract, source),
                     interface(f"{CONSUMER}.transfer", signature, caller_contract),
                     bind(local("api"), local("transfer")))
    before = verify(client, selected)
    previous = publish(client, selected)
    old_build = client.call("build_package", BUILD)
    native_observations(work, "unified_before", old_build, unified=True)
    unguarded = client.call("open_workspace", {"package_name": CONSUMER})
    unguarded = apply(client, unguarded, "bypass-zero-guard",
                      function(signature, caller_contract,
                               f"{{ return {PROVIDER}::transfer(source, destination, amount, recipient); }}"),
                      bind(selected["identities"]["api"], local("transfer"),
                           expected=selected["identities"]["transfer"]))
    refusal = client.call("commit_workspace", scope(unguarded), succeeds=False)
    assert refusal["code"] == "VerificationFailed", refusal

    open_provider = client.call("open_workspace", {"package_name": PROVIDER})
    alternate = provider.replace("if amount > source", "if amount == 0u64 {\n"
                                 "        if recipient { return destination; }\n"
                                 "        return source;\n    }\n    if amount > source")
    assert alternate != provider
    updated = apply(client, open_provider, "replace",
                    function(signature, contract, alternate),
                    bind(initial["identities"]["api"], local("transfer"),
                         expected=initial["identities"]["transfer"]))
    replacement = publish(client, updated)
    assert replacement["version_hash"] != old["version_hash"]

    open_consumer = client.call("open_workspace", {"package_name": CONSUMER})
    retargeted = apply(client, open_consumer, "repin", slot(replacement["version_hash"]))
    after = verify(client, retargeted)
    def linux_resolution(report):
        rows = report["dependency_upgrade"]["checks"]
        resolved, = (row for row in rows if row["target"] == {"arch": "x86_64", "os": "linux"})
        return resolved

    first = linux_resolution(before)
    second = linux_resolution(after)
    assert first["caller_impl_hash"] == second["caller_impl_hash"] == selected["identities"]["transfer"]
    assert first["candidate_contract_hash"] == second["candidate_contract_hash"] == contract
    assert first["impl_hash"] == initial["identities"]["transfer"]
    assert second["impl_hash"] == updated["identities"]["transfer"] != first["impl_hash"]
    assert first["implementation_proof"]["query_hash"] != second["implementation_proof"]["query_hash"]
    caller_proof, = after["report"]["report"]["checks"]
    assert caller_proof["modular_query_hash"] == before["report"]["report"]["checks"][0]["modular_query_hash"]
    assert caller_proof["body_procedure"] in caller_proof["reused_procedures"]
    switched = publish(client, retargeted)
    assert switched["version_hash"] == previous["version_hash"]
    assert switched["imports"] == {f"{PROVIDER}:native_package": replacement["version_hash"]}

    active_consumer = client.call("open_workspace", {"package_name": CONSUMER})
    wrong_pin = client.call("apply_change_set", {
        **scope(active_consumer), "idempotency_key": "old-pin", "operations": [slot(old["version_hash"])],
    }, succeeds=False)
    assert wrong_pin["code"] == "MissingDependency" and old["version_hash"] in wrong_pin["message"], wrong_pin
    assert client.call("inspect_workspace", {
        "workspace_id": active_consumer["workspace_id"],
    })["revision"] == active_consumer["revision"]

    stale = client.call("build_package", {
        **BUILD, "expected_build_inputs": old_build["build_inputs"],
    }, succeeds=False)
    assert stale["code"] == "MissingDependency", stale
    counts = []
    receipts = {}
    for level in (0, 3):
        built = client.call("build_package", {**BUILD, "optimize": bool(level)})
        inputs = built["build_inputs"]
        assert inputs["imports"] == switched["imports"]
        assert inputs["version_hash"] == switched["version_hash"]
        assert inputs["generated_source_sha256"] != old_build["build_inputs"]["generated_source_sha256"]
        receipts[level] = inputs
        counts.append(native_observations(work, f"unified_{level}", built, unified=True))

    active = client.call("open_workspace", {"package_name": PROVIDER})
    bad = apply(client, active, "bad-predicate", function(signature, contract, "{ return 0u64; }"),
                bind(initial["identities"]["api"], local("transfer"),
                     expected=updated["identities"]["transfer"]))
    refusal = client.call("commit_workspace", scope(bad), succeeds=False)
    assert refusal["code"] == "VerificationFailed", refusal
    active = client.call("build_package", {"package_name": PROVIDER, "target": BUILD["target"],
                                           "expected_version_hash": replacement["version_hash"]})
    assert active["exports"][API] == "llmlang_source_" + updated["identities"]["transfer"]
    preserved = client.call("build_package", {**BUILD, "expected_version_hash": switched["version_hash"],
                                              "expected_imports": switched["imports"]})
    assert preserved["build_inputs"]["imports"] == switched["imports"]
    evidence = {"provider_before": old["version_hash"], "provider_after": replacement["version_hash"],
                "provider_proof_before": first["implementation_proof"]["query_hash"],
                "provider_proof_after": second["implementation_proof"]["query_hash"],
                "consumer_version": switched["version_hash"], "consumer_impl": second["caller_impl_hash"],
                "consumer_proof": caller_proof["modular_query_hash"],
                "contract": contract, "cases_per_build": counts[0]}
    return evidence, (replacement, switched), receipts


def replay_cold(client, publications, receipts, work):
    assert client.call("inspect_spg", {})["packages"] == []
    for package in publications:
        restored = client.call("import_package", {"path": package["package_path"]})
        for key in ("package_name", "version_hash", "imports"):
            assert restored[key] == package[key]
    for level, receipt in receipts.items():
        built = client.call("build_package", {
            **BUILD, "optimize": bool(level), "expected_build_inputs": receipt,
        })
        assert built["build_inputs"] == receipt
        native_observations(work, f"cold_{level}", built, unified=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    binary = args.server.resolve(strict=True)
    with TemporaryDirectory(prefix="llmlang-unified-balance-") as directory:
        work = Path(directory)
        data = original_edge()
        with session(binary, work / "historical", args.state_store) as client:
            historical(client, data, work)
        with session(binary, work / "unified", args.state_store) as client:
            evidence, packages, receipts = check_replacement(client, data, work)
        cold_store = "sqlite" if args.state_store == "file" else "file"
        with session(binary, work / "cold", cold_store) as client:
            replay_cold(client, packages, receipts, work)
        print(json.dumps(evidence, sort_keys=True))


if __name__ == "__main__":
    main()

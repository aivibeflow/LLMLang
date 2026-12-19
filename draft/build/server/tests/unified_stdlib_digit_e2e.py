"""Regenerate one active stdlib leaf and call it through the unified Linux profile."""

import argparse
from pathlib import Path
import os
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session


TARGET = "linux-x86_64"
LINUX = {"arch": "x86_64", "os": "linux"}
PROVIDER = "stdlib"
INTERFACE = "stdlib.is_ascii_digit"
CONSUMER = "stdlib_digit_consumer"
BUILD = {"package_name": CONSUMER, "target": TARGET}
SNAPSHOT = "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f"
HISTORICAL_VERSION = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1"
HISTORICAL_IMPL = "47ab10b8cff94ecf988b54577a39325444b33868d407a5f70ab7ca49c2966e6e"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}


def historical_leaf(client):
    packages = DRAFT / "packages"
    for name in ("builtin", "syscalls", "darwin_io"):
        client.call("import_package", {"path": str(packages / name)})
    imported = client.call("import_package", {"path": str(packages / PROVIDER)})
    assert imported["snapshot_id"] == SNAPSHOT and imported["version"] == "0.9.42", imported
    graph = client.call("inspect_spg", {"snapshot_id": SNAPSHOT, "mode": "raw"})
    assert graph["name"] == PROVIDER and graph["version"] == "0.9.42", graph["manifest"]
    tables = graph["tables"]
    public, = (row for row in tables["interfaces"].values() if row["name"] == INTERFACE)
    binding, = (row for row in tables["bindings"].values()
                if row["interfaceHash"] == public["interfaceHash"]
                and row["versionHash"] == HISTORICAL_VERSION)
    assert (binding["arch"], binding["os"], binding["implHash"]) == ("", "", HISTORICAL_IMPL), binding
    implementation = tables["functions"][HISTORICAL_IMPL]
    contract = implementation["providedContractHash"]
    assert public["publicContractHash"] == contract
    assert tables["contracts"][contract]["contractKind"] == "function"
    assert not any(rule["contractHash"] == contract for rule in tables["contract_rules"].values())
    signature = tables["function_signatures"][implementation["functionSignatureHash"]]["functionSignatureContent"]
    assert signature == "(value: U8) -> Bool"
    return signature, implementation["canonicalBody"], contract


def public_interface(identifier, name, signature, contract=None):
    return {"op": "put_interface", "id": identifier, "name": name,
            "signature": signature, "public_contract": contract or local("plain")}


def publish_leaf(client, signature, body, historical_contract):
    # Translate only the pinned predicate's short-circuit evaluation
    # into the if and return statements allowed by the scalar frontend.
    pair = re.fullmatch(r"{ (value >= \d+u8) && (value <= \d+u8) }", body)
    assert pair, body
    first, second = pair.groups()
    body = f"{{ if {first} {{ return {second}; }} return false; }}"
    workspace = apply(
        client, create(client, PROVIDER), "regenerate-active-digit-leaf", PLAIN,
        {"op": "put_function", "id": "digit", "signature": signature,
         "canonical_body": body, "provided_contract": local("plain")},
        public_interface("api", INTERFACE, signature),
        {"op": "bind", "interface": local("api"), "implementation": local("digit"),
         "expected_implementation": None},
    )
    assert workspace["identities"]["plain"] == historical_contract
    assert workspace["identities"]["digit"] != HISTORICAL_IMPL
    verified = verify(client, workspace)
    assert verified["publication_projection"]["projection"]["imports"] == [], verified
    return publish(client, workspace), workspace["identities"]


def slot(version):
    return {"op": "put_import", "library": PROVIDER, "type": "native_package",
            "version": version}


def publish_caller(client, signature, provider):
    requirements = apply(
        client, create(client, CONSUMER), "retain-stdlib-digit-requirement", PLAIN,
        slot(provider["version_hash"]), public_interface("required", INTERFACE, signature),
    )
    contract = requirements["identities"]["plain"]
    workspace = apply(
        client, requirements, "bind-active-stdlib-digit",
        {"op": "put_function", "id": "check", "signature": signature,
         "canonical_body": "{ return stdlib::is_ascii_digit(value); }",
         "provided_contract": contract, **LINUX},
        public_interface("api", f"{CONSUMER}.check", signature, contract),
        {"op": "bind", "interface": local("api"), "implementation": local("check"),
         "expected_implementation": None, **LINUX},
    )
    assert verify(client, workspace)["report"]["ok"]
    return publish(client, workspace), workspace["identities"]


def check_wrong_pin(client, expected):
    workspace = client.call("open_workspace", {"package_name": CONSUMER})
    rejected = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "pin-the-historical-version",
        "operations": [slot(HISTORICAL_VERSION)],
    }, succeeds=False)
    assert rejected["code"] == "MissingDependency", rejected
    assert HISTORICAL_VERSION in rejected["message"] and expected in rejected["message"], rejected
    failed, = rejected["verification"]["dependency_upgrade"]["failures"]
    assert failed["qualified_interface"] == INTERFACE and failed["target"] == LINUX, failed
    assert failed["candidate_version"] == HISTORICAL_VERSION and failed["active_version"] == expected, failed
    after = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    assert after["revision"] == workspace["revision"], after


def check_restored_call(client, provider, provider_ids, consumer, consumer_ids, inputs):
    graph = client.call("inspect_spg", {"package_name": CONSUMER, "mode": "raw"})
    caller = graph["tables"]["functions"][consumer_ids["check"]]
    assert caller["canonicalTextVersion"] == 1
    call = caller["semanticBody"]["body"]["statements"][0]["value"]
    assert call["kind"] == "package_call", call
    reference = call["reference"]
    assert reference["package_slot"] == PROVIDER and reference["qualified_interface"] == INTERFACE, call
    assert reference["required_interface_hash"] == provider_ids["api"], call
    assert reference["required_contract_hash"] == provider_ids["plain"], call
    assert call["arguments"] == [{"kind": "binding", "id": 0}], call

    workspace = client.call("open_workspace", {"package_name": CONSUMER})
    resolution, = verify(client, workspace)["dependency_upgrade"]["checks"]
    assert resolution["caller_impl_hash"] == consumer_ids["check"], resolution
    assert resolution["qualified_interface"] == INTERFACE, resolution
    assert resolution["candidate_version"] == provider["version_hash"], resolution
    assert resolution["impl_hash"] == provider_ids["digit"], resolution

    assert inputs["version_hash"] == consumer["version_hash"], inputs
    assert inputs["imports"] == {f"{PROVIDER}:native_package": provider["version_hash"]}, inputs
    assert inputs["resolved_dependencies"] == [{
        "importer": CONSUMER, "library": PROVIDER,
        "version_hash": provider["version_hash"], "imports": {},
    }], inputs
    assert inputs["native_resolutions"] == [], inputs
    stale = client.call("build_package", {
        **BUILD, "expected_imports": {f"{PROVIDER}:native_package": HISTORICAL_VERSION},
    }, succeeds=False)
    assert stale["code"] == "MissingDependency" and "recorded build inputs" in stale["message"], stale
    replay = client.call("build_package", {**BUILD, "expected_build_inputs": inputs})
    assert replay["build_inputs"] == inputs
    return replay


def observe(work, built, name):
    work.mkdir()
    symbol = built["exports"][name]
    expected = 'b"0123456789".contains(&value)'
    actual = f"llmlang_native::{symbol}(value)"
    if "build_inputs" in built:
        # The unified Rust export carries the ordinary checked result.
        expected = f"Some({expected})"
        actual += ".ok()"
    source = work / "digit_check.rs"
    source.write_text(f"""
fn main() {{
    for value in 0..=u8::MAX {{
        assert_eq!({actual}, {expected}, "byte {{value}}");
    }}
}}
""", encoding="utf-8")
    probe = work / "digit_check"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021",
                    "--extern", f"llmlang_native={built['artifact']}", source, "-o", probe],
                   check=True, timeout=30)
    subprocess.run([probe], check=True, timeout=10)


def exercise(binary, store):
    with TemporaryDirectory(prefix="llmlang-unified-stdlib-digit-") as directory:
        root = Path(directory)
        with session(binary, root / "historical", store) as client:
            leaf = historical_leaf(client)
            source = client.call("build_package", {"snapshot_id": SNAPSHOT, "target": TARGET})
            observe(root / "historical-probe", source, INTERFACE)

        with session(binary, root / "author", store) as client:
            provider, provider_ids = publish_leaf(client, *leaf)
            consumer, consumer_ids = publish_caller(client, leaf[0], provider)
            inputs = client.call("build_package", BUILD)["build_inputs"]
            for publication in (provider, consumer):
                source = Path(publication["package_path"])
                assert (source / "manifest.pb").is_file() and not list(source.glob("*.json"))
                shutil.copytree(source, root / publication["package_name"])
            check_wrong_pin(client, provider["version_hash"])

        with session(binary, root / "historical", store) as client:
            refused = client.call("import_package", {"path": str(root / CONSUMER)}, succeeds=False)
            assert refused["code"] == "MissingDependency", refused
            assert provider["version_hash"] in refused["message"] and PROVIDER in refused["message"], refused
            catalog = client.call("inspect_spg", {})["packages"]
            assert any(row.get("snapshot_id") == SNAPSHOT for row in catalog), catalog

        # The receipt crosses into the other storage backend with only the
        # exported Protobuf packages. No authored state or artifact is reused.
        replay_store = "sqlite" if store == "file" else "file"
        with session(binary, root / "cold", replay_store) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            for publication in (provider, consumer):
                restored = client.call("import_package", {"path": str(root / publication["package_name"])})
                for key in ("package_name", "version_hash", "imports"):
                    assert restored[key] == publication[key], restored
            built = check_restored_call(client, provider, provider_ids, consumer, consumer_ids, inputs)
            observe(root / "unified-probe", built, f"{CONSUMER}.check")

        print(f"{INTERFACE} from {HISTORICAL_IMPL}")
        print(f"provider {provider['version_hash']}, consumer {consumer['version_hash']}")
        print(f"Exact {store} to {replay_store} replay matched all 256 bytes; wrong and legacy-only pins refused")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    exercise(args.server.resolve(strict=True), args.state_store)

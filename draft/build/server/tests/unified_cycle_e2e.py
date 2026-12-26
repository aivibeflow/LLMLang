"""Exercise unified publication through two HTTP MCP daemons. Pass a conformance binary."""

import argparse
from contextlib import closing
from pathlib import Path
import re
import sqlite3
import subprocess
from tempfile import TemporaryDirectory
from urllib.parse import quote

from mcp_e2e import local, read_object, scope
from unified_duplicates_e2e import candidates, create, session


def apply(client, workspace, key, *operations):
    return client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": key, "operations": operations,
    })


def entry(package, name, signature, body, contract):
    return [
        {"op": "put_function", "id": name, "signature": signature,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "entry", "name": f"{package}.{name}",
         "signature": signature, "public_contract": contract},
        {"op": "bind", "interface": local("entry"), "implementation": local(name),
         "expected_implementation": None},
        {"op": "set_entry_point", "implementation": local(name), "expected_implementation": None},
    ]


def verify(client, workspace):
    verified = client.call("verify_workspace", scope(workspace))
    assert verified["report"]["ok"], verified
    return verified


def publish(client, workspace):
    committed = client.call("commit_workspace", scope(workspace))
    assert "snapshot_id" not in committed and committed["package_name"], committed
    assert re.fullmatch("[0-9a-f]{64}", committed["version_hash"]), committed
    assert isinstance(committed["imports"], dict), committed
    return committed


def author(client):
    provider, consumer = "unified_provider", "unified_mcp_cycle"
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    version = {"op": "set_version", "version": "1", "expected_version": None}
    staged = apply(client, create(client, provider), "provider", version, plain,
                   *entry(provider, "value", "() -> I32", "{ return 2i32; }", local("plain")))
    verify(client, staged)
    published = publish(client, staged)

    slot = {"library": provider, "type": "native_package"}
    add = {"op": "put_function", "signature": "(a: I32, b: I32) -> I32",
           "canonical_body": "{ let sum = a + b; return sum; }"}
    staged = apply(
        client, create(client, consumer), "callee", version, plain,
        {"op": "put_import", **slot},
        {"op": "put_interface", "id": "required", "name": f"{provider}.value",
         "signature": "() -> I32", "public_contract": local("plain")},
        {"op": "put_contract", "id": "sum", "rules": [
            {"kind": "requires", "predicate": "a >= 0"},
            {"kind": "requires", "predicate": "b >= 0"},
            {"kind": "ensures", "predicate": "result == a + b"},
            {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
        ]},
        {**add, "id": "add", "provided_contract": local("plain")},
    )
    ids = staged["identities"]
    body = ('{ let n = unified_provider::value(); '
            f'return call("{ids["add"]}", "{ids["plain"]}", n, 1i32); }}')
    caller = apply(client, staged, "caller",
                   *entry(consumer, "main", "() -> ExitStatus", body, ids["plain"]))
    verified = verify(client, caller)
    assert verified["changed_package_pins"] == {
        "available": True, "added": [provider], "removed": [], "changed": [],
    }
    error = client.call("commit_workspace", scope(caller), succeeds=False)
    assert error["code"] == "ValidationFailed", error
    assert "published native package import has no selected version" in error["message"], error
    catalog = client.call("inspect_spg", {})["packages"]
    assert [row["name"] for row in catalog] == [provider], catalog

    pinned = apply(client, caller, "pin",
                   {"op": "put_import", **slot, "version": published["version_hash"]})
    twin = apply(client, pinned, "duplicate", {
        **add, "id": "twin", "arch": "x86_64", "os": "linux", "provided_contract": ids["sum"],
    })
    assert twin["identities"]["twin"] != ids["add"]
    candidates(twin, {ids["add"]: "incompatible"})
    verified = verify(client, twin)
    assert verified["report"]["report"]["status"] == "VERIFIED", verified
    assert verified["publication_projection"]["projection"]["imports"] == [slot]
    return published, publish(client, twin)


def check_publication_links(client, package):
    name, version = package["package_name"], package["version_hash"]
    result = client.call("inspect_spg", {"package_name": name, "include_record_graph": True})
    assert result["version_hash"] == version and result["imports"] == package["imports"]
    assert all("snapshot_id" not in row for table in result["record_graph"]["dependency_records"].values()
               for row in table.values())
    levels = {row["package"]: row["package_level"] for row in result["call_graph"]["nodes"]}
    assert levels[name] == 1, levels
    manifest = result["tables"]["versions"][version]["selectedManifest"]
    # The unbound target twin and the provider's implementation stay
    # outside this version even though they are available during linking.
    assert len(manifest["implementations"]) == 2 and len(result["tables"]["functions"]) == 3
    expected = {("functions", key) for key in manifest["implementations"]}
    expected.update(("interfaces", key) for key in manifest["interfaces"])
    expected.update(("contracts", request["contract_hash"]) for request in manifest["contract_requests"])
    expected.update(("bindings", key) for key in result["tables"]["bindings"])
    expected.add(("imports", "unified_provider:native_package"))
    links = [edge for edge in result["record_graph"]["edges"] if edge["relation"] == "SelectedMember"]
    assert all(edge["source"] == {"table": "versions", "key": version} for edge in links)
    assert sorted((e["target"]["table"], e["target"]["key"]) for e in links) == sorted(expected)

    objects = f"llmlang://package/{name}/object"
    uri = f"{objects}/versions/{version}"
    published = read_object(client, uri)
    uris = sorted(f"{objects}/{table}/{quote(key, safe='')}" for table, key in expected)
    assert sorted(e["uri"] for e in published["outgoing"] if e["relation"] == "SelectedMember") == uris
    for member in uris:
        incoming = read_object(client, member)["incoming"]
        assert [e["uri"] for e in incoming if e["relation"] == "SelectedMember"] == [uri]


def check_storage(state, store, *packages):
    # StoredValue.object is field 9 with the boolean marker true.
    marker = b"\x48\x01"
    assert not (state / "state.json").exists()
    if store == "file":
        payload = (state / "state.pb").read_bytes()
    else:
        with closing(sqlite3.connect((state / "state.sqlite3").as_uri() + "?mode=ro", uri=True)) as db:
            payload, = db.execute("SELECT payload FROM server_state WHERE key = 'state'").fetchone()
    assert payload.startswith(marker)
    for package in packages:
        folder = Path(package["package_path"])
        assert (folder / "package.pb").read_bytes().startswith(marker)
        assert (folder / "manifest.pb").is_file() and len(list(folder.glob("*.index.pb"))) == 17
        assert not list(folder.glob("*.json"))


def exercise(binary, store="file"):
    with TemporaryDirectory() as source, TemporaryDirectory() as destination:
        with session(binary, Path(source), store) as client:
            provider, consumer = author(client)
            request = {"package_name": consumer["package_name"], "target": "linux-x86_64"}
            inputs = client.call("build_package", request)["build_inputs"]
            assert {binding["package_name"] for binding in inputs["bindings"]} == {
                consumer["package_name"], provider["package_name"],
            }
        check_storage(Path(source), store, provider, consumer)
        with session(binary, Path(destination), store) as client:
            for package in (provider, consumer):
                imported = client.call("import_package", {"path": package["package_path"]})
                assert "snapshot_id" not in imported
                assert all(imported[key] == package[key] for key in ("package_name", "version_hash", "imports"))
            name = consumer["package_name"]
            check_publication_links(client, consumer)
            rows = client.call("inspect_spg", {"package_name": name, "table": "imports"})
            assert rows["tables"]["imports"] == {"unified_provider:native_package": {
                "library": "unified_provider", "type": "native_package", "version": provider["version_hash"],
            }}, rows
            built = client.call("build_package", {**request, "expected_build_inputs": inputs})
            assert built["build_inputs"] == inputs
            assert built["resolved_dependencies"] == [{
                "importer": name, "library": "unified_provider",
                "version_hash": provider["version_hash"], "imports": provider["imports"],
            }], built
            run = subprocess.run([built["artifact"]], capture_output=True, timeout=10)
            assert run.returncode == 3 and not run.stdout, run


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    exercise(args.binary.resolve(), args.state_store)
    print("Unified HTTP MCP cycle passed with exact provider resolution and exit status 3.")

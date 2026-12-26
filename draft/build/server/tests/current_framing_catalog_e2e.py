"""Restore the complete contracted Linux framing graph and refuse stale data over MCP."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from bootstrap_current_unified_regenerate import OPEN_STDLIB, OPEN_SYSCALLS
from bootstrap_spg_framing_e2e import check_framing
from framing_contract_pins import PINS
from framing_dispatch_graph import DIRECT, inventory
from unified_framing_dispatch_e2e import BUILD, FRAMING, graph_session
from unified_framing_vector_e2e import DRAFT, clean_git_package

CURRENT = DRAFT / "packages" / FRAMING
PROVIDERS = DRAFT / "packages/profiles/linux-framing"
FIXTURE = json.loads(Path(__file__).with_name("fixtures").joinpath("framing_readiness.json").read_bytes())
VERSIONS = {
    "builtin": "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc",
    "syscalls": OPEN_SYSCALLS,
    "stdlib": OPEN_STDLIB,
    FRAMING: FIXTURE["version"],
}
TARGET = {**BUILD, "package_name": FRAMING, "optimize": False}


def inspect(client, inputs):
    raw = client.call("inspect_spg", {"package_name": FRAMING, "include_record_graph": True})
    view = client.call("inspect_spg", {"package_name": FRAMING, "mode": "inline", "table": "functions"})
    assert raw["record_graph"]["edges"] and raw["call_graph"] == view["call_graph"]
    assert raw["version_hash"] == view["version_hash"] == FIXTURE["version"]
    assert raw["imports"] == {"stdlib:native_package": OPEN_STDLIB}
    tables = raw["tables"]
    rows = tables["functions"]
    check_source_identities(tables, inputs, archived_function_rows(CURRENT))
    old = inventory()
    assert len(rows) == len(PINS) == 55 and set(PINS.values()) == rows.keys()
    assert not set(old["functions"]).intersection(rows)
    assert {b["implHash"] for b in tables["bindings"].values()} == rows.keys()
    assert all(b["versionHash"] == FIXTURE["version"] for b in tables["bindings"].values())
    for key, pair in FIXTURE["rows"].items():
        assert pair["original"]["implHash"] in old["functions"]
        assert all(rows[PINS[key]][k] == v for k, v in pair["active"].items())
    graph = raw["record_graph"]
    external = graph["dependency_records"]
    edges = set()
    for edge in graph["edges"]:
        src, dst = edge["source"], edge["target"]
        for node in (src, dst):
            table, key = node["table"], node["key"]
            if key not in tables.get(table, {}):
                record = external[table][key]
                assert record["version_hash"] == VERSIONS[record["package"]]
        edges.add((src["table"], src["key"], edge["relation"], dst["table"], dst["key"]))
    calls = set()
    for pin, row in rows.items():
        assert ("functions", pin, "Signature", "function_signatures", row["functionSignatureHash"]) in edges
        assert ("functions", pin, "ProvidedContract", "contracts", row["providedContractHash"]) in edges
        inline = view["tables"]["functions"][pin]
        assert inline["named_text"]["text"] == row["canonicalBody"]
        assert inline["canonical_body"] == row["semanticBody"]
        for target, contract in DIRECT.findall(row["canonicalBody"]):
            assert rows[target]["providedContractHash"] == contract
            calls.add((pin, target, contract))
    resolved = {(r["callerImplHash"], r["calleeImplHash"], r["callerRequiredContractHash"])
                for r in tables["verification_obligations"].values() if r["kind"] == "call_compatibility"}
    assert resolved == {(e["caller"], e["callee"], e["required_contract_hash"])
                        for e in raw["call_graph"]["edges"] if e["caller"] in rows}
    for key, item in tables["verification_obligations"].items():
        if item["kind"] == "call_compatibility":
            for role, table, field in (("Caller", "functions", "callerImplHash"),
                                       ("Callee", "functions", "calleeImplHash"),
                                       ("RequiredContract", "contracts", "callerRequiredContractHash")):
                assert ("verification_obligations", key, role, table, item[field]) in edges
    assert len(resolved) == 147 and calls == {e for e in resolved if e[1] in rows}
    assert {(PINS[e["callerImplHash"][:4]], PINS[e["calleeImplHash"][:4]])
            for e in old["edges"] if e["calleeImplHash"] in old["functions"]} == {
                (src, dst) for src, dst, _ in calls}
    return tables


def reject_mutations(client, work, path):
    before = client.call("inspect_spg", {})["packages"]
    for name, change in (
        ("manifest.pb", lambda data: data + b"\x78\x01"),
        ("package.pb", lambda data: data.replace(PINS["2285"].encode(), PINS["4ed2"].encode())),
        ("functions.index.pb", lambda data: data[:-1] + bytes([data[-1] ^ 1])),
        ("verification_obligations.dump", lambda data: data[:8]),
        ("verification_runs.dump", lambda data: data[:-1]),
    ):
        bad = work / name / FRAMING
        shutil.copytree(path, bad)
        original = (path / name).read_bytes()
        changed = change(original)
        assert changed != original
        (bad / name).write_bytes(changed)
        if name == "verification_obligations.dump":
            (bad / "verification_obligations.index.pb").write_bytes(b"")
        error = client.call("import_package", {"path": str(bad)}, succeeds=False)
        print(name, error["code"], error["message"][:160], flush=True)
        assert client.call("inspect_spg", {})["packages"] == before


def drift(client, state, name, owners):
    """Every filtered raw response still describes the resolved call graph."""
    request = {"package_name": name}
    original = client.call("inspect_spg", request)
    for owner in owners:
        manifest = state / "packages" / owner / "@unified" / "manifest.pb"
        before = manifest.read_bytes()
        try:
            manifest.write_bytes(before + b"\x78\x01")
            for table in (None, "versions", "functions", "bindings", "imports",
                          "verification_obligations", "function_features"):
                query = dict(request, table=table) if table else request
                error = client.call("inspect_spg", query, succeeds=False)
                assert error["code"] == "ValidationFailed" and "live publication " + owner in error["message"], error
        finally:
            manifest.write_bytes(before)
        assert client.call("inspect_spg", request) == original


def check_inspection(server, default, work):
    for store in ("file", "sqlite"):
        state = work / store
        with graph_session(server, state, store) as client:
            for name in ("builtin", "syscalls"):
                restored = client.call("import_package", {"path": str(PROVIDERS / name)})
                assert restored["version_hash"] == VERSIONS[name]
        with graph_session(default, state, store) as client:
            drift(client, state, "syscalls", ("builtin", "syscalls"))
        print(store, "14 raw inspection refusals passed", flush=True)


def replay(server, default, work):
    paths = {name: clean_git_package(work / name, dict(package_name=name,
             package_path=CURRENT if name == FRAMING else PROVIDERS / name)) for name in VERSIONS}

    def restore(store):
        state = work / store
        with graph_session(server, state, store) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            for name, path in paths.items():
                if name == FRAMING:
                    reject_mutations(client, state.parent / ("bad-" + store), path)
                restored = client.call("import_package", {"path": str(path)})
                assert restored["version_hash"] == VERSIONS[name]
                print(store, name, restored["version_hash"], flush=True)
            built = client.call("build_package", dict(TARGET, expected_version_hash=FIXTURE["version"]))
            inputs = built["build_inputs"]
            assert inputs["generated_source_sha256"] == FIXTURE["generated_source_sha256"]
            assert built["verification_status"] == FIXTURE["build_verification"]
            assert {b["impl_hash"] for b in inputs["bindings"] if b["package_name"] == FRAMING} == set(PINS.values())
            tables = inspect(client, inputs)
            check_framing(built["artifact"], [path / "functions.dump"])
            stale = deepcopy(inputs)
            stale["imports"]["stdlib:native_package"] = OPEN_SYSCALLS
            error = client.call("build_package", dict(TARGET, expected_build_inputs=stale), succeeds=False)
            print(store, "stale receipt", error["code"], flush=True)
            assert client.call("build_package", dict(TARGET, expected_build_inputs=inputs))["build_inputs"] == inputs
        with graph_session(server, state, store) as client:
            assert inspect(client, inputs) == tables
            assert client.call("build_package", dict(TARGET, expected_build_inputs=inputs))["build_inputs"] == inputs
        with graph_session(default, state, store) as client:
            assert inspect(client, inputs) == tables
            drift(client, state, FRAMING, (FRAMING, "builtin"))
            error = client.call("build_package", TARGET, succeeds=False)
            assert error["code"] == "UnsupportedProfile" and "AG-3" in error["message"]
        print(store, "warm, reopened and default read-only checks passed", flush=True)
        return inputs, tables

    with ThreadPoolExecutor(max_workers=2) as pool:
        file, sqlite = pool.map(restore, ("file", "sqlite"))
    assert file == sqlite


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("conformance", type=Path)
    parser.add_argument("default", type=Path)
    parser.add_argument("--inspection-only", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    with TemporaryDirectory() as directory:
        check = check_inspection if args.inspection_only else replay
        check(args.conformance.resolve(strict=True), args.default.resolve(strict=True), Path(directory))

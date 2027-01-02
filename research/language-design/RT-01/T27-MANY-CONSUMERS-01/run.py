"""Replay exact role-sensitive pricing bindings for a frozen 36-consumer manifest."""

import argparse
from collections import Counter
import ctypes
import gzip
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import struct
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MANIFEST = HERE / "manifest.json"
T14 = HERE.parent / "T14-POLICY-CUTOVER-01/run.py"
POLICIES = runpy.run_path(str(T14))
PRICE = POLICIES["PRICE"]
ADAPTER = "t27_adapter"
UNRELATED = "t27_unrelated"
PRICING = "pricing"
POSITIVE = "1 <= gross <= 40000"
SIGNATURE = PRICE["REBATE_SIGNATURE"]
DOMAIN = PRICE["REBATE_DOMAIN"]


def digest(data):
    """Identify the frozen manifest, tool support and ordered outcome streams."""
    return sha256(data).hexdigest()


def local_names(value, prefix):
    """Give each declaration a separate local identity within a two-operation package."""
    if isinstance(value, list):
        return [local_names(element, prefix) for element in value]
    if isinstance(value, dict):
        return {key: f"{prefix}_{member}" if key in ("local", "id") else local_names(member, prefix)
                for key, member in value.items()}
    return value


def declare(client, package, version, operations, dependencies):
    """Submit multiple exact scalar operations and return their named production bindings."""
    workspace = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
    authored = [PRICE["edition"](version)]
    authored.extend({"op": "pin_dependency", "name": name, "version": selection, "expected_version": None}
                    for name, selection in dependencies.items())
    for name, signature, body, requires, ensures in operations:
        authored.extend(local_names(PRICE["declaration"](package, name, signature, body, requires, ensures), name))
    edited = PRICE["change"](client, workspace, f"{package}-{version}", authored)
    ids = edited["identities"]
    return edited, {name: {key: ids[f"{name}_{key}"] for key in ("function", "contract", "interface")}
                    for name, *_ in operations}


def publish(client, package, version, operations, dependencies, expected=None):
    """Verify and publish exact package calls or retain an attributable refusal."""
    staged, ids = declare(client, package, version, operations, dependencies)
    verification = client.call("verify_workspace", PRICE["scope"](staged))
    summary = verification["report"]["report"]
    status = summary["status"]
    if expected is None:
        assert status == "VERIFIED", (package, status, summary.get("diagnostic"))
    else:
        assert status in expected, (package, status, summary.get("diagnostic"))
    result = client.call("commit_workspace", PRICE["scope"](staged), succeeds=status == "VERIFIED")
    record = {"version": version, "ids": ids, "calls": summary.get("calls", []), "status": status}
    if status == "VERIFIED":
        assert PRICE["manifest"](result)["dependencies"] == dependencies
    else:
        assert result["code"] == "VerificationFailed"
        record["publication"] = result["code"]
    return result, record


def exact_call(ids, arguments="gross, member"):
    """Render a call to the explicit implementation and required contract."""
    return f'call("{ids["function"]}", "{ids["contract"]}", {arguments})'


def suppliers(client):
    """Publish the frozen independent supplier and both versions of the pricing supplier."""
    old, ids = PRICE["provider"](client, "positive_gross")
    old_record = {"version": old["version"], "ids": {"legacy": ids}}
    new, new_record = publish(client, PRICING, "5", (
        ("legacy", SIGNATURE, PRICE["helper_body"]("reference"), POSITIVE, PRICE["EXACT"]),
        ("current", SIGNATURE, POLICIES["NEW_SOURCE"], POSITIVE, POLICIES["NEW_CONTRACT"]),
    ), {})
    unrelated, unrelated_record = publish(client, UNRELATED, "1", (
        ("rebate", SIGNATURE, "{ return 0; }", DOMAIN, ("result == 0",)),
    ), {})
    return (old, old_record), (new, new_record), (unrelated, unrelated_record)


def adapter(client, package_version, provider):
    """Expose locally guarded legacy and current provider operations."""
    operations = tuple(
        (name, SIGNATURE, "{ if gross == 0 { return 0; } return " + exact_call(ids) + "; }", DOMAIN,
         POLICIES["NEW_CONTRACT"] if name == "current" else PRICE["EXACT"]) for name, ids in provider["ids"].items())
    node, record = publish(client, ADAPTER, package_version, operations, {PRICING: provider["version"]})
    for row in operations:
        name = row[0]
        require_edge(record, record["ids"][name], provider["ids"][name])
    return node, record


def require_edge(record, origin, target):
    """Check that exactly one direct call uses the expected implementation and premise."""
    calls = [row for row in record["calls"] if row["caller_impl_hash"] == origin["function"]]
    assert calls == [{"caller_impl_hash": origin["function"], "callee_impl_hash": target["function"],
                      "required_contract_hash": target["contract"]}], (record["version"], calls)


def relation(role, query):
    """Derive the frozen role-specific public contract without inspecting implementation names."""
    if role == "independent":
        return ("result == 0",) if query == "rebate" else ("result == gross",)
    source = POLICIES["NEW_CONTRACT"] if role == "live" else PRICE["EXACT"]
    return source if query == "rebate" else tuple(re.sub(r"\bresult\b", "(gross - result)", rule) for rule in source)


def consumer(client, row, selected, supplier, version, target_role, expected=None):
    """Author one frozen-manifest query over its selected exact supplier operation."""
    tag = row["package"]
    ids = selected["ids"][supplier]
    expression = exact_call(ids)
    result = expression if row["query"] == "rebate" else f"gross - {expression}"
    scope = UNRELATED if row["role"] == "independent" else ADAPTER
    operation = ("query", SIGNATURE, f"{{ return {result}; }}", DOMAIN, relation(target_role, row["query"]))
    package, record = publish(client, tag, version, (operation,), {scope: selected["version"]}, expected)
    if expected is None:
        require_edge(record, record["ids"]["query"], ids)
    return package, record


def selected_row(row, edition, old, new, unrelated):
    """Resolve policy operation from the manifest's role and selected generation."""
    if row["role"] == "independent":
        return unrelated, "rebate", "independent"
    if edition == "1" or row["role"] == "historical":
        return old if edition == "1" else new, "legacy", "historical"
    return new, "current", "live"


def create_consumers(client, rows, edition, old, new, unrelated, frozen):
    """Preserve independent snapshots exactly and rebuild each dependent query."""
    graph = {}
    for row in rows:
        name = row["package"]
        independent = row["role"] == "independent"
        if independent and frozen:
            graph[name] = frozen[name]
        else:
            node, operation, role = selected_row(row, edition, old, new, unrelated)
            graph[name] = consumer(client, row, node, operation, "1" if independent else edition, role)
    return graph


def probe_bundle(client, group, group_id, version, graph):
    """Publish one scalar C probe that routes to six actual consumer packages."""
    package = f"t27_probe_{group_id}"
    calls = [f"if which == {i} {{ return {exact_call(graph[row['package']][1]['ids']['query'])}; }}"
             for i, row in enumerate(group)]
    source = "{ " + " ".join(calls) + " return 0; }"
    deps = {row["package"]: graph[row["package"]][1]["version"] for row in group}
    signature = "(which: I64, gross: I64, member: Bool) -> I64"
    frozen, report = publish(client, package, version, (
        ("check", signature, source, DOMAIN + " and 0 <= which <= 5", ()),
    ), deps)
    calls = [entry for entry in report["calls"] if entry["caller_impl_hash"] == report["ids"]["check"]["function"]]
    expected = {(graph[tag][1]["ids"]["query"]["function"], graph[tag][1]["ids"]["query"]["contract"]) for tag in deps}
    actual = {(entry["callee_impl_hash"], entry["required_contract_hash"]) for entry in calls}
    assert actual == expected and len(calls) == len(actual)
    return package, frozen, {"recipient_packages": list(deps), "exact_edges": len(actual)}


def native(client, package, publication, optimize):
    """Load the grouped probe as a real compiled C ABI entry point."""
    built = client.call("build_package", {"snapshot_id": publication["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    function = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_{package}_check")
    function.argtypes = (ctypes.c_int64, ctypes.c_int64, ctypes.c_bool)
    function.restype = ctypes.c_int64
    return function


def wanted(row, edition, gross, member):
    """Independently calculate the business result from role, generation and query kind."""
    if row["role"] == "independent":
        rebate = 0
    else:
        threshold, ordinary = (1500, 150) if (edition, row["role"]) == ("2", "live") else (1000, 100)
        rebate = max(ordinary * (gross >= threshold), min(gross // 12, 250) * member)
    return rebate if row["query"] == "rebate" else gross - rebate


def examine(client, groups, probes, edition, optimize):
    """Enumerate every consumer's full domain and preserve its exact native stream."""
    observed = {}
    for group, (package, published, _) in zip(groups, probes, strict=True):
        actual = native(client, package, published, optimize)
        for which, row in enumerate(group):
            data = bytearray()
            for gross in range(40001):
                for member in (False, True):
                    found = actual(which, gross, member)
                    assert found == wanted(row, edition, gross, member), (row, edition, gross, member, found)
                    data.extend(struct.pack(">q", found))
            observed[row["package"]] = bytes(data)
    return observed


def route_gate(rows, staged, frozen, legacy, updated, unrelated):
    """Require an exact resolved role path and independently freeze unrelated snapshots."""
    wrong = []
    for row in rows:
        tag = row["package"]
        selected, operation, _ = selected_row(row, "2", legacy, updated, unrelated)
        record = staged[tag]
        if row["role"] == "independent":
            valid = record == frozen[tag]
        else:
            target = selected["ids"][operation]
            calls = [item for item in record["calls"] if item["caller_impl_hash"] == record["ids"]["query"]["function"]]
            valid = record["version"] == "2" and len(calls) == 1 and (
                calls[0]["callee_impl_hash"], calls[0]["required_contract_hash"]) == (target["function"], target["contract"])
        if not valid:
            wrong.append(tag)
    return wrong


def controls(client, rows, old, proposed, current, unrelated):
    """Check missed, swapped and unrelated paths and production refusal of incorrect client contracts."""
    live = next(row for row in rows if row["role"] == "live" and row["query"] == "rebate")
    historical = next(row for row in rows if row["role"] == "historical" and row["query"] == "rebate")
    free = next(row for row in rows if row["role"] == "independent")
    records = {tag: value[1] for tag, value in proposed.items()}
    previous = {tag: value[1] for tag, value in old.items()}
    assert not route_gate(rows, records, previous, None, current, unrelated)
    results = {}
    swapped = dict(records)
    for row, bad in ((live, "legacy"), (historical, "current")):
        _, refused = consumer(client, row, current, bad, "3", row["role"], {"REJECTED", "UNKNOWN"})
        tag = row["package"]
        swapped[tag] = records[tag] | {"calls": refused["calls"], "ids": refused["ids"]}
        results[tag] = refused
    assert set(route_gate(rows, swapped, previous, None, current, unrelated)) == {live["package"], historical["package"]}
    missed = records | {historical["package"]: previous[historical["package"]]}
    assert route_gate(rows, missed, previous, None, current, unrelated) == [historical["package"]]
    unrelated_edit = records | {free["package"]: records[free["package"]] | {"version": "2"}}
    assert route_gate(rows, unrelated_edit, previous, None, current, unrelated) == [free["package"]]
    return {"missed_historical": historical["package"], "unrelated_version_edit": free["package"],
            "switched_refusals": results}


def main():
    """Verify both generations, clean imports and exact role routes over all queries."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    manifest = json.loads(MANIFEST.read_bytes())
    assert Counter((row["role"], row["query"]) for row in manifest) == {
        (role, query): 6 for role in ("live", "historical", "independent") for query in ("rebate", "net")}
    assert len({row["package"] for row in manifest}) == len(manifest) == 36
    groups = [manifest[first:first + 6] for first in range(0, 36, 6)]
    with TemporaryDirectory(prefix="llmlang-t27-") as folder:
        base = Path(folder)
        try:
            with PRICE["server"](args.server, base / "primary") as client:
                supplier1, supplier2, unrelated = suppliers(client)
                old, updated = adapter(client, "1", supplier1[1]), adapter(client, "2", supplier2[1])
                first = create_consumers(client, manifest, "1", old[1], updated[1], unrelated[1], None)
                second = create_consumers(client, manifest, "2", old[1], updated[1], unrelated[1], first)
                faults = controls(client, manifest, first, second, updated[1], unrelated[1])
                graph = {"1": first, "2": second}
                bundles, streams = {}, {}
                for version, nodes in graph.items():
                    bundles[version] = [probe_bundle(client, group, index, version, nodes)
                                        for index, group in enumerate(groups)]
                    streams[version] = examine(client, groups, bundles[version], version, False)
                    assert streams[version] == examine(client, groups, bundles[version], version, True)
            for version in ("1", "2"):
                supplier, adapter_node = (supplier1, old) if version == "1" else (supplier2, updated)
                with PRICE["server"](args.server, base / f"clean-{version}") as client:
                    for snapshot in (supplier[0], unrelated[0], adapter_node[0], *(pair[0] for pair in graph[version].values())):
                        client.call("import_package", {"path": snapshot["package_path"]})
                    imported = [(name, client.call("import_package", {"path": artifact["package_path"]}), record)
                                for name, artifact, record in bundles[version]]
                    assert all(streams[version] == examine(client, groups, imported, version, optimize) for optimize in (False, True))
        finally:
            PRICE["shutdown_suite_daemons"]()
    if args.generated:
        args.generated.mkdir()
        # Keep one byte stream per distinct result and map every package and generation to it.
        unique = {digest(raw): raw for batch in streams.values() for raw in batch.values()}
        for identity, raw in unique.items():
            (args.generated / f"{identity}.words.gz").write_bytes(gzip.compress(raw, mtime=0))
    ledger = {version: {tag: {"sha256": digest(raw), "inputs": len(raw) // 8} for tag, raw in batch.items()}
              for version, batch in streams.items()}
    print(json.dumps({"server_revision": POLICIES["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "manifest_sha256": digest(MANIFEST.read_bytes()),
                      "bindings": {version: {tag: record for tag, (_, record) in nodes.items()} for version, nodes in graph.items()},
                      "adapters": {"old": old[1], "new": updated[1]}, "suppliers": {
                          "old": supplier1[1], "new": supplier2[1], "independent": unrelated[1]},
                      "probes": {version: [record for _, _, record in group] for version, group in bundles.items()},
                      "controls": faults, "streams": ledger, "clean_and_incremental_match": True,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), MANIFEST, T14, ROOT / "agent-test-tasks/examples/T27-many-consumers.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Compare the default daemon's read-only graph with the composed conformance build."""
import argparse
from collections import Counter
import json
from pathlib import Path

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from expand_size_catalog import fingerprint, semantics
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_framing_dispatch_e2e import FRAMING, check_edges

DRAFT = Path(__file__).resolve().parents[2] / "draft"
FIXTURES = DRAFT / "build/server/tests/fixtures"


def load(path):
    return json.loads(path.read_bytes())


def corrected(tables, inline, package, framing):
    old = load(FIXTURES / "package_equivalence_snapshot.json")["rows"]
    gaps = {r["impl_hash"] for r in old if r["status"] == "NOT_REPRESENTABLE"}
    fixture = load(FIXTURES / "framing_readiness.json")
    assert len(gaps) == len(fixture["rows"]) == 5
    assert fixture["version"] == framing["version"] == package["version_hash"]
    assert fixture["generated_source_sha256"] == package["build_inputs"]["generated_source_sha256"]
    # The active graph's direct and package calls must agree with the
    # published obligations and with pinned stdlib vector providers.
    # Restore the tuple representation used by the authoring checker.
    for field in ("package_sites", "vector_proofs", "verified_calls"):
        framing[field] = [tuple(edge) for edge in framing[field]]
    expected = framing["active_edges"]
    check_edges(tables, framing)
    assert [list(edge) for edge in framing["active_edges"]] == expected
    edges, vectors = (Counter(edge[0] for edge in framing[k]) for k in ("active_edges", "vector_proofs"))
    archived = {r["implHash"]: r for r in load(DRAFT / "packages" / FRAMING / "functions.json")}
    pairs = {}
    for key, item in fixture["rows"].items():
        before, after = item["original"], item["active"]
        old_pin, pin = before["implHash"], after["implHash"]
        gaps.remove(old_pin)
        assert old_pin.startswith(key) and old_pin not in tables["functions"]
        assert all(archived[old_pin].get(k) == v for k, v in before.items())
        assert before["bodyHash"] is None and old_pin != pin == framing["active_pins"][key]
        assert pin in package["selected"] and pin not in pairs
        assert all(tables["functions"][pin][k] == v for k, v in after.items())
        assert (edges[pin], vectors[pin]) == (item["active_calls"], item["active_vectors"])
        assert edges[pin] + vectors[pin] == item["original_calls"]
        assert sum(o["obligation"]["kind"] == "call_compatibility"
                   for o in inline[pin]["verifications"]) == edges[pin]
        pairs[pin] = old_pin
    assert not gaps and len(pairs) == 5
    return pairs


def inspect(client, path, name, package):
    selected = dict(package_name=name)
    raw = client.call("inspect_spg", dict(selected, include_record_graph=True))
    view = client.call("inspect_spg", dict(selected, mode="inline", table="functions"))
    for result in (raw, view):
        assert result["name"] == name and result["imports"] == package["imports"]
        assert result["version_hash"] == package["version_hash"]
    assert raw["call_graph"] == view["call_graph"] and raw["record_graph"]["edges"]
    tables, functions = raw["tables"], view["tables"]["functions"]
    assert sorted(functions) == package["implementations"]
    inputs = package["build_inputs"]
    assert inputs["package_name"] == name and inputs["version_hash"] == package["version_hash"]
    assert inputs["imports"] == package["imports"] and package["verification_status"] == "unchecked"
    assert sorted({b["impl_hash"] for b in inputs["bindings"] if b["package_name"] == name}) == package["selected"]
    assert set(package["selected"]) <= functions.keys()
    assert semantics(path) == package["semantic_files_sha256"]
    check_source_identities(tables, inputs, archived_function_rows(path))
    for pin, row in functions.items():
        wire = tables["functions"][pin]
        assert "foreign" not in wire["semanticBody"]
        assert row["canonical_body"] == wire["semanticBody"] and row["body_hash"] == wire["bodyHash"]
        assert row["named_text"]["text"] == wire["canonicalBody"] and row["named_text"]["version"] == 1
        assert row["function_signature_hash"] == wire["functionSignatureHash"]
        assert row["function_signature"]["text"] == tables["function_signatures"][wire["functionSignatureHash"]]["functionSignatureContent"]
        assert row["function_signature"]["typed"] and row["impl_hash"] == pin
    return tables, functions


def cross_profile(packages, previous):
    """Unions of source receipts only. No cross-profile import substitution."""
    reports = DRAFT / "reports"
    composed = load(reports / "implementation-080-composed.json")
    all_rows, selected = set(), set()

    def add(name, rows, bindings):
        assert set(bindings) <= set(rows)
        all_rows.update((name, pin) for pin in rows)
        selected.update((name, pin) for pin in bindings)

    for name, row in packages.items():
        add(name, row["implementations"], row["selected"])
    for profile in ("numeric", "reserved"):
        source = load(previous / profile / "recovery.json")
        expected = composed[profile]["packages"]
        assert source.keys() == expected.keys()
        for name, row in source.items():
            assert row["version_hash"] == expected[name]["version"]
            assert fingerprint(row["implementations"]) == expected[name]["implementation_set"]
            assert fingerprint(row["build_inputs"]) == expected[name]["build_inputs"]
            own = {b["impl_hash"] for b in row["build_inputs"]["bindings"] if b["package_name"] == name}
            assert sorted(own) == row["selected"]
            add(name, row["implementations"], own)
    assert (len(all_rows), len(selected)) == (295, 281)
    stdlib = load(reports / "implementation-080-stdlib.json")
    add("stdlib", stdlib["implementations"], stdlib["selected"])
    assert (len(all_rows), len(selected)) == (297, 283)
    memory = load(reports / "implementation-080-memory-native.json")
    inputs = memory["file_native"]["O0"]["inputs"]
    assert inputs == memory["sqlite_native"]["O0"]["inputs"]
    assert inputs["version_hash"] == memory["version"] and not inputs["imports"]
    assert all(b["package_name"] == "stdlib" for b in inputs["bindings"])
    pins = {b["impl_hash"] for b in inputs["bindings"]}
    assert len(pins) == 2
    add("stdlib", pins, pins)
    assert (len(all_rows), len(selected)) == (299, 285)
    print("Five profiles, distinct published and selected pairs", len(all_rows), len(selected))


def audit(args):
    packages = load(args.recovery)
    framing = load(args.framing)["report"]
    expected = load(DRAFT / "reports/implementation-080-linux-residuals.json")["composed"]
    if args.previous:
        cross_profile(packages, args.previous)
    historical = load(FIXTURES / "package_equivalence_snapshot.json")["rows"]
    historical_bodies = {r["body_hash"] for r in historical if r["status"] == "EQUIVALENT"}
    historical_pins = {r["impl_hash"] for r in historical}
    rows, bodies, preimages = {}, set(), []
    with daemon(args.production.resolve(), "--state-store", args.store, "--state-dir", args.state,
                startup_timeout=300, shutdown_timeout=180) as (url, token):
        with connect_http(url, token=token, timeout=900) as connection:
            client = TestSession(connection, args.state)
            catalog = client.call("inspect_spg", {})["packages"]
            assert sorted(p["name"] for p in catalog) == sorted(packages)
            for name, package in sorted(packages.items()):
                path = args.state / "packages" / name / "@unified"
                tables, functions = inspect(client, path, name, package)
                assert not historical_pins.intersection(functions)
                bodies.update(r["body_hash"] for r in functions.values())
                if args.preimages:
                    preimages.extend(f["canonical_body"] for f in functions.values())
                if name == FRAMING:
                    pairs = corrected(tables, functions, package, framing)
                for slot, pin in package["imports"].items():
                    owner, kind = slot.rsplit(":", 1)
                    assert kind == "native_package" and packages[owner]["version_hash"] == pin
                rows[name] = dict(version=package["version_hash"], imports=package["imports"],
                                  rows=len(functions), selected=len(package["selected"]),
                                  functions=fingerprint(tables["functions"]), bindings=fingerprint(package["selected"]))
                print(name, len(functions), flush=True)
            # Inspection of a real active graph cannot authorize execution.
            denied = client.call("build_package", dict(package_name=FRAMING, target="linux-x86_64"), succeeds=False)
            assert denied["code"] == "UnsupportedProfile" and "AG-3" in denied["message"]
    assert len(rows) == expected["packages"]
    assert sum(r["rows"] for r in rows.values()) == expected["implementations"]
    assert sum(r["selected"] for r in rows.values()) == expected["selected"]
    assert len(bodies) == 274 and len(bodies & historical_bodies) == 107
    if args.preimages:
        with args.preimages.open("x") as output:
            for tree in preimages:
                print(json.dumps(tree), file=output)
    return dict(packages=rows, corrected_to_historical=pairs)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("production", "state", "recovery", "framing", "receipt"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--previous", type=Path, help="also reconcile the numeric and reserved recovery ledgers")
    parser.add_argument("--preimages", type=Path, help="export canonical bodies for vocabulary comparison")
    parser.add_argument("--store", choices=("file", "sqlite"), default="sqlite")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    assert audit(args) == load(args.receipt)

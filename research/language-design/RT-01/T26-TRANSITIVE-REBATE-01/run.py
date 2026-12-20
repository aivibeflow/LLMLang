"""Verify a transitive pricing migration across both sides of a native package diamond."""

import argparse
import ctypes
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import runpy
import struct
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T05 = HERE.parent / "T05-T06-PROVIDER-REPLAY-01/run.py"
PRICE = runpy.run_path(str(T05))
PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
ADAPTER = "t26_adapter"
CHECKOUT = "t26_checkout"
RECEIPT = "t26_receipt"
RECONCILE = "t26_reconcile"
GROSS = PRICE["REBATE_SIGNATURE"]
BASKET = PRICE["QUOTE_SIGNATURE"]
BASKET_DOMAIN = PRICE["QUOTE_DOMAIN"]
GROSS_DOMAIN = PRICE["REBATE_DOMAIN"]
SOURCE = {
    ADAPTER: "{ return @pricing@(gross, member); }",
    CHECKOUT: "{ let gross = unit * quantity; return gross - @t26_adapter@(gross, member); }",
    RECEIPT: "{ return @t26_adapter@(gross, member); }",
    RECONCILE: ("{ let gross = unit * quantity; let checkout = @t26_checkout@(unit, quantity, member); "
                "let rebate = @t26_receipt@(gross, member); return checkout + rebate; }"),
}
ZERO_ADAPTER = "{ if gross == 0 { return 0; } return @pricing@(gross, member); }"


def digest(data):
    """Identify exact source and native vectors."""
    return sha256(data).hexdigest()


def bind_calls(template, dependencies):
    """Fill exact toolchain implementation and required contract identities for each direct call."""
    def resolve(reference):
        """Render the explicit pin for one source call."""
        _, ids = dependencies[reference[1]]
        return f'call("{ids["function"]}", "{ids["contract"]}", '

    return re.sub(r"@([^@]+)@\(", resolve, template)


def requirements(name):
    """Preserve the interface and public clauses for both graph generations."""
    if name in (ADAPTER, RECEIPT):
        return ("rebate", GROSS, GROSS_DOMAIN, PRICE["EXACT"])
    if name == CHECKOUT:
        return ("quote", BASKET, BASKET_DOMAIN, PRICE["caller_post"]("checkout"))
    return ("total", BASKET, BASKET_DOMAIN, ("result == unit * quantity",))


def stage(client, name, version, dependencies, template, *, succeeds=True):
    """Stage an exact edition and source template with versioned direct dependencies."""
    short, signature, pre, post = requirements(name)
    workspace = client.call("create_package", {"name": name, "language_version": PRICE["VERSION"]})
    source = bind_calls(template, dependencies)
    edited = PRICE["change"](client, workspace, f"{name}-{version}", [PRICE["edition"](version),
        *({"op": "pin_dependency", "name": tag, "version": dep_version, "expected_version": None}
          for tag, (dep_version, _) in dependencies.items()),
        *PRICE["declaration"](name, short, signature, source, pre, post)], succeeds=succeeds)
    return edited, source


def observe(client, name, edited, dependencies, source, expected="VERIFIED"):
    """Record the production outcome and check the exact cited call edges when admitted."""
    preview = client.call("verify_workspace", PRICE["scope"](edited))
    raw = preview["report"]["report"]
    status, identities = raw["status"], edited["identities"]
    assert status == expected, (name, status, raw.get("diagnostic"))
    calls = raw.get("calls", [])
    if status == "VERIFIED":
        direct = [(item["callee_impl_hash"], item["required_contract_hash"]) for item in calls
                  if item["caller_impl_hash"] == identities["function"]]
        assert sorted(direct) == sorted((item["function"], item["contract"]) for _, item in dependencies.values()), (name, calls)
    published = client.call("commit_workspace", PRICE["scope"](edited), succeeds=status == "VERIFIED")
    if status == "VERIFIED":
        assert PRICE["manifest"](published)["dependencies"] == {key: value[0] for key, value in dependencies.items()}
    else:
        assert published["code"] == "VerificationFailed"
    row = PRICE["read_object"](client, f'llmlang://workspace/{edited["workspace_id"]}/object/functions/{identities["function"]}')["row"]
    assert row["canonical_body"] == source
    aliases = {label for label, identity in raw["identities"].items()
               if identity["implementation_hash"] == identities["function"]}
    checks = [item for item in raw["checks"] if item["function"] in aliases]
    assert checks
    failure_kinds = sorted({item["kind"] for item in preview["failures"]})
    assert failure_kinds == (["callee-precondition"] if expected == "REJECTED" else []), (name, failure_kinds)
    return published, {"status": status, "ids": identities, "calls": calls, "canonical_source": source, "checks": checks,
                       "failure_kinds": failure_kinds, "publication": "accepted" if status == "VERIFIED" else published["code"]}


def graph(client, version, provider, zero, stale_adapter=None):
    """Build both callers and their reconciliation consumer under one consistent graph."""
    nodes, records = {"pricing": provider[0]}, {}
    deps = {"pricing": (provider[0]["version"], provider[1])}
    for name in SOURCE:
        if name in (CHECKOUT, RECEIPT):
            deps = {ADAPTER: (version, records[ADAPTER]["ids"])}
        elif name == RECONCILE:
            deps = {tag: (version, records[tag]["ids"]) for tag in (CHECKOUT, RECEIPT)}
        if name == CHECKOUT and stale_adapter:
            stale, _ = stage(client, name, version, {ADAPTER: (version, stale_adapter)}, SOURCE[name], succeeds=False)
            assert stale["code"] == "ValidationFailed"
            records["stale_checkout"] = stale["code"]
        edited, source = stage(client, name, version, deps, ZERO_ADAPTER if name == ADAPTER and zero else SOURCE[name])
        nodes[name], records[name] = observe(client, name, edited, deps, source)
    identities = {tag: row["ids"] for tag, row in records.items() if tag in SOURCE} | {"pricing": provider[1]}
    edges = {(identities[caller]["function"], identities[callee]["function"], identities[callee]["contract"])
             for caller, callee in ((RECONCILE, CHECKOUT), (RECONCILE, RECEIPT), (CHECKOUT, ADAPTER),
                                    (RECEIPT, ADAPTER), (ADAPTER, "pricing"))}
    seen = {(call["caller_impl_hash"], call["callee_impl_hash"], call["required_contract_hash"])
            for call in records[RECONCILE]["calls"]}
    assert seen == edges
    return nodes, records


def native(client, publication, name, optimize):
    """Load a native ABI entry at the published exact package snapshot."""
    short, signature, _, _ = requirements(name)
    target = client.call("build_package", {"snapshot_id": publication["snapshot_id"], "target": "linux-x86_64",
                                            "artifact_kind": "c_shared", "optimize": optimize})
    entry = getattr(ctypes.CDLL(target["artifact"]), f"llmlang_c_{name}_{short}")
    entry.argtypes = (ctypes.c_int64, ctypes.c_bool) if signature == GROSS else (ctypes.c_int64, ctypes.c_int64, ctypes.c_bool)
    entry.restype = ctypes.c_int64
    return entry


def rebate(gross, member):
    """Specify base rebate on the entire original public domain."""
    return max(100 if gross >= 1000 else 0, min(gross // 12, 250) if member else 0)


def matrix(client, nodes, optimize):
    """Check the two gross and two basket entry points independently at every admitted input."""
    rows = {name: bytearray() for name in SOURCE}
    functions = {name: native(client, nodes[name], name, optimize) for name in SOURCE}
    for gross, member in product(range(40001), (False, True)):
        target = rebate(gross, member)
        for name in (ADAPTER, RECEIPT):
            actual = functions[name](gross, member)
            assert actual == target
            rows[name].extend(struct.pack(">q", actual))
    for unit, quantity, member in product(range(2001), range(1, 21), (False, True)):
        total = unit * quantity
        for name, target in ((CHECKOUT, total - rebate(total, member)), (RECONCILE, total)):
            actual = functions[name](unit, quantity, member)
            assert actual == target
            rows[name].extend(struct.pack(">q", actual))
    return {name: bytes(stream) for name, stream in rows.items()}


def weak_provider(client):
    """Publish the same pricing body with only the weak result range and positive-gross domain."""
    workspace = client.call("create_package", {"name": "pricing", "language_version": PRICE["VERSION"]})
    edited = PRICE["change"](client, workspace, "weak-positive", [PRICE["edition"]("2"),
        *PRICE["declaration"]("pricing", "rebate", GROSS, PRICE["helper_body"]("reference"), "1 <= gross <= 40000", PRICE["WEAK"])])
    return client.call("commit_workspace", PRICE["scope"](edited)), edited["identities"]


def cancelling_errors(streams):
    """Check that independent caller observations detect errors cancelled in the public sum."""
    unit, quantity, member = 606, 2, True
    gross = unit * quantity
    quote_index = 2 * ((unit * 20) + quantity - 1) + member
    receipt_index = 2 * gross + member
    net, = struct.unpack_from(">q", streams[CHECKOUT], 8 * quote_index)
    reward, = struct.unpack_from(">q", streams[RECEIPT], 8 * receipt_index)
    reconciled, = struct.unpack_from(">q", streams[RECONCILE], 8 * quote_index)
    changed = (net + 1, reward - 1)
    assert (net, reward, reconciled) == (1111, 101, 1212)
    assert sum(changed) == reconciled and changed != (net, reward)
    return {"inputs": (unit, quantity, member), "native": (net, reward, reconciled),
            "synthetic_offset": (*changed, sum(changed)), "distinguished_by": (CHECKOUT, RECEIPT)}


def main():
    """Compare both editions and clean imports, then exercise dropped and weak guard controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t26-") as folder:
        base = Path(folder)
        try:
            with PRICE["server"](args.server, base / "incremental") as client:
                old = PRICE["provider"](client, "base")
                original, first = graph(client, "1", old, False)
                new = PRICE["provider"](client, "positive_gross")
                edited, second = graph(client, "2", new, True, first[ADAPTER]["ids"])
                for name in (CHECKOUT, RECEIPT, RECONCILE):
                    assert first[name]["ids"]["contract"] == second[name]["ids"]["contract"]
                    strip_pins = lambda source: re.sub(r'"[0-9a-f]{64}"', '"exact pin"', source)
                    assert strip_pins(first[name]["canonical_source"]) == strip_pins(second[name]["canonical_source"])
                deps = {"pricing": ("3", new[1])}
                stale_base, source = stage(client, ADAPTER, "3", deps, SOURCE[ADAPTER])
                _, dropped = observe(client, ADAPTER, stale_base, deps, source, "REJECTED")
                streams = matrix(client, original, False)
                assert all(streams == matrix(client, graph_, optimize) for graph_, optimize in (
                    (original, True), (edited, False), (edited, True)))
            for label, graph_ in (("clean-old", original), ("clean-new", edited)):
                with PRICE["server"](args.server, base / label) as client:
                    imported = {key: client.call("import_package", {"path": row["package_path"]}) for key, row in graph_.items()}
                    assert all(streams == matrix(client, imported, level) for level in (False, True))
            with PRICE["server"](args.server, base / "weak") as client:
                _, ids = weak_provider(client)
                deps = {"pricing": ("2", ids)}
                candidate, source = stage(client, ADAPTER, "2", deps, ZERO_ADAPTER)
                _, weak = observe(client, ADAPTER, candidate, deps, source, "UNKNOWN")
        finally:
            PRICE["shutdown_suite_daemons"]()
    if args.generated:
        args.generated.mkdir()
        for name, stream in streams.items():
            (args.generated / f"{name}.words.gz").write_bytes(gzip.compress(stream, mtime=0))
    print(json.dumps({"server_revision": PIN, "server_sha256": digest(args.server.read_bytes()), "python": platform.python_version(),
                      "published": {"old": first, "new": second}, "pricing": {"old": old[1], "new": new[1], "weak": ids},
                      "controls": {"dropped_zero_guard": dropped, "weak_provider": weak,
                                   "offsetting_outputs": cancelling_errors(streams)}, "native": {
                          name: {"inputs": len(stream) // 8, "sha256": digest(stream)} for name, stream in streams.items()},
                      "clean_and_incremental_match": True,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T05, ROOT / "agent-test-tasks/examples/T26-transitive-contract-change.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

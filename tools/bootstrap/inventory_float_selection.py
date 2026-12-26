"""Join publication identities and proof history. This does not admit verdicts."""
from collections import Counter
import json


def inventory(root, tables, portable):
    read = lambda path: json.loads((root / "draft" / path).read_bytes())
    rows = read("build/server/tests/fixtures/package_equivalence_snapshot.json")["rows"]
    original = {r["impl_hash"] for r in rows if r["package"] == "packages/libm"}
    source = {r["implHash"]: r for r in read("packages/libm/functions.json")}
    assert len(rows) == 694 and original == source.keys() and len(original) == 134
    hardware = sorted(h for h, r in source.items()
                      if "asm_" in r["canonicalBody"] or "cpu_supports(" in r["canonicalBody"])
    pins = read("reports/implementation-080-composed.json")["numerical"]["pins"]
    functions = tables["functions"]
    assert len(hardware) == 13 and pins.keys() == original.difference(hardware)
    assert len(pins) == 121 and set(pins.values()) == functions.keys()
    reviewed = read("src/server/f80_conversion_pins.json") | read("src/server/f80_widening_pins.json")
    names = {}
    selected = set()
    for binding in tables["bindings"].values():
        api = tables["interfaces"][binding["interfaceHash"]]
        name, impl = api["name"].removeprefix("libm."), binding["implHash"]
        public = api["publicContractHash"]
        selected.add(impl)
        assert name not in names
        if binding["arch"] or binding["os"]:
            route = "platform"
        elif name in portable:
            assert portable[name] == [impl, public]
            route = "exact"
        elif name in reviewed:
            assert reviewed[name] == impl and public == functions[impl]["providedContractHash"]
            route = "conversion syntax"
        else:
            route = "outside named set"
        names[name] = [impl, public, route]
    assert len(selected) == 113 and len(names) == 143
    assert Counter(v[2] for v in names.values()) == {
        "platform": 11, "exact": 104, "conversion syntax": 26, "outside named set": 2}
    obligations = tables["verification_obligations"]
    runs = sorted(tables["verification_runs"].values(), key=lambda r: int(r["checkedAt"]))
    latest = {r["obligationHash"]: r["status"] for r in runs}
    assert latest.keys() == obligations.keys()
    pending = {r["obligationHash"] for r in runs if r["status"] == "UNKNOWN"}
    return dict(
        classifications=Counter(r["status"] for r in rows),
        hardware=hardware, bindings=names, helpers=sorted(functions.keys() - selected),
        provided={k: v["providedContractHash"] for k, v in functions.items()},
        history=Counter(r["status"] for r in runs), latest=Counter(latest.values()),
        toolchains=sorted({r["toolchainDigest"] for r in runs}),
        obligations=Counter(r["kind"] for r in obligations.values()),
        previous_unknown=Counter(obligations[k]["kind"] for k in pending),
        previous_unknown_bodies={k: obligations[k]["callerImplHash"] for k in sorted(pending)
                                 if obligations[k]["kind"] == "body_conformance"},
    )

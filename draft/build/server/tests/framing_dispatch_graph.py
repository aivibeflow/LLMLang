"""Resolve the historical launch and command closures independently of the compiler."""

import argparse
from collections import Counter
from graphlib import TopologicalSorter
import json
from pathlib import Path
import re

from unified_framing_vector_e2e import FRAMING, historical_package, rows

LAUNCH = "22859e6a9267a081c41faca9d6fa8d8fe66e7e8a5a9770a4d2cbf691f768f47d"
COMMAND = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc"
DIRECT = re.compile(r'\bcall\s*\(\s*"([0-9a-f]{64})"\s*,\s*"([0-9a-f]{64})"')
PACKAGE = re.compile(r"\b(stdlib\s*::\s*(?:io\s*::\s*)?[a-z_]+)\s*\(")


def selected(tables, name, version, *, historical=False):
    api, = (r for r in tables["interfaces"] if r["name"] == name)
    by_scope = {(r["arch"], r["os"]): r for r in tables["bindings"]
                if r["versionHash"] == version and r["interfaceHash"] == api["interfaceHash"]}
    assert len(by_scope) == sum(r["versionHash"] == version and r["interfaceHash"] == api["interfaceHash"]
                                for r in tables["bindings"])
    binding = by_scope.get(("x86_64", "linux")) or by_scope[("", "")]
    function, = (r for r in tables["functions"] if r["implHash"] == binding["implHash"])
    if historical:
        assert "functionSignatureHash" not in api
    else:
        assert function["functionSignatureHash"] == api["functionSignatureHash"], name
    assert function["providedContractHash"] == api["publicContractHash"], name
    return {**binding, "name": name, "requiredContractHash": api["publicContractHash"],
            "providedContractHash": function["providedContractHash"],
            "functionSignatureHash": function["functionSignatureHash"]}


def providers():
    manifest = json.loads((historical_package(FRAMING) / "manifest.json").read_bytes())
    version, = (r["versionHash"] for r in rows("stdlib", "versions")
                if r["version"] == manifest["dependencies"]["stdlib"])
    tables = {key: rows("stdlib", key) for key in ("interfaces", "bindings", "functions")}
    names = {re.sub(r"\s*::\s*", ".", name) for row in rows(FRAMING, "functions")
             for name in PACKAGE.findall(row["canonicalBody"])}
    assert len(names) == 8
    return {name: selected(tables, name, version, historical=True) for name in sorted(names)}


def validate(functions, imports, obligations):
    graph = {}
    edges = {}
    for pin, row in functions.items():
        text = row["canonicalBody"]
        calls = DIRECT.findall(text)
        assert len(calls) == len(re.findall(r"\bcall\s*\(", text))
        graph[pin] = {target for target, _ in calls}
        for target, contract in calls:
            assert functions[target]["providedContractHash"] == contract, (pin, target, contract)
        for path in PACKAGE.findall(text):
            name = re.sub(r"\s*::\s*", ".", path)
            provider = imports[name]
            calls.append((provider["implHash"], provider["requiredContractHash"]))
        for (callee, contract), count in Counter(calls).items():
            edges[pin, callee, contract] = count
    stored = {(r["callerImplHash"], r["calleeImplHash"], r["callerRequiredContractHash"]): r
              for r in obligations if r["kind"] == "call_compatibility"}
    assert len(stored) == len(obligations) and edges.keys() == stored.keys(), edges.keys() ^ stored.keys()
    assert len(stored) == 233 and sum(edges.values()) == 856
    order = list(TopologicalSorter({pin: sorted(graph[pin]) for pin in sorted(graph)}).static_order())
    closures = {}
    for pin in order:
        closures[pin] = graph[pin].union(*(closures[key] for key in graph[pin]))
    for pin, direct, total in ((LAUNCH, 7, 54), (COMMAND, 24, 52)):
        assert (len(graph[pin]), len(closures[pin])) == (direct, total)
    assert closures[LAUNCH] | {LAUNCH} == functions.keys()
    return {"order": order, "providers": imports, "closures": {p: sorted(closures[p]) for p in (LAUNCH, COMMAND)},
            "functions": {p: {k: row[k] for k in ("functionSignatureHash", "providedContractHash", "arch", "os")}
                          for p, row in functions.items()},
            "edges": [dict(stored[key], occurrences=edges[key]) for key in sorted(edges)]}


def inventory():
    functions = {r["implHash"]: r for r in rows(FRAMING, "functions")}
    imports = providers()
    obligations = rows(FRAMING, "verification_obligations")
    return validate(functions, imports, obligations)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    report = inventory()
    if args.output:
        args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(len(report["order"]), "functions", len(report["edges"]), "obligations",
          sum(r["occurrences"] for r in report["edges"]), "call sites")

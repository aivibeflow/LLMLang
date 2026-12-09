"""Inventory explicit immutable calls in the checked-in C11 fixture.

This is a static source inventory. Calls behind runtime branches stay in the
inventory and qualified stdlib calls are reported separately.
"""

import argparse
from collections import Counter
import json
from pathlib import Path
import re


FIXTURE = Path("draft/build/server/tests/fixtures/bootstrap_lowering")
PACKAGES = Path("draft/packages")
DEPENDENCIES = ("bootstrap_rust_compiller", "bootstrap_spg_framing", "stdlib", "builtin", "syscalls")
TOKEN = re.compile(r'''//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[A-Za-z_]\w*|::|\S''', re.S)
# These eight immutable v24 rows formed the former mixed admission/renderer
# subtree. Report their membership even after they disappear from the graph.
LEGACY_RUST_ROWS = {
    "selected row dispatch": "3f6971a5",
    "span mode": "b4baed71",
    "validator mode": "460809f3",
    "scalar guarded read": "085319a7",
    "scalar offset": "e9b8e772",
    "scalar capacity token path": "dbde2abe",
    "byte emitter mode": "abb97c4e",
    "launcher mode": "d5f79482",
}
PIN = re.compile(r'"([0-9a-f]{64})"')


def calls(body):
    tokens = [token for token in TOKEN.findall(body) if not token.startswith(("//", "/*"))]
    named = set()
    for at, token in enumerate(tokens):
        if tokens[at + 1:at + 2] != ["("]:
            continue
        if token == "call":
            callee, comma, required = tokens[at + 2:at + 5]
            callee_pin = PIN.fullmatch(callee)
            contract_pin = PIN.fullmatch(required)
            if comma != "," or not callee_pin or not contract_pin:
                raise ValueError(f"call without literal pins near {tokens[at:at + 6]}")
            yield callee_pin[1], contract_pin[1]
        if at >= 2 and tokens[at - 1] == "::":
            start = at
            while start >= 2 and tokens[start - 1] == "::":
                start -= 2
            named.add("".join(tokens[start:at + 1]))
    yield from sorted(named)


def read_package(path):
    def table(name):
        return json.loads((path / f"{name}.json").read_bytes())

    return table("package")["snapshot_id"], table("functions")


def inventory(checkout):
    paths = (FIXTURE, *(PACKAGES / name for name in DEPENDENCIES))
    rows = {}
    snapshots = {}
    for path in paths:
        snapshots[path.name], functions = read_package(checkout / path)
        for row in functions:
            pin = row["implHash"]
            if pin in rows and rows[pin][1] != row:
                raise ValueError(f"conflicting rows for {pin}")
            rows.setdefault(pin, (path.name, row))

    fixture_source = (checkout / FIXTURE.parents[1] / "bootstrap_c11_fixture.py").read_text(encoding="utf-8")
    root = re.search(r'^STDIN_IMPLEMENTATION = "([0-9a-f]{64})"$', fixture_source, re.M)[1]
    return snapshots, rows, root


def closure(roots, rows):
    pending = list(roots)
    seen = {}
    while pending:
        pin = pending.pop()
        if pin in seen:
            continue
        package, row = rows[pin]
        exact = set()
        qualified = set()
        for edge in calls(row["canonicalBody"]):
            if isinstance(edge, str):
                qualified.add(edge)
            else:
                exact.add(edge)
        pending.extend(target for target, _ in exact)
        seen[pin] = {
            "package": package,
            "signature": row["functionSignatureHash"],
            "calls": sorted(exact),
            "qualified_calls": sorted(qualified),
        }
    return {"counts": dict(Counter(node["package"] for node in seen.values())), "rows": seen}


def legacy_membership(rows, graph):
    membership = {}
    for role, prefix in LEGACY_RUST_ROWS.items():
        pin, = (pin for pin, (package, _) in rows.items()
                if package == "bootstrap_rust_compiller" and pin.startswith(prefix))
        membership[role] = {"implementation": pin, "reachable": pin in graph["rows"]}
    return membership


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    args = parser.parse_args()
    snapshots, rows, root = inventory(args.checkout)
    graph, direct = [
        edge[0] for edge in calls(rows[root][1]["canonicalBody"]) if not isinstance(edge, str)
    ]
    stdin = closure((root,), rows)
    print(json.dumps({
        "legacy_rust_rows": legacy_membership(rows, stdin),
        "snapshots": snapshots,
        "roots": {"stdin": root, "prepared_graph": graph, "direct_frame": direct},
        "prepared_graph": closure((graph,), rows),
        "direct_frame": closure((direct,), rows),
        "stdin": stdin,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

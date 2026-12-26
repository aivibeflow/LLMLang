"""Rebuild the review packet from unmodified MCP package_tables responses.

The handwritten envelopes are review inputs for these exact implementations.
They never authorize a lowering, prove availability or discharge a server check.
"""
import argparse
import ast
from functools import cache
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_first_block_e2e import package_tables
from unified_size_spelling_e2e import digest

COMPILER = "bootstrap_rust_compiller"
FRAMING = "bootstrap_spg_framing"
VERSIONS = {
    "builtin": "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc",
    "syscalls": "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d",
    "stdlib": "8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918",
    COMPILER: "316b7414f7158e8aa24baf338015e2122d25689f54409987a2faf3f59c1a6e8d",
    FRAMING: "f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a",
}


def capture(server, packages, store, path):
    with TemporaryDirectory() as state, daemon(
        server, "--state-dir", state, "--state-store", store, shutdown_timeout=90,
    ) as (url, token), connect_http(url, token=token, timeout=1800) as connection:
        client = TestSession(connection, Path(state))
        for name, version in VERSIONS.items():
            base = packages if name in (COMPILER, FRAMING) else packages / "profiles/linux-framing"
            pub = client.call("import_package", {"path": str(base / name)})
            assert pub["version_hash"] == version
            (path / f"{name}.json").write_text(json.dumps(package_tables(client, name)))


def references(node):
    if isinstance(node, list):
        for value in node:
            yield from references(value)
    if isinstance(node, dict):
        if "impl_hash" in node:
            yield node["impl_hash"]
        for value in node.values():
            yield from references(value)


def selected(tables, name):
    t = tables[name]
    version = VERSIONS[name]
    manifest = t["versions"][version]["selectedManifest"]
    pins = {slot: row["version"] for slot, row in t["imports"].items()}
    dependencies = ["stdlib"] if name in (COMPILER, FRAMING) else ["builtin", "syscalls"]
    assert pins == {n + ":native_package": VERSIONS[n] for n in dependencies}
    bindings = list(t["bindings"].values())
    assert sorted(manifest["bindings"], key=str) == sorted([
        dict(arch=b["arch"], impl_hash=b["implHash"], interface_hash=b["interfaceHash"], os=b["os"])
        for b in bindings], key=str)
    names, rows = {}, {}
    for b in bindings:
        k = b["implHash"]
        assert b["versionHash"] == version
        interface = t["interfaces"][b["interfaceHash"]]
        label = interface["name"].removeprefix(name + ".")
        assert label not in rows
        row = t["functions"][k]
        assert row["canonicalTextVersion"] == 1
        assert row["functionSignatureHash"] == interface["functionSignatureHash"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        target = {key: row[key] for key in ("arch", "os")} if row["arch"] or row["os"] else {}
        assert k == row["implHash"] == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"], **target})
        names[k] = label
        rows[label] = row
    if name != "stdlib":
        assert set(names) == set(t["functions"])
    return names, rows


def graph(tables, name):
    names, rows = selected(tables, name)
    providers = tables["stdlib"]
    selected_interfaces = {b["interfaceHash"]: b for b in providers["bindings"].values()}
    edges = {}
    for label, row in rows.items():
        # The scalarReferences view alone omits some typed direct calls.
        # Looking at named text would also count calls inside emitted strings.
        edges[label] = {names[k] for k in references(row["semanticBody"])}
        for ref in row.get("packageReferences", []):
            key = ref["required_interface_hash"]
            interface = providers["interfaces"][key]
            assert key in selected_interfaces and ref["package_slot"] == "stdlib"
            assert ref["qualified_interface"] == interface["name"]
            assert ref["function_signature_hash"] == interface["functionSignatureHash"]
            assert ref["required_contract_hash"] == interface["publicContractHash"]
    return rows, edges


def rewrite_bounds(rows):
    # Consume only the literal replacement tables after skipping byte strings
    # (including embedded source). Unchanged intervals have expansion 1.
    lengths = {}
    for key, fixed, sizes in [
        ("authenticated_source", 272, [7]), ("command_leaf", 392, [8, 42]),
        ("command_multi", 323, [29]), ("guard_rewrite", 163, [6]),
        ("rewrite_launcher", 201, [13]), ("rewrite_renderer", 129, [4]),
    ]:
        def width(match):
            return "B" + str(len(ast.literal_eval(match[0])))
        spans = re.sub(r'b"(?:[^"\\]|\\.)*"', width, rows[key]["canonicalBody"])
        groups = re.findall(r"let ((?:leaf_)?(?:operands|lowered))\s*=\s*\[([^;]+)", spans)
        lengths_by_name = {name: [int(n) for n in re.findall(r"B(\d+)", text)] for name, text in groups}
        rates = [1]
        for prefix, size in zip(["leaf_", ""] if len(sizes) == 2 else [""], sizes, strict=True):
            before, after = [lengths_by_name[prefix + kind] for kind in ("operands", "lowered")]
            assert len(before) == len(after) == size and min(before) > 0
            rates.extend((b + a - 1) // a for a, b in zip(before, after))
        lengths[key] = ("rewrite", f"{fixed} + {max(rates)}n")
    assert len(lengths) == 6
    return lengths


def schema_bounds(rows, edges):
    # Each selected tag occurs in one scan only. An accepted field has at
    # least a tag and one varint byte before its length-delimited contents.
    schemas = {k for k, r in rows.items() if "let widths = [" in r["canonicalBody"]}
    assert len(schemas) == 10
    queries = []

    @cache
    def coefficients(key):
        source = rows[key]["canonicalBody"]
        assert "slice::len(input) > 32768" in source and "cursor >= end" in source
        assert "cursor = end;" in source and "scan += 1;" in source

        def numbers(name):
            raw = re.search(r"let " + name + r" = \[([^\]]+)\]", source)[1]
            return [int(x) for x in re.findall(r"(\d+)_u8", raw)]

        tags, offsets = numbers("widths"), numbers("offsets")
        assert len(set(tags)) == len(tags) == len(offsets) - 1
        assert offsets == sorted(offsets) and offsets[0] == 0
        overhead = 2 + 16 * len(tags) + 6 * offsets[-1]
        children = [coefficients(c) for c in sorted(edges[key] & schemas)]
        # At most one separator per matched occurrence. The fixed child
        # overhead is charged to the tag and length, independently of data.
        rate = max([24] + [max(s, (c + 1) // 2) + 1 for c, s in children])
        for c, s in [(23, 12), (2, 21), (20, 0), (2, 6), *children]:
            queries.append(f"(push) (assert (> (+ 1 {c} (* {s} n)) (* {rate} (+ n 2)))) (check-sat) (pop)")
        return overhead, rate

    bounds = {k: coefficients(k) for k in sorted(schemas)}
    script = "(declare-const n Int) (assert (<= 0 n 32768))\n" + "\n".join(queries)
    # A dropped per-occurrence slope admits a concrete countermodel.
    script += "\n(assert (> (+ 1 2 (* 21 n)) (* 20 (+ n 2)))) (check-sat)"
    result = subprocess.run(["z3", "-in"], input=script, text=True, capture_output=True, check=True, timeout=30)
    assert result.stdout.split() == ["unsat"] * len(queries) + ["sat"]
    return bounds


# Bounds on the returned logical length. A separate review is needed for
# every scratch allocation and caller before a signature can be migrated.
BOUNDS = {
    "command_full": ("forward", "392 + 5n"),
    "command_dispatch": ("forward", "392 + 5n"),
    "guard_dispatch": ("forward", "163 + 2n"),
    "rewrite_prefix": ("concat", "11 + implementation + contract + max(0, source - 13)"),
    "project_call": ("fixed", "53"),
    "emit_read": ("fixed", "24"),
    "emit_offset": ("fixed", "79"),
    "emit_join": ("fixed", "949"),
    "emit_validator": ("fixed", "5385"),
    "row_projector": ("forward", "max(5385, 201 + 5n)"),
    "helper_987d": ("concat", "directory + suffix"),
    "helper_2746": ("concat", "44 + key + content"),
    "helper_ac88": ("scratch", "64"),
    "helper_3043": ("scratch", "64"),
    "helper_445c": ("fixed", "84"),
    "helper_4c2f": ("prefix", "p + 20"),
    "helper_5afd": ("measure", "count × (4 + min(n, 4294967295))"),
    "helper_8506": ("prefix", "p + 2 + 6n"),
    "helper_c9fc": ("prefix", "p + 23 + 12n"),
    "helper_c1d6": ("prefix", "p + 26 + 6n + 4 × ceil(min(n,1048576)/3)"),
    "helper_af52": ("fixed", "63"),
    "helper_4e81": ("fixed", "54 + 16 × (30 + 2048)"),
    "helper_b287": ("scratch", "119 + n + 33302"),
    "helper_b8c5": ("scratch", "225 + 7 × min(n,8192)"),
    "helper_fec6": ("scratch", "3461 + 34n"),
    "helper_dcba": ("scratch", "213 + 3461 + 34 × min(n,8192)"),
}


def labels(values):
    return ", ".join(f"`{v}`" for v in sorted(values)) or "—"


def packet(tables):
    _, library = selected(tables, "stdlib")
    lines = ["# Selected byte-output callers", "",
             "See the [bound derivations and API options](implementation-074-bytevec-decisions.md).",
             "These are review bounds for the pinned bodies. No API changes are selected.", "",
             "## Selected stdlib providers", ""]
    for op in ["to_vec", "extend_from_slice", "push_value", "append_bytes"]:
        lines.append(f"- `{op}` at `{library[op]['implHash']}`")
    reviewed = dict(BOUNDS)
    seen = set()
    for name, count in [(COMPILER, 16), (FRAMING, 27)]:
        rows, edges = graph(tables, name)
        if name == COMPILER:
            reviewed.update(rewrite_bounds(rows))
        if name == FRAMING:
            bounds = schema_bounds(rows, edges)
            for key, (constant, slope) in bounds.items():
                reviewed[key] = ("prefix", f"p + {constant} + {slope} × min(n,32768)")
            c, s = bounds["helper_f3e6"]
            reviewed["helper_df1b"] = ("measure", f"46 + 6 × (730 + max(26 + 10m, {c} + {s} × min(m,32768)))")
        targets = {}
        for label, row in sorted(rows.items()):
            sig = tables[name]["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
            if sig.endswith(" -> ByteVec") and label != "convert_reserved_output":
                targets[label] = sig
        assert len(targets) == count
        if name == COMPILER:
            shape = ast.literal_eval(re.search(r'let shape = (b".*?") ;', rows["emit_validator"]["canonicalBody"])[1])
            assert len(shape) == 4442 and not shape.endswith(b" ")
            assert 64 + 178 + 100 + 4 * 136 + 56 + len(shape) + 1 == 5385
            assert reviewed["command_leaf"][1] == reviewed["command_full"][1]
            assert reviewed["guard_dispatch"][1] == reviewed["guard_rewrite"][1]
            assert reviewed["rewrite_launcher"][1] in reviewed["row_projector"][1]

        lines.extend(["", f"## {name}", "", f"Version `{VERSIONS[name]}`", "",
                      "| Function | Option | Byte bound | Direct callers | Other upstream callers |",
                      "| --- | --- | --- | --- | --- |"])
        for key in targets:
            role, cap = reviewed[key]
            direct = {k for k in edges if key in edges[k]}
            upstream = set(direct)
            while True:
                added = {k for k in edges if edges[k] & upstream} - upstream
                if not added:
                    break
                upstream.update(added)
            assert key not in upstream
            lines.append(f"| `{key}` | {role} | `{cap}` | {labels(direct)} | {labels(upstream - direct)} |")
            seen.add(key)
        lines.extend(["", "### Exact rows", "",
                      "Hashes below identify the implementation, semantic body and regenerated named text, in order.", ""])
        for key, signature in targets.items():
            r = rows[key]
            named = sha256(r["canonicalBody"].encode()).hexdigest()
            ops = sorted({ref["qualified_interface"] for ref in r.get("packageReferences", [])})
            assert "stdlib.to_vec" in ops
            lines.extend([f"- `{key}{signature}`",
                          f"  - `{r['implHash']}`",
                          f"  - `{r['bodyHash']}`",
                          f"  - `{named}`",
                          "  - Local calls " + labels(edges[key]),
                          "  - Package calls " + labels(ops)])
    assert set(reviewed) == seen and len(seen) == 43
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--packages", type=Path)
    parser.add_argument("--store", choices=["file", "sqlite"], default="file")
    args = parser.parse_args()
    if args.server:
        args.raw.mkdir(parents=True)
        capture(args.server.resolve(), args.packages.resolve(), args.store, args.raw)
    print(packet({name: json.loads((args.raw / f"{name}.json").read_bytes()) for name in VERSIONS}), end="")

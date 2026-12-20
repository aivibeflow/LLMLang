"""Bind exact production call occurrences to normal builds and native observations."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
TEMPLATES = json.loads((HERE / "bodies.json").read_text())
SOURCE_REVISION = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
ROOT_TESTS = "draft/build/server/tests"
TRACE_SOURCE = "research/compiler-and-translation/RT-13/PRODUCTION-CHECKED-ADD-01/rustc_trace.py"
PINS = ("draft/build/server/mcp_client.py", f"{ROOT_TESTS}/mcp_e2e.py",
        f"{ROOT_TESTS}/mcp_test_daemon.py", f"{ROOT_TESTS}/c_import_target.py",
        f"{ROOT_TESTS}/associated_operations_target.py", TRACE_SOURCE)
SYMBOLS = {"reset_cell": "rt13_occurrence_reset", "read_cell": "rt13_occurrence_read",
           "write_cell": "rt13_occurrence_write", "finish": "rt13_occurrence_finish"}
OPERATIONS = {"preserving": 2, "node_only": 1, "value_key": 2}
CASE_KEYS = ("before", "after", "mode")


def identity(path):
    """Identify exact build or source files."""
    return {"sha256": sha256(path.read_bytes()).hexdigest(), "bytes": path.stat().st_size}


def run_reference(case, variant):
    """Build the independent ordered operation list on the finite domain."""
    before, after, mode = case
    write_sets = ([], [after], [after, before])
    writes = write_sets[mode]
    final = writes[-1] if writes else before
    first_effect = [["read", before]]
    keep_second = variant == "preserving" or (variant == "value_key" and final != before)
    last_effect = [["read", final]] if keep_second else []
    return {"returned": [before, final if keep_second else before], "cell": final,
            "effects": first_effect + [["write", value] for value in writes] + last_effect}


def decode(packed):
    """Decode two result positions, final cell and every ordered journal digit."""
    assert 0 <= packed < (32**4) * 64
    frame, second = divmod(packed, 4)
    frame, first = divmod(frame, 4)
    events, cell = divmod(frame, 4)
    effects = []
    while events:
        events, term = divmod(events, 32)
        if 10 <= term <= 12:
            effects.append(["read", term - 10])
        else:
            assert 20 <= term <= 22
            effects.append(["write", term - 20])
    return {"returned": [first, second], "cell": cell, "effects": effects[::-1]}


def author(client, archive):
    """Publish the ordinary imported and authored functions with plain contracts."""
    from associated_operations_target import function
    from c_import_target import EDITION, PLAIN, VERSION, binding, declaration
    from mcp_e2e import apply_request, read_object, scope

    workspace = client.call("create_package", {"name": "cell_occurrences", "language_version": EDITION})
    operations = [VERSION, PLAIN]
    for name, symbol in SYMBOLS.items():
        operations.extend([declaration(name, symbol, archive), *binding(name, target=True)])
    for name, record in TEMPLATES.items():
        body = record["canonicalBody"]
        operations.extend([function(name, "(before: I32, after: I32, mode: I32) -> I32", body),
                           *binding(name, exported=True)])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "occurrence-fixture", operations))
    ids = edited["identities"]
    report = client.call("verify_workspace", scope(edited))
    assert report["report"]["ok"] and report["report"]["report"]["status"] == "ASSUMPTIONS_RECORDED"
    committed = client.call("commit_workspace", scope(edited))
    imported = client.call("import_package", {"path": committed["package_path"]})
    snapshot = committed["snapshot_id"]
    assert imported["snapshot_id"] == snapshot
    root_uri = f"llmlang://snapshot/{snapshot}/object"
    tables = client.call("inspect_spg", {"snapshot_id": snapshot})["tables"]
    graph = {}
    for name, record in TEMPLATES.items():
        node = read_object(client, f"{root_uri}/functions/{ids[name]}")
        body = node["row"]["canonical_body"]
        assert "".join(body.split()) == "".join(record["canonicalBody"].split())
        sites = [match.start() for match in re.finditer(r"cell_occurrences\s*::\s*read_cell\s*\(\s*0i32\s*\)", body)]
        assert len(sites) == OPERATIONS[name]
        edges = [edge["uri"].split("/")[-1] for edge in node["outgoing"] if edge["relation"] == "Callee"]
        assert len(edges) == len(set(edges)) == 4 and set(edges) == {ids[callee] for callee in SYMBOLS}
        selected, = [row for row in tables["bindings"].values() if row["interfaceHash"] == ids[name + "_api"]]
        assert selected["implHash"] == ids[name]
        export, = [row for row in tables["exports"].values() if row["interfaceHash"] == ids[name + "_api"]]
        assert export["declaration"]["symbol"] == f"llmlang_c_{name}"
        graph[name] = {"canonicalBody": body, "read_occurrence_offsets": sites, "callees": sorted(edges),
                       "binding": selected, "c_export": export}
    return snapshot, graph, {name: ids[name] for name in SYMBOLS}, {
        "report": report["report"]["report"]["status"], "primitive_boundaries": report["report"]["report"]["primitive_boundaries"],
        "reimport_status": imported["verification_status"]}


def rust_occurrences(generated, graph, provider):
    """Connect each export and stored caller to the exact emitted direct calls."""
    read = f"llmlang_source_{provider['read_cell']}"
    results = {}
    for name, subject in graph.items():
        caller = "llmlang_source_" + subject["binding"]["implHash"]
        export = f"llmlang_c_{name}"
        match = re.search(r'# \[export_name = "' + export + r'"\][^{]*\{\s*(' + caller + r'\b)', generated)
        assert match, export
        start = generated.index(f"fn {caller} (")
        tail = generated[start:]
        body_start = tail.index("{")
        depth = 0
        for stop, symbol in enumerate(tail[body_start:], body_start):
            depth += (symbol == "{") - (symbol == "}")
            if depth == 0:
                break
        function = tail[:stop + 1]
        hits = [word.start() for word in re.finditer(r"\b" + read + r"\s*\(\s*0i32\s*\)", function)]
        assert len(hits) == OPERATIONS[name], (name, generated[start:start+3000])
        results[name] = {"rust_fn": caller, "read_target": read, "read_offsets_in_rust_fn": hits,
                         "c_export": export}
    return results


def execute(artifact, graph, cases):
    """Check the actual ABI results and distinguish narrow and effect-observing policies."""
    native = ctypes.CDLL(str(artifact))
    output = {}
    for name in graph:
        function = getattr(native, "llmlang_c_" + name)
        function.argtypes = [ctypes.c_int32] * 3
        function.restype = ctypes.c_int32
        rows = []
        for case in cases:
            packed = function(*case)
            observed = decode(packed)
            assert observed == run_reference(case, name), (name, case, packed, observed)
            rows.append({"input": case, "packed": packed, "observation": observed})
        output[name] = rows
    return output


def build_all(client, args, root, snapshot, graph, provider, cases, archive):
    """Capture genuine compiler inputs and execute one native artifact at a time."""
    capture, trace = root / "generated.rs", root / "trace.jsonl"
    levels = {}
    for mode, optimize in (("O0", False), ("O3", True)):
        trace.write_text("")
        client.install_archives(archive)
        result = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                             "artifact_kind": "c_shared", "optimize": optimize})
        artifact = Path(result["artifact"])
        try:
            assert result["snapshot_id"] == snapshot and result["verification_status"] == "unchecked"
            compiler, = [json.loads(line) for line in trace.read_text().splitlines()]
            assert ("opt-level=3" in compiler["args"]) == optimize
            assert {key: compiler[key] for key in ("sha256", "bytes")} == identity(capture)
            generated = capture.read_text()
            resolved = rust_occurrences(generated, graph, provider)
            dyn = subprocess.check_output([args.readelf, "--dyn-syms", "-W", artifact], text=True)
            assert all(re.search(r"\bFUNC\s+GLOBAL\s+DEFAULT\s+[0-9]+\s+" + node["c_export"] + r"$",
                                 dyn, re.MULTILINE) for node in resolved.values())
            levels[mode] = {"artifact": identity(artifact), "compiler": compiler, "rust_bindings": resolved,
                            "build_status": result["verification_status"], "rows": execute(artifact, graph, cases)}
        finally:
            artifact.unlink()
    assert levels["O0"]["compiler"]["sha256"] == levels["O3"]["compiler"]["sha256"]
    assert levels["O0"]["rows"] == levels["O3"]["rows"]
    if args.generated:
        args.generated.write_bytes(capture.read_bytes())
    return levels


def main():
    """Run the experiment from an exact ordinary Toolchain source baseline."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "readelf"):
        parser.add_argument(f"--{name}", required=True, type=lambda entry: Path(entry).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    assert identity(args.server)["sha256"] == SERVER_SHA
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", SOURCE_REVISION,
                                       PLAN["baseline"], "--", "draft/src/server", "draft/src/library",
                                       "draft/build/server/Cargo.lock"])
    dependencies = {}
    for relative in PINS:
        expected = subprocess.check_output(["git", "-C", args.checkout, "show", PLAN["baseline"] + ":" + relative])
        assert (args.checkout / relative).read_bytes() == expected
        dependencies[relative] = sha256(expected).hexdigest()
    sys.path.insert(0, str(args.checkout / ROOT_TESTS))
    from c_import_target import make_archive
    from mcp_e2e import server, shutdown_suite_daemons

    cases = list(product(*(PLAN["domain"][key] for key in CASE_KEYS)))
    with TemporaryDirectory(prefix="llmlang-production-read-occurrences-") as temporary:
        root = Path(temporary)
        wrapper = root / "rustc"
        wrapper.write_text(f"#!{sys.executable}\n" + (args.checkout / TRACE_SOURCE).read_text())
        wrapper.chmod(0o700)
        archive = make_archive(root, "rt13_read_occurrence_observer", (HERE / "observer.c").read_text(), "-O2")
        arch_id = identity(archive)
        toggles = {"RUSTC": str(wrapper), "LLMLANG_ADD_RUSTC": str(args.rustc),
                   "LLMLANG_ADD_TRACE": str(root / "trace.jsonl"), "LLMLANG_ADD_CAPTURE": str(root / "generated.rs")}
        try:
            with patch.dict(os.environ, toggles), server(args.server, root / "catalog") as client:
                snapshot, graph, provider, report = author(client, archive)
                levels = build_all(client, args, root, snapshot, graph, provider, cases, archive)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "baseline": PLAN["baseline"], "input_pins": dependencies, "archive": arch_id, "server": identity(args.server),
        "toolchain": {"rustc": subprocess.check_output([args.rustc, "--version"], text=True).strip(),
                      "cc": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
                      "readelf": subprocess.check_output([args.readelf, "--version"], text=True).splitlines()[0],
                      "python": platform.python_version(), "kernel": platform.release()},
        "fixture": {name: identity(HERE / name) for name in ("check.py", "protocol.json", "bodies.json", "observer.c")},
        "graph": graph, "snapshot": snapshot, "providers": provider, "ordinary_verification": report, "modes": levels,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

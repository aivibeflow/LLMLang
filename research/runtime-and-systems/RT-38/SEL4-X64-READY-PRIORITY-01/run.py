"""Build the candidate through normal MCP and check exact hosted scalar ABI behavior."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import combinations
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
ROOT = HERE.parents[3]
TRACE = ROOT / "research/compiler-and-translation/RT-13/PRODUCTION-CHECKED-ADD-01/rustc_trace.py"
SERVER_PIN = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
NAMES = ("select_ready", "wrong_bank", "lowest_group", "no_summary_guard")
WORDS = ("hi", "mid_hi", "mid_lo", "lo")
GRAPH_TABLES = (
    "functions.json", "function_signatures.json", "interfaces.json", "bindings.json",
    "exports.json", "contracts.json", "package.json",
)

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons


def identity(path):
    """Return an exact reusable file identity."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def source_bodies(base):
    """Change only the physical bank, group priority or consistency check."""
    branches = [line for line in base.splitlines(keepends=True) if "top_bit" in line]
    assert len(branches) == 4 and "".join(branches) in base
    guard = base.split(branches[0], 1)[0].removeprefix("{\n")
    alternate_branches = [
        line.replace(f"top_bit({left})", f"top_bit({right})")
        for line, left, right in zip(branches, WORDS, reversed(WORDS), strict=True)
    ]
    return dict(zip(NAMES, (
        base,
        base.replace("".join(branches), "".join(alternate_branches)),
        base.replace("".join(branches), "".join(reversed(branches))),
        base.replace(guard, ""),
    ), strict=True))


def vectors():
    """Freeze all singleton/pair cases, dense occupancy masks and malformed summaries."""
    cases = []
    for population in range(3):
        for priorities in combinations(range(256), population):
            words = [0] * 4
            for priority in priorities:
                words[priority // 64] |= 1 << (priority % 64)
            summary = sum(1 << group for group in range(4) if words[group])
            cases.append((f"population_{population}", (summary, *reversed(words))))
    for mask in range(16):
        words = [(0x8000000000000003 >> group) * (mask >> group & 1) for group in range(4)]
        cases.append(("dense_occupancy", (mask, *reversed(words))))
        for invalid_bit in (0, 1, 2, 3, 4, 63):
            cases.append(("incoherent_summary", (mask ^ (1 << invalid_bit), *reversed(words))))
    return cases


def reference(inputs):
    """Flatten the input, then enumerate candidate priorities in abstract ascending order."""
    summary, *physical = inputs
    image = int.from_bytes(
        b"".join(word.to_bytes(8, "little") for word in reversed(physical)), "little"
    )
    ready = [priority for priority in range(256) if (image >> priority) & 1]
    banks = {priority // 64 for priority in ready}
    if summary != sum(2 ** bank for bank in banks):
        return -2
    return ready[-1] if ready else -1


def source_graph(client, definition):
    """Author, commit and import the exact source and bind canonical bodies to exports."""
    bodies = source_bodies(definition["entry_body"])
    workspace = client.call("create_package", {"name": definition["package"], "language_version": "2.5.8.1.1"})
    helper = ("top_bit", definition["helper_body"], definition["helper_signature"])
    refusals = {}
    for filename, diagnostic in (
        ("initial-rejected-selector.json", "expected a plain immutable local name"),
        ("mask-rejected-selector.json", "unsupported scalar operator"),
    ):
        rejected = json.loads((HERE / filename).read_text())
        result = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, filename, [
            VERSION, PLAIN, function(helper[0], helper[2], rejected["helper_body"]), *binding(helper[0]),
        ]), succeeds=False)
        assert result["code"] == "ValidationFailed" and diagnostic in result["message"], result
        refusals[filename] = result
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "top-bit", [
        VERSION, PLAIN, function(helper[0], helper[2], helper[1]), *binding(helper[0]),
    ]))
    helper_hash = authored["identities"][helper[0]]
    contract_hash = authored["identities"]["plain"]
    prefix = f'call("{helper_hash}", "{contract_hash}", '
    bodies = {name: body.replace("ready_priority::top_bit(", prefix) for name, body in bodies.items()}
    ops = [PLAIN]
    for name, body in bodies.items():
        ops.extend([function(name, definition["entry_signature"], body), *binding(name, exported=True)])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], authored["revision"],
                                                           "ready-priority", ops))
    snapshot = client.call("commit_workspace", scope(edited))
    directory = Path(snapshot["package_path"])
    imported = client.call("import_package", {"path": str(directory)})
    assert imported["snapshot_id"] == snapshot["snapshot_id"]
    tables = {name: json.loads((directory / name).read_text()) for name in GRAPH_TABLES}
    edges = {}
    for name, body in [*bodies.items(), helper[:2]]:
        interface, = [row for row in tables["interfaces.json"] if row["name"].split(".")[-1] == name]
        selected, = [row for row in tables["bindings.json"] if row["interfaceHash"] == interface["interfaceHash"]]
        implementation, = [row for row in tables["functions.json"] if row["implHash"] == selected["implHash"]]
        raw = implementation["canonicalBody"]
        stored = raw["source"] if isinstance(raw, dict) else raw
        assert stored.strip() == body.strip(), (stored, body)
        export = [row for row in tables["exports.json"] if row["interfaceHash"] == interface["interfaceHash"]]
        assert len(export) == int(name in NAMES)
        edges[name] = {"interface": interface["interfaceHash"], "binding": selected,
                       "implementation": implementation["implHash"], "export": export,
                       "signature": implementation["functionSignatureHash"],
                       "provided_contract": implementation["providedContractHash"],
                       "canonical_body_sha256": sha256(stored.encode()).hexdigest()}
    return snapshot, {"source_validation_refusals": refusals, "tables": {name: identity(directory / name) for name in GRAPH_TABLES},
                      "snapshot": snapshot["snapshot_id"], "entries": edges}


def native_rows(file, cases, references):
    """Execute the exact exported symbols and preserve disagreements and trace identities."""
    library = ctypes.CDLL(str(file))
    rows = {}
    for name in NAMES:
        entry = getattr(library, "llmlang_c_" + name)
        entry.argtypes = [ctypes.c_uint64] * 5
        entry.restype = ctypes.c_int64
        digest = sha256()
        groups = {}
        for (category, arguments), expected in zip(cases, references, strict=True):
            observed = entry(*arguments)
            row = groups.setdefault(category, {"cases": 0, "differences": 0})
            row["cases"] += 1
            digest.update(json.dumps([category, arguments, expected, observed], separators=(",", ":")).encode())
            if observed != expected:
                row["differences"] += 1
                row.setdefault("first_difference", {"input": arguments, "expected": expected, "observed": observed})
        empty_with_upper_bit = (1 << 63, 0, 0, 0, 0)
        rows[name] = {"groups": groups, "observations_sha256": digest.hexdigest(),
                      "empty_with_summary_bit_63": entry(*empty_with_upper_bit)}
    return rows


def build(client, work, level, snapshot, graph, cases, references):
    """Observe the ordinary rustc input and check each exported source adapter."""
    trace = work / "trace.jsonl"
    trace.write_text("")
    output = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": bool(level)})
    assert (output["snapshot_id"], output["verification_status"]) == (snapshot["snapshot_id"], "unchecked")
    file = Path(output["artifact"])
    generated = work / "package.rs"
    compiler, = [json.loads(row) for row in trace.read_text().splitlines()]
    assert {key: compiler[key] for key in ("sha256", "bytes")} == identity(generated)
    assert ("opt-level=3" in compiler["args"]) == bool(level)
    elf = subprocess.check_output(["readelf", "-h", "--dyn-syms", "-W", file], text=True)
    assert "Advanced Micro Devices X86-64" in elf
    header = Path(output["header"])
    adapters = {}
    for name in NAMES:
        symbol = "llmlang_c_" + name
        edge = graph["entries"][name]
        assert edge["export"][0]["declaration"]["symbol"] == symbol
        assert re.search(r"\bFUNC\s+GLOBAL\s+DEFAULT\s+[0-9]+\s+" + symbol + r"$", elf, re.M)
        assert symbol in header.read_text()
        adapter, = re.findall(r'# \[export_name = "' + symbol
                              + r'"\].*?\{ match (llmlang_source_[0-9a-f]{64})', generated.read_text())
        assert adapter == "llmlang_source_" + edge["implementation"]
        adapters[symbol] = adapter
    observations = native_rows(file, cases, references)
    return {"artifact": identity(file), "header": identity(header), "compiler": compiler,
            "status": output["verification_status"], "adapters": adapters, "observations": observations}


def check_controls(observations):
    """Require the candidate answers and all preregistered counterexamples."""
    correct = observations["select_ready"]["groups"]
    assert all(row["differences"] == 0 for row in correct.values()), correct
    assert observations["wrong_bank"]["groups"]["population_1"]["first_difference"] == {
        "input": (1, 0, 0, 0, 1), "expected": 0, "observed": -1}
    assert observations["lowest_group"]["groups"]["population_2"]["first_difference"] == {
        "input": (3, 0, 0, 1, 1), "expected": 64, "observed": 0}
    for name in ("wrong_bank", "lowest_group"):
        assert observations[name]["groups"]["incoherent_summary"]["differences"] == 0
    missing = observations["no_summary_guard"]["groups"]
    assert all(row["differences"] == 0 for key, row in missing.items() if key != "incoherent_summary")
    assert missing["incoherent_summary"]["differences"] == 96
    assert observations["no_summary_guard"]["empty_with_summary_bit_63"] == -1
    assert all(observations[name]["empty_with_summary_bit_63"] == -2
               for name in ("select_ready", "wrong_bank", "lowest_group"))


def main():
    """Create two exact hosted builds serially and emit machine-readable evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "lean"):
        parser.add_argument(f"--{name}", type=lambda value: Path(value).resolve(strict=True), required=True)
    parser.add_argument("--generated-output", type=Path)
    opts = parser.parse_args()
    assert identity(opts.server)["sha256"] == SERVER_PIN
    cases = vectors()
    references = [reference(arguments) for _, arguments in cases]
    assert reference((1 << 63, 0, 0, 0, 0)) == -2
    definition = json.loads((HERE / "selector.json").read_text())
    with TemporaryDirectory(prefix="llmlang-ready-priority-") as temp:
        work = Path(temp)
        wrapper = work / "rustc"
        wrapper.write_text(f"#!{sys.executable}\n" + TRACE.read_text())
        wrapper.chmod(0o700)
        edits = {"RUSTC": str(wrapper), "LLMLANG_ADD_RUSTC": str(opts.rustc),
                 "LLMLANG_ADD_TRACE": str(work / "trace.jsonl"), "LLMLANG_ADD_CAPTURE": str(work / "package.rs")}
        try:
            with patch.dict(os.environ, edits), server(opts.server, work / "state") as client:
                snapshot, graph = source_graph(client, definition)
                levels = {str(level): build(client, work, level, snapshot, graph, cases, references)
                          for level in (0, 3)}
                if opts.generated_output:
                    opts.generated_output.write_bytes((work / "package.rs").read_bytes())
        finally:
            shutdown_suite_daemons()
    assert levels["0"]["observations"] == levels["3"]["observations"]
    assert levels["0"]["compiler"]["sha256"] == levels["3"]["compiler"]["sha256"]
    check_controls(levels["0"]["observations"])
    lean = subprocess.check_output([opts.lean, "Selector.lean"], cwd=HERE, text=True)
    assert "sorry" not in lean
    result = {"cases": len(cases), "graph": graph, "levels": levels,
              "cases_sha256": sha256(json.dumps(cases, separators=(",", ":")).encode()).hexdigest(),
              "server": identity(opts.server) | {"source_revision": SERVER_SOURCE},
              "rustc": subprocess.check_output([opts.rustc, "-Vv"], text=True).splitlines(),
              "lean": {"tool": subprocess.check_output([opts.lean, "--version"], text=True).strip(),
                       "axioms": lean.splitlines()},
              "readelf": subprocess.check_output(["readelf", "--version"], text=True).splitlines()[0],
              "python": platform.python_version(),
              "inputs": {file: identity(HERE / file) for file in ("selector.json", "criteria.json", "Selector.lean", "run.py",
                         "initial-rejected-selector.json", "mask-rejected-selector.json")},
              "rustc_trace": identity(TRACE)}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

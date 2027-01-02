"""Replay normal Toolchain checked-add artifacts against a frozen independent oracle."""

import argparse
from collections import Counter
import ctypes
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent
PLAN = json.loads((HERE / "criteria.json").read_text())
JIT = RT / "JIT-SHARED-CONFORMANCE-01"
PROOF = RT / "LLVM-CHECKED-ADD-SYMBOLIC-01"
SERVER_PIN = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
CTYPE = ctypes.c_uint32
CALLBACK = ctypes.CFUNCTYPE(None, CTYPE)
SIGNATURE = "(a: U32, b: U32, enabled: U32, callback: CFunction<U32,Unit>, slot: CMutPtr<U32>) -> U32"
VARIANTS = ("preserving", *PLAN["controls"])
LEVELS = (0, 3)
NAMES = ("status-slot", "status-effects", "complete-prior", "slot-visible-at-callback")
TABLES = ("functions.json", "function_signatures.json", "interfaces.json", "bindings.json", "exports.json",
          "contracts.json", "contract_rules.json", "verification_obligations.json",
          "verification_runs.json", "package.json")
FILES = ("criteria.json", "preserving.body.json", "Projection.lean", "rustc_trace.py", "run.py")

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons


def identity(path):
    """Record the exact digest and length of a file."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def replacement(text, old, new):
    """Alter one declared source occurrence only."""
    assert text.count(old) == 1, old
    return text.replace(old, new)


def control_bodies(base):
    """Construct independent input programs with exact documented mutation sites."""
    early = "        let _ = c_invoke(callback, a);\n"
    failure = "                return 1u32;\n"
    late = "        let _ = c_invoke(callback, value);\n"
    store = "        *slot = value;\n"
    reverse = replacement(base, early, "")
    reverse = replacement(reverse, failure, "                let _ = c_invoke(callback, a);\n" + failure)
    reverse = replacement(reverse, late, late + early)
    changed_store = replacement(base, failure, "                *slot = 0u32;\n" + failure)
    condition = "            if wide < -2147483648i64 || wide > 2147483647i64 {\n" + failure + "            }\n"
    unchecked = replacement(base, condition, "")
    before = replacement(base, late + store, store + late)
    return dict(zip(VARIANTS, (base, reverse, changed_store, unchecked, before), strict=True))


def source_graph(client, bodies):
    """Publish the exact declarations and resolve the selected graph rows before building."""
    workspace = client.call("create_package", {"name": "preservation_probe", "language_version": "2.5.8.1.1"})
    ops = [VERSION, PLAIN]
    for name, body in bodies.items():
        identifier = name.replace("-", "_")
        ops.extend([function(identifier, SIGNATURE, body), *binding(identifier, exported=True)])
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "checked-add", ops))
    report = client.call("verify_workspace", scope(authored))["report"]["report"]
    assumptions = sorted({(r["primitive"], r["status"]) for r in report["primitive_boundaries"]})
    assert ("unsafe_source", "ASSUMED") in assumptions, assumptions
    snapshot = client.call("commit_workspace", scope(authored))
    path = Path(snapshot["package_path"])
    imported = client.call("import_package", {"path": str(path)})
    assert imported["snapshot_id"] == snapshot["snapshot_id"]
    tables = {name: json.loads((path / name).read_text()) for name in TABLES}
    entries = {}
    for name, original in bodies.items():
        identifier = name.replace("-", "_")
        interface, = [row for row in tables["interfaces.json"] if row["name"] in (
            identifier, f"preservation_probe.{identifier}")]
        selected, = [row for row in tables["bindings.json"] if row["interfaceHash"] == interface["interfaceHash"]]
        implementation, = [row for row in tables["functions.json"] if row["implHash"] == selected["implHash"]]
        export, = [row for row in tables["exports.json"] if row["interfaceHash"] == interface["interfaceHash"]]
        raw = implementation["canonicalBody"]
        stored = raw["source"] if isinstance(raw, dict) else raw
        assert stored.strip() == original.strip(), (name, stored, original)
        entries[name] = {"interface": interface["interfaceHash"], "binding": selected,
                         "implementation": implementation["implHash"], "export": export,
                         "signature": implementation["functionSignatureHash"],
                         "provided_contract": implementation["providedContractHash"],
                         "canonical_body_sha256": sha256(stored.encode()).hexdigest()}
    graph = {"snapshot": snapshot["snapshot_id"], "tables": {n: identity(path / n) for n in TABLES},
             "entries": entries, "verification_primitive_boundaries": assumptions}
    return snapshot, graph


def expected_control(name, base, inputs, sentinel):
    """Predict each control in the reference semantics, including callback-visible writes."""
    effects = list(base["effects"])
    status = base["status"]
    value = base["out_slot"]
    at_callbacks = [sentinel] * len(effects)
    if name == "reverse-effects":
        effects.reverse()
    elif name == "store-on-overflow" and status:
        value = 0
    elif name == "drop-overflow-guard" and status:
        status = 0
        value = (inputs[0] + inputs[1]) & 0xffffffff
        effects.append(value)
        at_callbacks.append(sentinel)
    elif name == "store-before-final-callback" and not status:
        at_callbacks[-1] = value
    return {"status": status, "out_slot": value, "effects": effects, "callback_slots": at_callbacks}


def evaluate_native(artifact, vectors, references, sentinel):
    """Execute each fixed-width native entry with an independent foreign callback."""
    library = ctypes.CDLL(str(artifact))
    rows = {}
    for name in VARIANTS:
        entry = getattr(library, "llmlang_c_" + name.replace("-", "_"))
        entry.argtypes = [CTYPE, CTYPE, CTYPE, CALLBACK, ctypes.POINTER(CTYPE)]
        entry.restype = CTYPE
        counts = Counter()
        rejected = {}
        digest = sha256()
        for case, base in zip(vectors, references, strict=True):
            slot = CTYPE(sentinel)
            effects, slots = [], []

            def callback(payload):
                """Observe the exact value and caller-owned slot at callback time."""
                effects.append(payload)
                slots.append(slot.value)

            status = entry(*case, CALLBACK(callback), ctypes.byref(slot))
            seen = {"status": status, "out_slot": slot.value, "effects": effects, "callback_slots": slots}
            target = expected_control(name, base, case, sentinel)
            assert seen == target, (name, case, seen, target)
            preserving = expected_control("preserving", base, case, sentinel)
            digest.update(json.dumps([case, seen], separators=(",", ":")).encode())
            changed = {field for field in seen if seen[field] != preserving[field]}
            for label, fields in zip(NAMES, PLAN["policies"], strict=True):
                if changed.intersection(fields):
                    counts[label] += 1
                    rejected.setdefault(label, {"case": case, "reference": preserving, "observed": seen})
        rows[name] = {"cases": len(vectors), "trace_sha256": digest.hexdigest(),
                      "rejected": {policy: counts[policy] for policy in NAMES}, "first_counterexamples": rejected}
    return rows


def compile_native(client, args, work, snapshot, graph, level):
    """Capture the ordinary compiler call and bind its input to the exact native file."""
    trace, capture = work / "trace.jsonl", work / "package.rs"
    trace.write_text("")
    output = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                         "artifact_kind": "c_shared", "optimize": bool(level)})
    assert (output["snapshot_id"], output["verification_status"]) == (snapshot["snapshot_id"], "unchecked")
    assert not output.get("runtime_provider")
    record, = [json.loads(line) for line in trace.read_text().splitlines()]
    assert (record["sha256"], record["bytes"]) == (identity(capture)["sha256"], capture.stat().st_size)
    assert ("opt-level=3" in record["args"]) == bool(level)
    generated = capture.read_text()
    abi = Path(output["header"])
    adapters = {}
    for name, edge in graph["entries"].items():
        symbol = "llmlang_c_" + name.replace("-", "_")
        actual, = re.findall(
            r'# \[export_name = "' + symbol + r'"\].*?\{ unsafe \{ (llmlang_source_[0-9a-f]{64})',
            generated)
        assert edge["export"]["declaration"]["symbol"] == symbol
        assert actual == f"llmlang_source_{edge['implementation']}" and symbol in abi.read_text()
        adapters[symbol] = actual
    file = Path(output["artifact"])
    dynamic_symbols = subprocess.run([args.readelf, "--dyn-syms", "-W", file], capture_output=True,
                                     text=True, check=True).stdout
    assert all(re.search(r"\bFUNC\s+GLOBAL\s+DEFAULT\s+[0-9]+\s+" + symbol + r"$",
                         dynamic_symbols, re.MULTILINE) for symbol in adapters)
    facts = subprocess.run([args.readelf, "-hWd", file], capture_output=True, text=True, check=True).stdout
    assert "Advanced Micro Devices X86-64" in facts
    needed = [line.split("[", 1)[1].split("]", 1)[0] for line in facts.splitlines() if "(NEEDED)" in line]
    return file, {"artifact": identity(file), "header": identity(abi), "compiler": record,
                  "dynamic_dependencies": needed, "generated_adapters": adapters}


def main():
    """Build both optimized states through MCP, then check each active graph export."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "readelf"):
        parser.add_argument(f"--{name}", required=True, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated-output", type=Path)
    args = parser.parse_args()
    assert identity(args.server)["sha256"] == SERVER_PIN
    prior = runpy.run_path(str(JIT / "run.py"))
    archived = json.loads((JIT / "evidence.json").read_text())
    for path, sha in archived["oracle_sources_sha256"].items():
        assert identity(prior["FIXTURE"] / path)["sha256"] == sha
    model = prior["compile_source"](prior["SOURCE"].replace("operation", "checked_sadd"))
    vectors = prior["cases"]()
    references = [prior["reference"](model, case) for case in vectors]
    assert prior["digest_rows"](references) == archived["reference_sha256"] and len(vectors) == 4596
    text = "".join(f"{a} {b} {enabled}\n" for a, b, enabled in vectors)
    assert sha256(text.encode()).hexdigest() == archived["input_sha256"]
    bodies = control_bodies(json.loads((HERE / "preserving.body.json").read_text())["canonicalBody"])
    with TemporaryDirectory(prefix="llmlang-production-checked-add-") as temp:
        work = Path(temp)
        rustc = work / "rustc"
        rustc.write_text(f"#!{sys.executable}\n" + (HERE / "rustc_trace.py").read_text())
        rustc.chmod(0o700)
        edits = {"RUSTC": str(rustc), "LLMLANG_ADD_RUSTC": str(args.rustc),
                 "LLMLANG_ADD_TRACE": str(work / "trace.jsonl"), "LLMLANG_ADD_CAPTURE": str(work / "package.rs")}
        try:
            with patch.dict(os.environ, edits), server(args.server, work / "state") as client:
                snapshot, graph = source_graph(client, bodies)
                levels = {}
                for level in LEVELS:
                    file, record = compile_native(client, args, work, snapshot, graph, level)
                    sentinel = prior["reference"](model, (0x7fffffff, 1, 1))["out_slot"]
                    native = evaluate_native(file, vectors, references, sentinel)
                    levels[str(level)] = record | {"observations": native}
                if args.generated_output is not None:
                    args.generated_output.write_bytes((work / "package.rs").read_bytes())
        finally:
            shutdown_suite_daemons()
    a, b = (levels[str(level)] for level in LEVELS)
    assert a["compiler"]["sha256"] == b["compiler"]["sha256"]
    assert a["observations"] == b["observations"]
    counts = a["observations"]
    assert counts["preserving"]["rejected"] == dict.fromkeys(NAMES, 0)
    assert counts["reverse-effects"]["rejected"]["complete-prior"] == 3661
    assert counts["store-on-overflow"]["rejected"]["complete-prior"] == 885
    assert counts["drop-overflow-guard"]["rejected"]["complete-prior"] == 885
    assert counts["store-before-final-callback"]["rejected"]["complete-prior"] == 0
    assert counts["store-before-final-callback"]["rejected"]["slot-visible-at-callback"] > 0
    workflow = ROOT / ".github/workflows/rt13-optimization-research-replay.yml"
    previous_ci = RT / "OPTIMIZATION-REPLAY-01/hosted-ci.json"
    print(json.dumps({
        "id": PLAN["id"], "baseline": PLAN["baseline"], "profile": "2.5.8.1.1", "symbols": SIGNATURE,
        "host": {"arch": platform.machine(), "kernel": platform.release(), "python": platform.python_version()},
        "inputs": {name: identity(HERE / name) for name in FILES},
        "reference_input_sha256": archived["input_sha256"], "reference_result_sha256": archived["reference_sha256"],
        "source_interpreter": archived["oracle_sources_sha256"], "graph": graph, "levels": levels,
        "server": identity(args.server) | {"source": SERVER_SOURCE},
        "rustc": identity(args.rustc) | {"version": subprocess.check_output([args.rustc, "-vV"], text=True).strip()},
        "projection_proof": identity(HERE / "projection-axioms.txt"),
        "symbolic_prior": identity(PROOF / "evidence.json"),
        "hosted_ci": identity(previous_ci) | {"workflow": identity(workflow),
                     "exact_replayed_ledgers": json.loads(previous_ci.read_text())["exact_ledgers"],
                     "new_binding_covered": False},
    }, indent=2))


if __name__ == "__main__":
    main()

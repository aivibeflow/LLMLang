"""Recreate exact callees and test the ordinary hosted caller with a list-of-queues oracle."""

import argparse
import ctypes
from hashlib import sha256
from itertools import combinations, product
import json
import os
from pathlib import Path
import platform
import re
from shutil import copyfile
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIORITY = HERE.parent / "SEL4-X64-READY-PRIORITY-01"
HEAD = HERE.parent / "SEL4-X64-QUEUE-HEAD-01"
TRACE = ROOT / "research/compiler-and-translation/RT-13/PRODUCTION-CHECKED-ADD-01/rustc_trace.py"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
EXPORTS = ("compose", "swap_payloads")

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def identity(path):
    """Bind archived and generated materials to their exact bytes."""
    data = path.read_bytes()
    return {"sha256": sha256(data).hexdigest(), "bytes": len(data)}


def read(path):
    """Decode one scoped fixture or receipt."""
    return json.loads(path.read_text())


def prefix(implementation, contract):
    """Form the prior scalar exact-call prefix."""
    return f'call("{implementation}", "{contract}", '


def entry(name, signature, body, contract=None, exported=False):
    """Create an implementation and interface with identical scoped contract references."""
    declaration = function(name, signature, body)
    interface, *rest = binding(name, exported=exported)
    if contract:
        declaration["provided_contract"] = local(contract)
        interface["public_contract"] = local(contract)
    return [declaration, interface, *rest]


def author(client):
    """Bind the prior implementation/contract/signature identities before authoring new call edges."""
    ready = read(PRIORITY / "evidence.json")["graph"]["entries"]
    ready_fixture = read(PRIORITY / "selector.json")
    head = read(HEAD / "evidence.json")["graph"]
    head_fixture = read(HEAD / "fixture.json")
    helper, prior = (ready[name] for name in ("top_bit", "select_ready"))
    head_id = head["resolved"]["queue_head"]
    head_contract = head["resolved"]["projection"]
    implementation_ids = {
        "top_bit": helper["implementation"], "select_ready": prior["implementation"], "queue_head": head_id,
    }
    pinned_contracts = {"plain": prior["provided_contract"], "projection": head_contract}
    stage_contracts = [PLAIN, {"op": "put_contract", "id": "projection", "rules": [
        {"kind": "ensures", "predicate": head_fixture["postcondition"]},
    ]}]
    workspace = client.call("create_package", {"name": "scheduler_compose", "language_version": "2.5.8.1.1"})
    ready_body = ready_fixture["entry_body"].replace(
        "ready_priority::top_bit(", prefix(helper["implementation"], helper["provided_contract"])
    )
    operations = [
        VERSION, *stage_contracts,
        *entry("top_bit", ready_fixture["helper_signature"], ready_fixture["helper_body"]),
        *entry("select_ready", ready_fixture["entry_signature"], ready_body),
        *entry("queue_head", head_fixture["signature"], head_fixture["body"], "projection"),
    ]
    current = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "retained", operations))
    assert all(current["identities"][name] == identifier
               for name, identifier in (implementation_ids | pinned_contracts).items()), current
    fixture = read(HERE / "caller.json")
    template = fixture["template"]
    first = "first_head, first_second, first_state"
    second = "second_head, second_second, second_state"
    assert template.count(first) == template.count(second) == 1
    crossed = template.replace(first, "OTHER_PAYLOAD").replace(second, first).replace("OTHER_PAYLOAD", second)
    scalar_body = template.replace(
        "match PRIORITY_CALL(summary, hi, mid_hi, mid_lo, lo) {\n"
        "        Ok(value) => value,\n        Err(_) => return -1i64,\n    }",
        "PRIORITY_CALL(summary, hi, mid_hi, mid_lo, lo)",
    )
    declaration = entry("compose", fixture["signature"], scalar_body.replace(
        "PRIORITY_CALL(", prefix(prior["implementation"], prior["provided_contract"])
    ).replace("HEAD_CALL(", prefix(head_id, head_contract)), exported=True)
    refuses = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], current["revision"], "scalar-exact-call-refusal", [PLAIN, *declaration]),
        succeeds=False)
    assert "use a native package binding to call a total scalar function" in refuses["message"], refuses
    body = {}
    declarations = [PLAIN]
    for name, text in zip(EXPORTS, (template, crossed), strict=True):
        body[name] = text.replace("PRIORITY_CALL(", "scheduler_compose::select_ready(").replace(
            "HEAD_CALL(", "scheduler_compose::queue_head("
        )
        declarations.extend(entry(name, "safe " + fixture["signature"], body[name], exported=True))
    current = client.call("apply_change_set", apply_request(workspace["workspace_id"], current["revision"],
                                                            "caller-edges", declarations))
    snapshot = client.call("commit_workspace", scope(current))
    folder = Path(snapshot["package_path"])
    imported = client.call("import_package", {"path": str(folder)})
    assert imported["snapshot_id"] == snapshot["snapshot_id"]
    functions = {row["implHash"]: row for row in read(folder / "functions.json")}
    hash_names = implementation_ids | {name: current["identities"][name] for name in EXPORTS}
    for name, expected_body in body.items():
        assert functions[hash_names[name]]["canonicalBody"] == expected_body
    for name in ("top_bit", "select_ready"):
        stored = functions[hash_names[name]]
        assert sha256(stored["canonicalBody"].encode()).hexdigest() == ready[name]["canonical_body_sha256"]
        assert stored["functionSignatureHash"] == ready[name]["signature"]
        assert stored["providedContractHash"] == ready[name]["provided_contract"]
    assert functions[head_id] == head["function"]
    exports = read(folder / "exports.json")
    bindings = read(folder / "bindings.json")
    for name in EXPORTS:
        exported, = [row for row in exports if row["declaration"]["symbol"] == "llmlang_c_" + name]
        bound, = [row for row in bindings if row["interfaceHash"] == exported["interfaceHash"]]
        assert bound["implHash"] == hash_names[name]
    recorded_names = ("functions.json", "interfaces.json", "function_signatures.json", "bindings.json",
                      "exports.json", "contracts.json", "contract_rules.json", "verification_runs.json")
    return snapshot, {"snapshot": snapshot["snapshot_id"], "implementations": hash_names,
                      "contracts": pinned_contracts, "bodies": body, "scalar_route_refusal": refuses,
                      "tables": {name: identity(folder / name) for name in recorded_names if (folder/name).exists()}}


def queue(priority, state=None):
    """Construct one exact projected list with two distinct fixture identities."""
    head_state = state if state is not None else 1 + priority % 2
    return priority, ((1000 + priority, head_state), (5000 + priority, 1))


def reference(queues):
    """Select a queue by list priority and its head by list order."""
    if not queues:
        return 0
    first, *_ = max(queues, key=lambda assigned: assigned[0])[1]
    identifier, phase = first
    return identifier if {1: "Running", 2: "Restart"}.get(phase) else -1


def wire(queues, records=None):
    """Project concrete test lists into conventional reversed words and separate records."""
    physical = [0, 0, 0, 0]
    summary = 0
    for priority, _ in queues:
        group, bit = divmod(priority, 64)
        physical[3 - group] |= 1 << bit
        summary |= 1 << group
    flattened = []
    for row in records if records is not None else queues:
        if row is None:
            flattened.extend((-1, 0, 0, 0))
        else:
            priority, items = row
            flattened.extend((priority, items[0][0], items[1][0], items[0][1]))
    flattened.extend([-1, 0, 0, 0] * (2 - len(flattened) // 4))
    return (summary, *physical, *flattened)


def cases():
    """Enumerate both orders for every distinct queue priority pair."""
    yield "idle", wire(()), reference(())
    for priority in range(256):
        queues = (queue(priority),)
        for slots in ((queues[0], None), (None, queues[0])):
            yield "singleton", wire(queues, slots), reference(queues)
    for first, second in combinations(range(256), 2):
        for queues in ((queue(first), queue(second)), (queue(second), queue(first))):
            yield "pair", wire(queues), reference(queues)
    for first_state, second_state in product((1, 2), repeat=2):
        first, second = queue(63, first_state), queue(64, second_state)
        for queues in ((first, second), (second, first)):
            yield "eligible_phase_pair", wire(queues), reference(queues)
    queues = (queue(63), queue(64))
    regular = wire(queues)
    yield "missing_highest", wire(queues, (queues[0], None)), -1
    yield "duplicate_highest", wire(queues, (queues[1], queues[1])), -1
    yield "incoherent_summary", (regular[0] ^ (1 << 63), *regular[1:]), -1
    refusal = (queue(63), queue(64, 0))
    yield "ineligible_highest", wire(refusal), reference(refusal)
    yield "unrelated_rows", wire(queues, (queue(0), queue(1))), -1


def native(client, work, snapshot, graph, generated_path):
    """Bind source calls to generated Rust and run both exact exports."""
    build = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                                         "artifact_kind": "c_shared", "optimize": True})
    assert build["snapshot_id"] == snapshot["snapshot_id"]
    file = Path(build["artifact"])
    generated = work / "package.rs"
    compiler, = (json.loads(line) for line in (work / "trace.jsonl").read_text().splitlines())
    assert identity(generated) == {key: compiler[key] for key in ("bytes", "sha256")}
    assert "opt-level=3" in compiler["args"]
    if generated_path:
        generated_path.write_bytes(generated.read_bytes())
    assembler = generated.read_text()
    symbols = subprocess.check_output(["readelf", "-h", "--dyn-syms", "-W", file], text=True)
    assert "Advanced Micro Devices X86-64" in symbols
    library = ctypes.CDLL(str(file))
    functions = {}
    edges = {}
    for name in EXPORTS:
        symbol = "llmlang_c_" + name
        implementation = "llmlang_source_" + graph["implementations"][name]
        assert re.search(r"\bFUNC\s+GLOBAL\s+DEFAULT\s+[0-9]+\s+" + symbol + r"$", symbols, re.M)
        adapter, = re.findall(r'# \[export_name = "' + symbol + r'"\].*?\{ (?:match )?(llmlang_source_[0-9a-f]{64})',
                              assembler)
        assert adapter == implementation
        caller, = re.findall(r"fn " + implementation + r"\b(.*?)(?=(?:pub )?fn llmlang_source_|# \[export_name|$)", assembler, re.S)
        for callee, count in (("select_ready", 1), ("queue_head", 3)):
            exact = "llmlang_source_" + graph["implementations"][callee]
            assert len(re.findall(r"\b" + exact + r" *\(", caller)) == count, (name, callee, caller)
        edges[name] = {"adapter": adapter, "select_ready_callsites": 1, "queue_head_callsites": 3}
        fn = getattr(library, symbol)
        fn.argtypes = [ctypes.c_uint64] * 5 + [ctypes.c_int64] * 8
        fn.restype = ctypes.c_int64
        functions[name] = fn
    grouped = {}
    digest = sha256()
    for label, inputs, expected in cases():
        seen, crossed = (functions[name](*inputs) for name in EXPORTS)
        assert seen == expected, (label, inputs, seen, expected)
        if label in ("pair", "eligible_phase_pair"):
            assert crossed != expected and crossed in (inputs[6], inputs[10]), (inputs, crossed, expected)
        counts = grouped.setdefault(label, {"cases": 0, "control_differences": 0})
        counts["cases"] += 1
        if crossed != expected:
            counts["control_differences"] += 1
            counts.setdefault("first_witness", {"inputs": inputs, "expected": expected, "control": crossed})
        digest.update(json.dumps([label, inputs, expected, seen, crossed], separators=(",", ":")).encode())
    return {"artifact": identity(file), "header": identity(Path(build["header"])),
            "verification_status": build["verification_status"], "rustc": compiler, "edges": edges,
            "groups": grouped, "ordered_trace_sha256": digest.hexdigest()}


def prove(options, work):
    """Load the unchanged prior Lean models as modules before checking composition."""
    for module in (PRIORITY / "Selector.lean", HEAD / "QueueHead.lean", HERE / "Compose.lean"):
        copyfile(module, work / module.name)
    edits = {"LEAN_PATH": str(work)}
    with patch.dict(os.environ, edits):
        for name in ("Selector", "QueueHead"):
            subprocess.check_output([options.lean, "-o", f"{name}.olean", f"{name}.lean"], cwd=work, text=True)
        proof = subprocess.check_output([options.lean, "Compose.lean"], cwd=work, text=True)
    assert "sorry" not in proof
    return {"version": subprocess.check_output([options.lean, "--version"], text=True).strip(),
            "axioms": proof.splitlines()}


def main():
    """Replay exact source dependencies, composition and proof on pinned tools."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "lean"):
        parser.add_argument(f"--{name}", required=True, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--generated-output", type=Path)
    opts = parser.parse_args()
    assert identity(opts.server)["sha256"] == SERVER_SHA
    with TemporaryDirectory(prefix="llmlang-scheduler-compose-") as temp:
        work = Path(temp)
        wrapper = work / "rustc"
        wrapper.write_text(f"#!{sys.executable}\n" + TRACE.read_text())
        wrapper.chmod(0o700)
        env = {"RUSTC": str(wrapper), "LLMLANG_ADD_RUSTC": str(opts.rustc),
               "LLMLANG_ADD_TRACE": str(work / "trace.jsonl"), "LLMLANG_ADD_CAPTURE": str(work / "package.rs")}
        try:
            with patch.dict(os.environ, env), server(opts.server, work / "state") as client:
                snapshot, graph = author(client)
                result = native(client, work, snapshot, graph, opts.generated_output)
        finally:
            shutdown_suite_daemons()
        proof = prove(opts, work)
    materials = ("criteria.json", "caller.json", "Compose.lean", "run.py")
    print(json.dumps({"native": result, "graph": graph, "lean": proof, "input": {
        file: identity(HERE / file) for file in materials},
        "upstream_fragments": {directory.name: {file: identity(directory / file) for file in files}
                               for directory, files in (
                                   (PRIORITY, ("selector.json", "evidence.json", "Selector.lean")),
                                   (HEAD, ("fixture.json", "evidence.json", "QueueHead.lean")),
                               )},
        "tools": {"server": identity(opts.server) | {"source_revision": SERVER_SOURCE},
                  "rustc": subprocess.check_output([opts.rustc, "-Vv"], text=True).splitlines(),
                  "readelf": subprocess.check_output(["readelf", "--version"], text=True).splitlines()[0],
                  "python": platform.python_version()}}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

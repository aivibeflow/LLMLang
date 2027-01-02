"""Check an exact scalar contract and run a list-head oracle against its ordinary C export."""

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
ROOT = HERE.parents[3]
RUSTC_TRACE = ROOT / "research/compiler-and-translation/RT-13/PRODUCTION-CHECKED-ADD-01/rustc_trace.py"
PINS = HERE.parent / "SEL4-X64-READY-PRIORITY-01/upstream.json"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
INT_MIN, INT_MAX = -(1 << 63), (1 << 63) - 1
PRIORITIES = (INT_MIN, -2, -1, 0, 1, 63, 64, 127, 128, 191, 192, 254, 255, 256, INT_MAX)
IDENTITIES = (INT_MIN, 0, 1, 2, 42, INT_MAX)
STATES = (INT_MIN, -1, 0, 1, 2, 3, 4, INT_MAX)
SYMBOL = "llmlang_c_queue_head"

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def identity(path):
    """Record bytes and digest of a scoped file."""
    data = path.read_bytes()
    return {"bytes": len(data), "sha256": sha256(data).hexdigest()}


def reference(priority, head, second, state):
    """Build the projected list and independently select the first eligible head."""
    if priority == -1:
        return 0
    if priority not in range(256):
        return -1
    queue = [(head, {1: "Running", 2: "Restart"}.get(state, "Other"))] if head > 0 else []
    if queue and second > 0:
        queue.append((second, "Running"))
    first = next(iter(queue), None)
    if first is None or first[1] not in {"Running", "Restart"}:
        return -1
    return first[0]


def cases():
    """Enumerate boundary encodings and both orders of every valid priority."""
    for vector in product(PRIORITIES, IDENTITIES, IDENTITIES, STATES):
        yield ("boundaries", vector)
    for priority, queue, state in product(range(256), ((1, 2), (2, 1)), (1, 2)):
        yield ("every_priority_order", (priority, *queue, state))


def authored(client, name, body, fixture):
    """Resolve the same explicit postcondition for each candidate and control."""
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    contract = {"op": "put_contract", "id": "projection", "rules": [
        {"kind": "ensures", "predicate": fixture["postcondition"]},
    ]}
    operations = binding("queue_head", exported=True)
    operations[0]["public_contract"] = local("projection")
    declaration = function("queue_head", fixture["signature"], body)
    declaration["provided_contract"] = local("projection")
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, name, [VERSION, contract, declaration, *operations]))


def exercise(client, work, fixture, generated_output):
    """Prove the exact body in the existing Toolchain and check its emitted ABI."""
    attempt = authored(client, "queue_head_probe", fixture["body"], fixture)
    verification = client.call("verify_workspace", scope(attempt))["report"]["report"]
    assert verification["status"] == "VERIFIED" and len(verification["checks"]) == 1, verification
    assert verification["scalar_status"] == "VERIFIED" and not verification["primitive_boundaries"]
    check, = verification["checks"]
    assert check["body"] == "verified" and check["refinement"] == "verified", check
    snapshot = client.call("commit_workspace", scope(attempt))
    graph_path = Path(snapshot["package_path"])
    tables = {}
    for name in ("functions.json", "bindings.json", "exports.json", "interfaces.json", "contracts.json",
                 "contract_rules.json", "verification_obligations.json", "verification_runs.json"):
        path = graph_path / name
        if path.exists():
            tables[name] = identity(path)
    function_row, = json.loads((graph_path / "functions.json").read_text())
    canonical = function_row["canonicalBody"]
    assert (canonical["source"] if isinstance(canonical, dict) else canonical).strip() == fixture["body"].strip()
    assert function_row["implHash"] == attempt["identities"]["queue_head"]
    graph = {"snapshot": snapshot["snapshot_id"], "tables": tables, "resolved": attempt["identities"],
             "function": function_row}
    imported = client.call("import_package", {"path": str(graph_path)})
    assert imported["snapshot_id"] == snapshot["snapshot_id"]
    controls = {}
    assert fixture["body"].count("return head;") == 2
    running = "        if state == 1i64 { return head; }\n"
    assert fixture["body"].count(running) == 1
    for name, body in {
        "choose_second": fixture["body"].replace("return head;", "return second;"),
        "drop_running": fixture["body"].replace(running, ""),
    }.items():
        control = authored(client, name, body, fixture)
        denied = client.call("commit_workspace", scope(control), succeeds=False)
        assert denied["code"] == "VerificationFailed", denied
        failures = denied["verification"]["failures"]
        assert len(failures) == 1 and failures[0]["kind"] == "body-postcondition", failures
        evidence = failures[0]["evidence"]
        assert evidence["status"] == "confirmed-source", evidence
        assignment = evidence["arguments"]
        expected = reference(*(assignment[key] for key in ("priority", "head", "second", "state")))
        observed = evidence["observed_outcome"]["value"]
        assert expected == assignment["head"] and observed != expected, evidence
        assert observed == (assignment["second"] if name == "choose_second" else -1), evidence
        controls[name] = {"implementation": control["identities"]["queue_head"],
                          "body": body, "failure": failures[0], "independent_expected": expected}
    build = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                                         "artifact_kind": "c_shared", "optimize": True})
    assert build["snapshot_id"] == snapshot["snapshot_id"]
    artifact = Path(build["artifact"])
    compiler, = [json.loads(line) for line in (work / "rustc.jsonl").read_text().splitlines()]
    generated = work / "package.rs"
    if generated_output:
        generated_output.write_bytes(generated.read_bytes())
    assert "opt-level=3" in compiler["args"]
    assert identity(generated) == {key: compiler[key] for key in ("sha256", "bytes")}
    adapter, = re.findall(r'# \[export_name = "' + SYMBOL + r'"\].*?\{ (?:match )?'
                          r'(llmlang_source_[0-9a-f]{64})', generated.read_text())
    assert adapter == "llmlang_source_" + function_row["implHash"]
    header = Path(build["header"])
    assert SYMBOL in header.read_text()
    symbols = subprocess.check_output(["readelf", "-h", "--dyn-syms", "-W", artifact], text=True)
    assert "Advanced Micro Devices X86-64" in symbols
    assert re.search(r"\bFUNC\s+GLOBAL\s+DEFAULT\s+[0-9]+\s+" + SYMBOL + r"$", symbols, re.M)
    library = ctypes.CDLL(str(artifact))
    exported = getattr(library, SYMBOL)
    exported.argtypes = [ctypes.c_int64] * 4
    exported.restype = ctypes.c_int64
    digest = sha256()
    counts = {}
    for category, vector in cases():
        expected = reference(*vector)
        observed = exported(*vector)
        assert observed == expected, (category, vector, expected, observed)
        label = "idle" if observed == 0 else "refusal" if observed == -1 else "head"
        counts[category] = counts.get(category, {})
        counts[category][label] = counts[category].get(label, 0) + 1
        digest.update(json.dumps([category, vector, expected, observed], separators=(",", ":")).encode())
    return {"verification": verification, "graph": graph, "controls": controls,
            "native": {"artifact": identity(artifact), "header": identity(header), "adapter": adapter,
                       "compiler": compiler, "toolchain_status": build["verification_status"],
                       "groups": counts, "observations_sha256": digest.hexdigest()}}


def main():
    """Run authoring, verification, ordinary build, independent model and finite oracle."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "lean"):
        parser.add_argument(f"--{name}", type=lambda value: Path(value).resolve(strict=True), required=True)
    parser.add_argument("--generated-output", type=Path)
    options = parser.parse_args()
    assert identity(options.server)["sha256"] == SERVER_SHA
    fixture = json.loads((HERE / "fixture.json").read_text())
    with TemporaryDirectory(prefix="llmlang-queue-head-") as temp:
        work = Path(temp)
        wrapper = work / "rustc"
        wrapper.write_text(f"#!{sys.executable}\n" + RUSTC_TRACE.read_text())
        wrapper.chmod(0o700)
        env = {"RUSTC": str(wrapper), "LLMLANG_ADD_RUSTC": str(options.rustc),
               "LLMLANG_ADD_TRACE": str(work / "rustc.jsonl"), "LLMLANG_ADD_CAPTURE": str(work / "package.rs")}
        try:
            with patch.dict(os.environ, env), server(options.server, work / "state") as client:
                result = exercise(client, work, fixture, options.generated_output)
        finally:
            shutdown_suite_daemons()
    audit = subprocess.check_output([options.lean, "QueueHead.lean"], cwd=HERE, text=True)
    assert "sorry" not in audit
    result["lean"] = {"version": subprocess.check_output([options.lean, "--version"], text=True).strip(),
                      "audit": audit.splitlines()}
    result["inputs"] = {name: identity(HERE / name) for name in ("QueueHead.lean", "fixture.json", "criteria.json", "run.py")}
    result["upstream"] = identity(PINS)
    result["tools"] = {
        "server": identity(options.server) | {"source_revision": SERVER_SOURCE},
        "rustc": subprocess.check_output([options.rustc, "-Vv"], text=True).splitlines(),
        "readelf": subprocess.check_output(["readelf", "--version"], text=True).splitlines()[0],
        "python": platform.python_version(),
    }
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

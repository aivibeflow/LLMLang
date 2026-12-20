"""Run ordinary POB-026 scalar verification and one exact finite hosted comparison."""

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
CASE = HERE.parent / "cases/POB-026.json"
BOOGIE_CAPTURE = ROOT / "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
RUSTC_TRACE = ROOT / "research/compiler-and-translation/RT-13/PRODUCTION-CHECKED-ADD-01/rustc_trace.py"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
RANGE = ("0 <= a <= 3", "0 <= b <= 3")
ADMISSION = "a + b <= 3"
O1 = "0 <= result <= 3"
O2 = "result == a + b"

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def read(path):
    """Read the exact JSON fixture or receipt."""
    return json.loads(path.read_text())


def identity(path):
    """Identify immutable input and output bytes."""
    data = path.read_bytes()
    return {"bytes": len(data), "sha256": sha256(data).hexdigest()}


def contract(name, admission, equality):
    """Construct the explicit declared assumptions and result obligations."""
    requires = [*RANGE, *([ADMISSION] if admission else [])]
    ensures = [O1, *([O2] if equality else [])]
    return {"op": "put_contract", "id": name, "rules":
            [{"kind": kind, "predicate": text}
             for conditions, kind in ((requires, "requires"), (ensures, "ensures"))
             for text in conditions]}


def author(client, name, bodies, equality, widened):
    """Apply normal authoring changes with a distinct public domain only when requested."""
    workspace = client.call("create_package", {"name": "pob026_" + name, "language_version": "2.5.8.1.1"})
    provided = contract("provided", True, equality)
    public = contract("public", False, equality) if widened else provided
    ops = [{"op": "set_version", "version": "1", "expected_version": None}, provided]
    if widened:
        ops.append(public)
    for export, body in bodies.items():
        api = export + "_api"
        ops.extend([
            {"op": "put_function", "id": export, "signature": "(a: I64, b: I64) -> I64",
             "canonical_body": body, "provided_contract": local(provided["id"])},
            {"op": "put_interface", "id": api, "name": export, "public_contract": local(public["id"])},
            {"op": "bind", "interface": local(api), "implementation": local(export), "expected_implementation": None},
            {"op": "put_export", "interface": local(api),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_{export}"}},
        ])
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, ops))
    return applied, provided, public


def verify_case(client, name, bodies, scratch, archive, *, equality=True, widened=False, accept=True):
    """Audit submitted Boogie and exact graph rows before checking publication and witnesses."""
    applied, provided, public = author(client, name, bodies, equality, widened)
    ids = applied["identities"]
    proof = client.call("verify_workspace", scope(applied))["report"]["report"]
    assert proof["status"] == ("VERIFIED" if accept else "REJECTED"), proof["status"]
    assert proof["primitive_boundaries"] == []
    lowered_identities = proof["identities"]
    selected_checks = [
        entry for entry in proof["checks"]
        if lowered_identities[entry["function"]]["required_or_public_contract_hash"] == ids[public["id"]]
    ]
    checks = {lowered_identities[entry["function"]]["implementation_hash"]: entry for entry in selected_checks}
    assert len(selected_checks) == len(checks) == len(bodies)
    assert set(checks) == {ids[label] for label in bodies}
    wire_hash = proof["boogie_source_sha256"]
    source = scratch / f"{wire_hash}.bpl"
    assert identity(source)["sha256"] == wire_hash
    wire = source.read_text()
    assert "((0 <= arg_0) && (arg_0 <= 3))" in wire
    assert "((0 <= arg_1) && (arg_1 <= 3))" in wire
    assert "((arg_0 + arg_1) <= 3)" in wire
    assert "(0 <= result_value)" in wire and "(result_value <= 3)" in wire
    assert ("result_value == (arg_0 + arg_1)" in wire) == equality
    if archive:
        (archive / f"{name}.bpl").write_text(wire)
    for label in bodies:
        check = checks[ids[label]]
        assert f'procedure {check["body_procedure"]}(' in wire
        assert f'procedure {check["refinement_procedure"]}(' in wire
        assert check["body"] == ("error" if name == "drop_operand" else "verified"), check
        assert check["refinement"] == ("error" if widened else "verified"), check
        identity_map = lowered_identities[check["function"]]
        assert identity_map["provided_contract_hash"] == ids[provided["id"]]
        assert identity_map["required_or_public_contract_hash"] == ids[public["id"]]
        for role in ("provided", "public"):
            domain = check["domains"][role]
            assert domain["status"] == "inhabited"
            a, b = domain["arguments"]["a"], domain["arguments"]["b"]
            assert a in range(4) and b in range(4) and a + b <= 3
        condition = "((arg_0 + arg_1) <= 3)"
        body_header = wire.split(f'procedure {check["body_procedure"]}(', 1)[1].split("\n{", 1)[0]
        refine_header = wire.split(f'procedure {check["refinement_procedure"]}(', 1)[1].split("\n{", 1)[0]
        assert condition in body_header
        assert (condition in refine_header) == (not widened)
    committed = client.call("commit_workspace", scope(applied), succeeds=accept)
    address = {"snapshot_id": committed["snapshot_id"]} if accept else {"workspace_id": applied["workspace_id"]}
    graph = client.call("inspect_spg", address)["tables"]
    for label, body in bodies.items():
        function = graph["functions"][ids[label]]
        interface = graph["interfaces"][ids[label + "_api"]]
        assert function["canonicalBody"] == body and function["providedContractHash"] == ids[provided["id"]]
        assert interface["publicContractHash"] == ids[public["id"]]
        selected, = [row for row in graph["bindings"].values() if row["interfaceHash"] == ids[label + "_api"]]
        assert selected["implHash"] == ids[label]
    for rules in (provided, public):
        actual = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
                  for row in graph["contract_rules"].values() if row["contractHash"] == ids[rules["id"]]]
        assert sorted(actual, key=str) == sorted(rules["rules"], key=str)
    result = {"verdict": proof["status"], "checks": checks, "ids": ids,
              "proof_environment": proof["tools"], "wire": identity(source),
              "other_checks": [entry for entry in proof["checks"] if entry not in selected_checks],
              "source_identities": lowered_identities, "summary": proof["boogie_summary"],
              "publication": "accepted" if accept else committed["code"]}
    if not accept:
        assert committed["code"] == "VerificationFailed"
        failure, = committed["verification"]["failures"]
        evidence = failure["evidence"]
        args = evidence["arguments"]
        a, b = args["a"], args["b"]
        assert a in range(4) and b in range(4)
        if name == "drop_operand":
            assert failure["kind"] == "body-postcondition" and evidence["status"] == "confirmed-source"
            got = evidence["observed_outcome"]["value"]
            assert a + b <= 3 and got == a and 0 <= got <= 3 and got != a + b
            result["witness_oracle"] = {"O1": "satisfied", "O2": "violated", "expected": a + b}
        else:
            assert failure["kind"] == "provider-precondition" and evidence["status"] == "confirmed-contract"
            assert a + b > 3
            result["witness_oracle"] = {"public_admitted": True, "provider_admitted": False, "exact_sum": a + b}
        result["failure"] = evidence
    return result, committed


def native(client, work, snapshot, result):
    """Execute both exact functions in one artifact on the complete finite carrier."""
    response = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                                            "artifact_kind": "c_shared", "optimize": True})
    assert response["snapshot_id"] == snapshot["snapshot_id"]
    path = Path(response["artifact"])
    library = ctypes.CDLL(str(path))
    generated = (work / "package.rs").read_text()
    compiler, = [json.loads(line) for line in (work / "rustc.jsonl").read_text().splitlines()]
    assert "opt-level=3" in compiler["args"]
    assert identity(work / "package.rs") == {key: compiler[key] for key in ("bytes", "sha256")}
    commands = subprocess.check_output(["readelf", "-h", "--dyn-syms", "-W", path], text=True)
    assert "Advanced Micro Devices X86-64" in commands
    traces = {}
    for name in ("reference", "alternative"):
        symbol = "llmlang_c_" + name
        related = "llmlang_source_" + result["ids"][name]
        assert re.search(r"\bFUNC\s+GLOBAL\s+DEFAULT\s+[0-9]+\s+" + symbol + r"$", commands, re.M)
        adapter, = re.findall(r'# \[export_name = "' + symbol + r'"\].*?\{ match (llmlang_source_[0-9a-f]{64})',
                              generated)
        assert adapter == related
        entry = getattr(library, symbol)
        entry.argtypes = [ctypes.c_int64, ctypes.c_int64]
        entry.restype = ctypes.c_int64
        rows = []
        for a, b in product(range(4), repeat=2):
            admitted = a + b <= 3
            observed = entry(a, b)
            expected = a + b if admitted else (a + b) % 4
            assert observed == expected and 0 <= observed <= 3
            rows.append({"a": a, "b": b, "admitted": admitted, "observed": observed, "expected": expected,
                         "scope": "conditional-contract" if admitted else "outside-assumption-observation"})
        traces[name] = rows
    record = {"artifact": identity(path), "header": identity(Path(response["header"])),
              "status": response["verification_status"], "compiler": compiler, "traces": traces}
    assert sum(row["admitted"] for row in traces["reference"]) == 10
    assert traces["reference"] == traces["alternative"]
    return record


def main():
    """Run the finite case with ordinary authoring, verify, publish and native build operations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc"):
        parser.add_argument(f"--{name}", type=lambda value: Path(value).resolve(strict=True), required=True)
    parser.add_argument("--capture", type=Path)
    opts = parser.parse_args()
    protocol = read(HERE / "protocol.json")
    assert identity(CASE)["sha256"] == protocol["case_sha256"]
    assert identity(opts.server)["sha256"] == SERVER_SHA
    bodies = read(HERE / "bodies.json")
    if opts.capture:
        opts.capture.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-pob026-") as temp:
        work = Path(temp)
        rustc = work / "rustc"
        rustc.write_text(f"#!{sys.executable}\n" + RUSTC_TRACE.read_text())
        rustc.chmod(0o700)
        edits = {"BOOGIE": str(BOOGIE_CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                 "LLMLANG_BPL_CAPTURE": temp, "TMPDIR": temp, "RUSTC": str(rustc),
                 "LLMLANG_ADD_RUSTC": str(opts.rustc), "LLMLANG_ADD_CAPTURE": str(work / "package.rs"),
                 "LLMLANG_ADD_TRACE": str(work / "rustc.jsonl")}
        try:
            with patch.dict(os.environ, edits), server(opts.server, work / "state") as client:
                positive, snapshot = verify_case(client, "accepted",
                                                 {name: bodies[name] for name in ("reference", "alternative")},
                                                 work, opts.capture)
                mutant = {"drop_operand": bodies["drop_operand"]}
                rejected, _ = verify_case(client, "drop_operand", mutant, work, opts.capture, accept=False)
                range_only, _ = verify_case(client, "range_only", mutant, work, opts.capture, equality=False)
                wider, _ = verify_case(client, "wider_public", {"reference": bodies["reference"]},
                                       work, opts.capture, widened=True, accept=False)
                assert wider["ids"]["reference"] == positive["ids"]["reference"]
                assert wider["ids"]["provided"] == positive["ids"]["provided"]
                assert rejected["ids"]["drop_operand"] != range_only["ids"]["drop_operand"]
                observations = native(client, work, snapshot, positive)
        finally:
            shutdown_suite_daemons()
    oracle = [(a, b) for a, b in product(range(4), repeat=2) if a + b <= 3 and a != a + b]
    assert len(oracle) == 6
    print(json.dumps({"inputs": {name: identity(HERE / name) for name in ("check.py", "protocol.json", "bodies.json")},
                      "case": identity(CASE), "baseline": protocol["baseline"],
                      "tools": {"server": identity(opts.server) | {"source_revision": SERVER_SOURCE},
                                "python": platform.python_version(),
                                "rustc": subprocess.check_output([opts.rustc, "-Vv"], text=True).splitlines(),
                                "readelf": subprocess.check_output(["readelf", "--version"], text=True).splitlines()[0],
                                "boogie_capture": identity(BOOGIE_CAPTURE), "rustc_trace": identity(RUSTC_TRACE)},
                      "routes": {"accepted": positive, "drop_operand": rejected, "range_only": range_only,
                                 "wider_public": wider}, "native": observations, "oracle_drop_O2": oracle},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

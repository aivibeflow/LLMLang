"""Capture exact ordinary POB-040 scanner obligations and execute the admitted bodies."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import re
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {name: entry["canonicalBody"] for name, entry in json.loads((HERE / "bodies.json").read_bytes()).items()}
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
COMPILER_TRACE = "research/compiler-and-translation/RT-13/PRODUCTION-CHECKED-ADD-01/rustc_trace.py"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
VERIFY = BENCH + "/POB-037-COMMIT-MARKER/check.py"
TESTS = "draft/build/server/tests"
SERVER_HASH = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SIGNATURE = "(n: I64, cost: I64, selector: I64) -> I64"
DOMAIN = tuple(product(range(6), range(4), range(2)))
O1 = "(128 * n <= result and result < 128 * (n + 1))"
O2 = "result <= 130 * n"
ACCEPTED = {"reference": (O1, O2), "countdown": (O1, O2), "rescan": (O1,), "omission": (O2,)}
PHASES = {"accepted": ACCEPTED, "rescan_full": {"rescan": (O1, O2)},
          "omission_full": {"omission": (O1, O2)}, "loop_full": {"loop": (O1, O2)}}



def digest(material):
    """Name exact archived bytes."""
    return sha256(material).hexdigest()


def run(*arguments):
    """Read a bounded tool response."""
    return subprocess.check_output(arguments, timeout=30)


def rules(ensures):
    """State the exact finite admitted count and tested per-item cost."""
    requires = ("0 <= n <= 5", "0 <= cost <= 2", "selector == 0")
    return [{"kind": kind, "predicate": condition}
            for kind, conditions in (("requires", requires), ("ensures", ensures)) for condition in conditions]


def author(client, label, subjects):
    """Use the normal authoring gate and preserve precise unsupported requests."""
    from c_import_target import VERSION, binding
    from mcp_e2e import apply_request, local

    package = client.call("create_package", {"name": "pob040source_" + label, "language_version": "2.5.8.1.1"})
    operations = [VERSION]
    for name, ensures in subjects.items():
        contract = local(name + "_contract")
        operations.extend([{"op": "put_contract", "id": contract["local"], "rules": rules(ensures)},
                           {"op": "put_function", "id": name, "signature": SIGNATURE,
                            "canonical_body": BODIES[name], "provided_contract": contract}])
        declarations = binding(name, exported=True)
        declarations[0]["public_contract"] = contract
        operations.extend(declarations)
    request = apply_request(package["workspace_id"], 0, label, operations)
    raw = client.client.call_tool("apply_change_set", request)
    if raw.get("isError", False):
        return {"error": raw.get("structuredContent") or json.loads(raw["content"][0]["text"]),
                "declarations": operations}
    return raw["structuredContent"]


def graph(client, workspace, subjects, location):
    """Match exact canonical body, proof contract and selected executable export."""
    ids = workspace["identities"]
    tables = client.call("inspect_spg", location)["tables"]
    result = {}
    for name, ensures in subjects.items():
        impl, interface, contract = (ids[key] for key in (name, name + "_api", name + "_contract"))
        function = tables["functions"][impl]
        selected, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert selected["implHash"] == impl and function["canonicalBody"] == BODIES[name]
        assert function["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == contract
        actual = sorted((row["kind"], row["predicate"]["expression"])
                        for row in tables["contract_rules"].values() if row["contractHash"] == contract)
        assert actual == sorted((row["kind"], row["predicate"]) for row in rules(ensures))
        result[name] = {"implementation": impl, "interface": interface, "contract": contract,
                        "canonicalBody": function["canonicalBody"], "rules": actual}
    return result


def observe(client, snapshot, graph_rows, scratch, archive):
    """Bind actual compiled C adapters to the verified immutable source subjects."""
    modes = {}
    compiler_input, compiler_log = (scratch / name for name in ("package.rs", "rustc.jsonl"))
    for mode, optimized in (("O0", False), ("O3", True)):
        output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                               "artifact_kind": "c_shared", "optimize": optimized})
        artifact, header = (Path(output[key]) for key in ("artifact", "header"))
        try:
            assert output["snapshot_id"] == snapshot
            assert artifact.stat().st_size < 5 * 1024 * 1024
            original = compiler_input.read_bytes()
            invocation, = [json.loads(line) for line in compiler_log.read_text().splitlines()]
            assert invocation["sha256"] == digest(original) and invocation["bytes"] == len(original)
            flags = [arg for arg in invocation["args"] if arg.startswith("opt-level=")]
            assert flags == (["opt-level=3"] if optimized else [])
            (archive / (mode + ".rs")).write_bytes(original)
            library = ctypes.CDLL(str(artifact))
            values, bindings = {}, {}
            for name, row in graph_rows.items():
                symbol = "llmlang_c_" + name
                call, = re.findall(r'# \[export_name = "' + symbol +
                                   r'"\].*?\{ match (llmlang_source_[0-9a-f]{64})', original.decode())
                assert call == "llmlang_source_" + row["implementation"]
                bindings[symbol] = row["implementation"]
                abi = getattr(library, symbol)
                abi.argtypes, abi.restype = (ctypes.c_int64,) * 3, ctypes.c_int64
                values[name] = [[*point, abi(*point)] for point in DOMAIN]
            modes[mode] = {"rows": values, "status": output["verification_status"], "bindings": bindings,
                           "compiler": invocation, "elf_sha256": digest(artifact.read_bytes()),
                           "elf_bytes": artifact.stat().st_size, "header_sha256": digest(header.read_bytes())}
        finally:
            artifact.unlink()
            header.unlink()
            compiler_input.unlink()
            compiler_log.unlink()
    return modes


def evidence(args, scratch):
    """Collect actual ordinary proof inputs and admission outcomes."""
    from mcp_e2e import scope, server, shutdown_suite_daemons

    captured = scratch / "boogie"
    captured.mkdir()
    archive_function = runpy.run_path(str(args.checkout / VERIFY))["verify"]
    rustc = scratch / "capture-rustc"
    rustc.write_text(f"#!{sys.executable}\n" + (args.checkout / COMPILER_TRACE).read_text())
    rustc.chmod(0o700)
    environment = {"BOOGIE": str(args.checkout / CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
                   "LLMLANG_BPL_CAPTURE": str(captured), "RUSTC": str(rustc), "Z3": str(args.z3),
                   "LLMLANG_ADD_RUSTC": str(args.rustc), "LLMLANG_ADD_CAPTURE": str(scratch / "package.rs"),
                   "LLMLANG_ADD_TRACE": str(scratch / "rustc.jsonl"),
                   "TMPDIR": str(scratch)}
    try:
        with patch.dict(os.environ, environment), server(args.server, scratch / "catalog") as client:
            proof = {}
            for label, subjects in PHASES.items():
                workspace = author(client, label, subjects)
                if "error" in workspace:
                    assert label == "loop_full" and workspace["error"]["code"] == "ValidationFailed", (label, workspace)
                    proof[label] = {"authoring": workspace}
                    continue
                identities = graph(client, workspace, subjects, {"workspace_id": workspace["workspace_id"]})
                if label == "loop_full":
                    ordinary = client.call("verify_workspace", scope(workspace))["report"]
                    committed = client.call("commit_workspace", scope(workspace), succeeds=ordinary["ok"])
                    proof[label] = {"expected_scope": identities, "ordinary": ordinary,
                                    "gate": "published" if ordinary["ok"] else committed["code"]}
                    continue
                observed = archive_function(client, workspace, captured, args.archive, label)
                allowed = label == "accepted"
                assert observed["ok"] == allowed, (label, observed)
                decision = client.call("commit_workspace", scope(workspace), succeeds=allowed)
                assert allowed or decision["code"] == "VerificationFailed", decision
                if allowed:
                    snapshot = decision["snapshot_id"]
                    assert identities == graph(client, workspace, subjects, {"snapshot_id": snapshot})
                proof[label] = {"expected_scope": identities, "evidence": observed,
                                "gate": "published" if allowed else decision["code"]}
            hosted = observe(client, snapshot, proof["accepted"]["expected_scope"], scratch, args.archive)
    finally:
        shutdown_suite_daemons()
    return {"proof": proof, "native": hosted}


def main():
    """Prevent measuring a different ordinary source or experiment input."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "boogie", "z3", "archive"):
        parser.add_argument(name, type=lambda argument: Path(argument).resolve())
    args = parser.parse_args()
    baseline = PROTOCOL["baseline"]
    required = (BENCH + "/" + PROTOCOL["case"], VERIFY, CAPTURE, COMPILER_TRACE,
                BENCH + "/POB-040-LOGICAL-WORK/bodies.json", BENCH + "/POB-040-LOGICAL-WORK/evidence-37.json",
                BENCH + "/POB-040-LOGICAL-WORK/audit.json",
                TESTS + "/mcp_e2e.py", TESTS + "/c_import_target.py", TESTS + "/mcp_test_daemon.py",
                "draft/build/server/mcp_client.py")
    sources = {}
    for path in required:
        exact = run("git", "-C", args.checkout, "show", baseline + ":" + path)
        assert exact == (args.checkout / path).read_bytes()
        sources[path] = digest(exact)
    assert not run("git", "-C", args.checkout, "diff", "--name-only", PROTOCOL["server_revision"], baseline,
                   "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "rustc", "boogie", "z3")}
    assert tools["server"] == SERVER_HASH
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    expected = runpy.run_path(str(HERE / "templates.py"))["source"]()
    assert {name: record["canonicalBody"] for name, record in expected.items()} == BODIES
    args.archive.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-pob027-run-") as temporary:
        results = evidence(args, Path(temporary))
    fixtures = {name: digest((HERE / name).read_bytes()) for name in ("bodies.json", "protocol.json", "check.py", "templates.py")}
    print(json.dumps({"sources": sources, "tools": tools, "fixtures": fixtures, **results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

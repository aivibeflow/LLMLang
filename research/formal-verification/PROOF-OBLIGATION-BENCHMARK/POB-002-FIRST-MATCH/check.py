"""Exercise ordinary exact first-byte proof requests and collect native returns."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {name: row["canonicalBody"] for name, row in json.loads((HERE / "bodies.json").read_bytes()).items()}
BASE = PROTOCOL["baseline"]
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
CAPTURE = BENCH + "/POB025-GUARDED-INDEX-01/capture-z3.sh"
TESTS = "draft/build/server/tests"
VARIANTS = ("reference", "last", "skip_first")
TYPED = "(bytes: ByteSlice, needle: U8) -> Option<Usize>"
WRAPPER = "(n: I64, a: I64, b: I64, c: I64, needle: I64) -> I64"
GOAL = [{"kind": "ensures", "predicate": "first_byte(bytes, needle)"}]
CASES = tuple(product(range(4), *([range(-1, 2)] * 4)))
SERVER_HASH = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"


def digest(payload):
    """Identify exact archived bytes."""
    return sha256(payload).hexdigest()


def run(*arguments):
    """Execute a bounded local inspection."""
    return subprocess.check_output(arguments, timeout=30)


def author(client, label, subjects, strong):
    """Submit canonical bodies and exact first-byte predicate through normal authoring."""
    from c_import_target import VERSION, binding
    from mcp_e2e import apply_request, local

    package = client.call("create_package", {"name": "pob002_" + label, "language_version": "2.5.8.1.1"})
    contract = local("first_byte")
    operations = [VERSION, {"op": "put_contract", "id": contract["local"], "rules": GOAL if strong else []}]
    for name in subjects:
        exported = name.endswith("_abi")
        operations.append({"op": "put_function", "id": name,
                           "signature": WRAPPER if exported else TYPED,
                           "canonical_body": BODIES[name], "provided_contract": contract})
        declarations = binding(name, exported=exported)
        declarations[0]["public_contract"] = contract
        operations.extend(declarations)
    request = apply_request(package["workspace_id"], 0, label, operations)
    result = client.client.call_tool("apply_change_set", request)
    if result.get("isError", False):
        return {"error": result.get("structuredContent") or json.loads(result["content"][0]["text"]),
                "declarations": operations}
    return result["structuredContent"]


def scope_graph(client, workspace, subjects, expected):
    """Check actual source, interface binding and offered and required contract."""
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    ids = workspace["identities"]
    graph = {}
    for name in subjects:
        impl, interface, contract = (ids[key] for key in (name, name + "_api", "first_byte"))
        function = tables["functions"][impl]
        binding, = [item for item in tables["bindings"].values() if item["interfaceHash"] == interface]
        predicates = sorted((item["kind"], item["predicate"]["expression"])
                            for item in tables["contract_rules"].values() if item["contractHash"] == contract)
        assert predicates == [(row["kind"], row["predicate"]) for row in expected]
        assert binding["implHash"] == impl and function["canonicalBody"] == BODIES[name]
        assert function["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == contract
        graph[name] = {"implementation": impl, "interface": interface, "contract": contract,
                       "canonicalBody": function["canonicalBody"], "predicates": predicates}
    return graph


def verify(client, workspace):
    """Retain exact saved obligations and ordinary sequence report."""
    from mcp_e2e import read_object, scope

    request = scope(workspace)
    result = client.call("verify_workspace", request)
    root = f"llmlang://workspace/{request['workspace_id']}/object"
    records = []
    for identifier in result.get("run_ids", []):
        row = read_object(client, f"{root}/verification_runs/{identifier}")["row"]
        obligation = read_object(client, f"{root}/verification_obligations/{row['obligation_hash']}")["row"]
        records.append({"status": row["status"], "obligation": obligation})
    return {"report": result["report"], "failures": result["failures"],
            "records": sorted(records, key=lambda row: row["obligation"]["obligation_hash"])}


def proof(client, name):
    """Record any authoring refusal or the exact mandatory verification gate."""
    from mcp_e2e import scope

    workspace = author(client, name, (name,), True)
    if "error" in workspace:
        assert name != "reference" and workspace["error"]["code"] == "ValidationFailed", workspace
        return {"author": workspace}
    graph = scope_graph(client, workspace, (name,), GOAL)[name]
    result = verify(client, workspace)
    ok = result["report"]["ok"]
    assert ok == (name == "reference"), (name, result)
    gate = client.call("commit_workspace", scope(workspace), succeeds=ok)
    assert ok or gate["code"] == "VerificationFailed"
    return {"subject": graph, "ordinary": result, "gate": "published" if ok else gate["code"]}


def native(client, proofs):
    """Observe all native projectable outputs separately from proof status."""
    from mcp_e2e import scope

    subjects = (*VARIANTS, *(name + "_abi" for name in VARIANTS))
    workspace = author(client, "native", subjects, False)
    assert "error" not in workspace, workspace.get("error")
    graph = scope_graph(client, workspace, subjects, [])
    for name, claimed in proofs.items():
        if "subject" in claimed:
            assert graph[name]["canonicalBody"] == claimed["subject"]["canonicalBody"]
            assert graph[name]["implementation"] != claimed["subject"]["implementation"]
        else:
            body, = (row["canonical_body"] for row in claimed["author"]["declarations"] if row["op"] == "put_function")
            assert graph[name]["canonicalBody"] == body
    report = verify(client, workspace)["report"]
    assert report["report"]["status"] == "NO_OBLIGATIONS"
    snapshot = client.call("commit_workspace", scope(workspace))["snapshot_id"]
    modes = {}
    for label, optimize in (("O0", False), ("O3", True)):
        build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": optimize})
        image, header = (Path(build[key]) for key in ("artifact", "header"))
        try:
            assert build["verification_status"] == "unchecked" and image.stat().st_size < 5 * 1024 * 1024
            library = ctypes.CDLL(str(image))
            rows = {}
            for name in VARIANTS:
                abi = getattr(library, "llmlang_c_" + name + "_abi")
                abi.argtypes, abi.restype = (ctypes.c_int64,) * 5, ctypes.c_int64
                rows[name] = [[*values, abi(*values)] for values in CASES]
            modes[label] = {"rows": rows, "image_sha256": digest(image.read_bytes()),
                            "image_size": image.stat().st_size, "verification_status": build["verification_status"]}
        finally:
            image.unlink()
            header.unlink()
    return {"subjects": graph, "ordinary": report, "modes": modes}


def capture(directory, out):
    """Retain proof streams under names derived from their unchanged byte hashes."""
    paths = []
    for stream in directory.glob("*.smt2"):
        out.mkdir(exist_ok=True)
        material = stream.read_bytes()
        name = digest(material) + ".smt2"
        (out / name).write_bytes(material)
        paths.append(name)
    return sorted(paths)


def replay(args, scratch):
    """Give each proof profile its own ordinary server and solver capture."""
    from mcp_e2e import server, shutdown_suite_daemons

    environment = {"BOOGIE": str(args.boogie), "Z3": str(args.checkout / CAPTURE),
                   "LLMLANG_REAL_Z3": str(args.z3), "RUSTC": str(args.rustc), "TMPDIR": str(scratch)}
    claims = {}
    args.archive.mkdir(exist_ok=True)
    try:
        for name in VARIANTS:
            streams = scratch / name
            streams.mkdir()
            with patch.dict(os.environ, {**environment, "LLMLANG_Z3_CAPTURE": str(streams)}):
                with server(args.server, scratch / (name + "_catalog")) as client:
                    claims[name] = proof(client, name)
                shutdown_suite_daemons()
            claims[name]["streams"] = capture(streams, args.archive / name)
        with patch.dict(os.environ, {**environment, "Z3": str(args.z3)}):
            with server(args.server, scratch / "native_catalog") as client:
                outputs = native(client, claims)
    finally:
        shutdown_suite_daemons()
    return {"claims": claims, "native": outputs}


def main():
    """Replay pinned inputs or fail before measuring an inapplicable source revision."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "boogie", "z3", "archive"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    inputs = (BENCH + "/" + PROTOCOL["case"], CAPTURE, TESTS + "/mcp_e2e.py",
              TESTS + "/c_import_target.py", TESTS + "/mcp_test_daemon.py",
              "draft/build/server/mcp_client.py", "draft/build/server/stdlib_io_packages.py")
    sources = {}
    for filename in inputs:
        material = run("git", "-C", args.checkout, "show", BASE + ":" + filename)
        assert material == (args.checkout / filename).read_bytes()
        sources[filename] = digest(material)
    assert not run("git", "-C", args.checkout, "diff", "--name-only", PROTOCOL["server_revision"], BASE, "--",
                   "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "rustc", "boogie", "z3")}
    assert tools["server"] == SERVER_HASH
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    from stdlib_io_packages import FIRST_BYTE
    assert FIRST_BYTE == BODIES["reference"]
    with TemporaryDirectory(prefix="llmlang-pob002-") as temporary:
        evidence = replay(args, Path(temporary))
    print(json.dumps({"sources": sources, "tools": tools, "protocol": digest((HERE / "protocol.json").read_bytes()),
                      "bodies": digest((HERE / "bodies.json").read_bytes()), **evidence}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

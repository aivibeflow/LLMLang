"""Capture ordinary finite-model and hosted publication verification routes."""
import argparse
import ctypes
import gzip
import hashlib
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
TESTS = "draft/build/server/tests"
BOOGIE_CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
Z3_CAPTURE = f"{BENCH}/POB025-GUARDED-INDEX-01/capture-z3.sh"
SCALARS = ("reference", "mutation", "alternative")
HISTORIES = ("ordered", "edge_absent", "initialization_after_release")


def digest(content):
    return hashlib.sha256(content).hexdigest()


def rules(goal):
    if goal == "hosted":
        return [{"kind": "ensures", "predicate": "result == -1 or result == 3"}]
    if goal is None:
        return []
    condition = "edge == 0 or result == 1" if goal == "O1" else "result == 1"
    return [{"kind": "requires", "predicate": rule} for rule in
            ("0 <= edge <= 1", "0 <= stale <= 1", *(() if goal == "O1" else ("edge == 1",)))] + [
            {"kind": "ensures", "predicate": condition}]


def author(client, label, names, goal=None, builtin=None):
    work = client.call("create_package", {"name": f"pob032_{label}", "language_version": "2.5.8.1.1"})
    changes = [version("1")]
    if builtin:
        changes.append({"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
                        "expected_version": None})
    for name in names:
        fixture = BODIES[name]
        contract = f"{name}_contract"
        interface = f"{name}_api"
        changes.extend([
            {"op": "put_contract", "id": contract, "rules": rules(goal)},
            function(name, fixture["signature"], fixture["canonicalBody"], local(contract)),
            *publish_as(name, contract=local(contract)),
            {"op": "put_export", "interface": local(interface),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_pob032_{name}"}},
        ])
    request = apply_request(work["workspace_id"], 0, label, changes)
    message = client.client.call_tool("apply_change_set", request)
    if message.get("isError", False):
        return {"authoring": message.get("structuredContent") or json.loads(message["content"][0]["text"]),
                "request": changes}
    return message["structuredContent"]


def graph(client, changed, name, goal):
    ids = changed["identities"]
    implementation, interface, contract = (ids[i] for i in (name, f"{name}_api", f"{name}_contract"))
    tables = client.call("inspect_spg", {"workspace_id": changed["workspace_id"]})["tables"]
    row = tables["functions"][implementation]
    bound, = [item for item in tables["bindings"].values() if item["interfaceHash"] == interface]
    assert bound["implHash"] == implementation
    assert row["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == contract
    assert row["canonicalBody"] == BODIES[name]["canonicalBody"]
    checked = sorted((item["kind"], item["predicate"]["expression"])
                     for item in tables["contract_rules"].values() if item["contractHash"] == contract)
    assert checked == sorted((item["kind"], item["predicate"]) for item in rules(goal))
    return {"implementation": implementation, "interface": interface, "contract": contract,
            "canonicalBody": row["canonicalBody"], "rules": checked}


def inspect(client, changed):
    verified = client.call("verify_workspace", scope(changed))
    receipt = verified["report"]
    uri = f"llmlang://workspace/{changed['workspace_id']}/object"
    checks = []
    for identity in verified.get("run_ids", []):
        run = read_object(client, f"{uri}/verification_runs/{identity}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{run['obligation_hash']}")["row"]
        checks.append({"status": run["status"], "obligation": obligation})
    return {"report": receipt["report"], "ok": receipt["ok"], "failures": verified["failures"],
            "checks": sorted(checks, key=lambda item: item["obligation"]["obligation_hash"])}


def prove(client, name, goal, builtin=None):
    changed = author(client, name + "_" + goal.lower(), (name,), goal, builtin)
    if "authoring" in changed:
        return changed
    subject = graph(client, changed, name, goal)
    proof = inspect(client, changed)
    committed = client.call("commit_workspace", scope(changed), succeeds=proof["ok"])
    return {"subject": subject, "proof": proof,
            "gate": "published" if proof["ok"] else committed["code"]}


def native_process(artifact):
    library = ctypes.CDLL(str(artifact))
    finite = {}
    for name in SCALARS:
        entry = getattr(library, f"llmlang_c_pob032_{name}")
        entry.argtypes, entry.restype = (ctypes.c_int64,) * 2, ctypes.c_int64
        finite[name] = [[edge, stale, entry(edge, stale)] for edge, stale in itertools.product((0, 1), repeat=2)]
    observed = {}
    for name in HISTORIES:
        entry = getattr(library, f"llmlang_c_pob032_{name}")
        entry.argtypes, entry.restype = (), ctypes.c_int64
        repeats = PLAN["native"]["matrix"]["repetitions_per_history_per_optimization_per_seed"]
        observed[name] = [entry() for _ in range(repeats)]
    return {"finite": finite, "histories": observed}


def build_native(client, package):
    result = {}
    for level, optimize in (("O0", False), ("O3", True)):
        response = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
        artifact, header = (Path(response[key]) for key in ("artifact", "header"))
        try:
            assert response["snapshot_id"] == package["snapshot_id"]
            assert response["verification_status"] == "unchecked"
            output = subprocess.run([sys.executable, "-B", __file__, "--execute", artifact],
                                    capture_output=True, timeout=20, check=True)
            assert not output.stderr
            result[level] = {"artifact_sha256": digest(artifact.read_bytes()),
                             "header_sha256": digest(header.read_bytes()),
                             "status": response["verification_status"], "observed": json.loads(output.stdout)}
        finally:
            artifact.unlink()
            header.unlink()
    return result


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--execute":
        print(json.dumps(native_process(Path(sys.argv[2])), sort_keys=True))
        return
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("checkout", "server", "boogie", "z3", "wire"):
        parser.add_argument(arg, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    paths = (f"{BENCH}/{PLAN['case']}", f"{BENCH}/composed_oracles.py", BOOGIE_CAPTURE, Z3_CAPTURE,
             f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py", f"{TESTS}/associated_operations_target.py",
             "draft/build/server/mcp_client.py", "draft/build/server/atomic_builtins.py")
    sources = {}
    for path in paths:
        original = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{path}"], cwd=args.checkout)
        assert original == (args.checkout / path).read_bytes()
        sources[path] = digest(original)
    assert not subprocess.check_output(
        ["git", "diff", "--name-only", PLAN["server_source"], PLAN["baseline"], "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], cwd=args.checkout)
    tools = {key: digest(getattr(args, key).read_bytes()) for key in ("server", "boogie", "z3")}
    assert tools["server"] == PLAN["server_sha256"]
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    global apply_request, local, scope, read_object, function, version, publish_as
    from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
    from associated_operations_target import function, publish_as, version
    from atomic_builtins import publish

    args.wire.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="pob032-publication-") as temporary:
        work = Path(temporary)
        wire = work / "wire"
        wire.mkdir()
        env = {"BOOGIE": str(args.checkout / BOOGIE_CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
               "LLMLANG_BPL_CAPTURE": str(wire), "Z3": str(args.checkout / Z3_CAPTURE),
               "LLMLANG_REAL_Z3": str(args.z3), "LLMLANG_Z3_CAPTURE": str(wire), "TMPDIR": str(work)}
        try:
            with patch.dict(os.environ, env):
                with server(args.server, work / "author") as client:
                    builtin = publish(client.call, host_threads=True, key="publication-visibility")
                    finite = {goal: {name: prove(client, name, goal) for name in SCALARS} for goal in ("O1", "O2")}
                    hosted = prove(client, "ordered", "hosted", builtin)
                    changed = author(client, "native", (*SCALARS, *HISTORIES), builtin=builtin)
                    assert "authoring" not in changed, changed
                    subjects = {name: graph(client, changed, name, None) for name in BODIES}
                    verification = inspect(client, changed)
                    assert verification["ok"], verification
                    native_package = client.call("commit_workspace", scope(changed))
                with server(args.server, work / "fresh") as client:
                    for package in (builtin, native_package):
                        loaded = client.call("import_package", {"path": package["package_path"]})
                        assert loaded["snapshot_id"] == package["snapshot_id"]
                    execution = build_native(client, native_package)
        finally:
            shutdown_suite_daemons()
        captures = {}
        for path in sorted(wire.iterdir()):
            data = path.read_bytes()
            key = digest(data) + path.suffix
            captures[key] = captures.get(key, 0) + 1
            if path.suffix == ".bpl":
                (args.wire / key).write_bytes(data)
            else:
                (args.wire / (key + ".gz")).write_bytes(gzip.compress(data, mtime=0))
    print(json.dumps({"sources": sources, "tools": tools, "wire": captures, "finite_proofs": finite,
                      "strong_hosted": hosted, "plain_status": verification["report"]["status"],
                      "native_subjects": subjects, "native": execution,
                      "files": {file: digest((HERE / file).read_bytes()) for file in
                                ("protocol.json", "bodies.json", "check.py")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

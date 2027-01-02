"""Collect ordinary POB-031 periodic-step and first-service proof and ABI observations."""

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
BODIES = {name: entry["canonicalBody"] for name, entry in json.loads((HERE / "bodies.json").read_bytes()).items()}
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
BOOGIE_CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
Z3_CAPTURE = BENCH + "/POB025-GUARDED-INDEX-01/capture-z3.sh"
TESTS = "draft/build/server/tests"
SIGNATURE = "(n: I64, a: I64, b: I64, c: I64, phase: I64, pending: I64) -> I64"
REQUIRES = ("1 <= n <= 3", "0 <= a <= 1", "0 <= b <= 1", "0 <= c <= 1",
            "0 <= phase < n", "0 <= pending <= 1")
POSITIVE = ("step", "locate")
FAULTS = ("ignore", "stall")
CARRIERS = tuple((n, *bits, phase, pending) for n in range(1, 4) for bits in product((0, 1), repeat=3)
                 for phase in range(n) for pending in (0, 1))


def ensures(name):
    """Construct the explicit one-step or located-index relation."""
    if name == "locate":
        wanted = []
        for n in range(1, 4):
            for word in product((0, 1), repeat=n):
                value = word.index(1) + 1 if 1 in word else 0
                condition = [f"n != {n}"] + [f"{key} != {bit}" for key, bit in zip("abc", word)]
                wanted.append("(" + " or ".join(condition + [f"result == {value}"]) + ")")
        return wanted
    wanted = []
    for n in range(1, 4):
        for phase in range(n):
            for action, pending in product((0, 1), repeat=2):
                handled = action * pending
                value = 4 * ((phase + 1) % n) + 2 * handled + pending - handled
                wanted.append(f"(n != {n} or phase != {phase} or {'abc'[phase]} != {action}"
                              f" or pending != {pending} or result == {value})")
    return wanted


def digest(material):
    """Identify exact input bytes."""
    return sha256(material).hexdigest()


def run(*arguments):
    """Bound every detached process invocation."""
    return subprocess.check_output(arguments, timeout=30)


def rules(name, strong):
    """Keep the finite domain and relation explicit in the ordinary contract."""
    return [{"kind": kind, "predicate": condition} for kind, conditions in
            (("requires", REQUIRES), ("ensures", ensures(name))) if strong for condition in conditions]


def author(client, variants, label, strong):
    """Author exact bodies using the stock package, contract and binding APIs."""
    from mcp_e2e import apply_request, local

    root = client.call("create_package", {"name": "pob031_" + label, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name in variants:
        goal = name + "_contract"
        interface = local(name + "_api")
        operations.extend([
            {"op": "put_contract", "id": goal, "rules": rules(name, strong)},
            {"op": "put_function", "id": name, "signature": SIGNATURE,
             "canonical_body": BODIES[name], "provided_contract": local(goal)},
            {"op": "put_interface", "id": interface["local"], "name": name, "public_contract": local(goal)},
            {"op": "bind", "interface": interface, "implementation": local(name), "expected_implementation": None},
            {"op": "put_export", "interface": interface, "declaration":
             {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob031_" + name}},
        ])
    request = apply_request(root["workspace_id"], 0, label, operations)
    message = client.client.call_tool("apply_change_set", request)
    if message.get("isError", False):
        return {"authoring_error": message.get("structuredContent") or json.loads(message["content"][0]["text"]),
                "declarations": operations}
    return message["structuredContent"]


def graph(client, workspace, variants, strong):
    """Resolve offered source, exact public contract and selected implementation."""
    ids = workspace["identities"]
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    results = {}
    for name in variants:
        impl, interface, contract = (ids[key] for key in (name, name + "_api", name + "_contract"))
        function = tables["functions"][impl]
        binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        observed = sorted((row["kind"], row["predicate"]["expression"])
                          for row in tables["contract_rules"].values() if row["contractHash"] == contract)
        assert function["canonicalBody"] == BODIES[name]
        assert binding["implHash"] == impl
        assert function["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == contract
        assert observed == sorted((rule["kind"], rule["predicate"]) for rule in rules(name, strong))
        results[name] = {"implementation": impl, "interface": interface, "contract": contract,
                         "body": function["canonicalBody"], "rules": observed}
    return results


def verification(client, workspace):
    """Preserve role status and exact saved obligation records before the gate."""
    from mcp_e2e import read_object, scope

    request = scope(workspace)
    response = client.call("verify_workspace", request)
    root = f"llmlang://workspace/{request['workspace_id']}/object"
    runs = []
    for run_id in response.get("run_ids", []):
        saved = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{root}/verification_obligations/{saved['obligation_hash']}")["row"]
        runs.append({"status": saved["status"], "obligation": obligation})
    return {"result": response["report"], "failures": response["failures"],
            "runs": sorted(runs, key=lambda row: row["obligation"]["obligation_hash"])}


def proofs(client):
    """Record exact ordinary proof attempts and mandatory admission."""
    from mcp_e2e import scope

    selected = {}
    for name in BODIES:
        workspace = author(client, (name,), name, True)
        assert "authoring_error" not in workspace, workspace
        subject = graph(client, workspace, (name,), True)[name]
        result = verification(client, workspace)
        ok = result["result"]["ok"]
        commit = client.call("commit_workspace", scope(workspace), succeeds=ok)
        assert ok or commit["code"] == "VerificationFailed"
        assert ok == (name in POSITIVE)
        selected[name] = {"subject": subject, "report": result,
                          "gate": "published" if ok else commit["code"], "snapshot": commit.get("snapshot_id")}
    return selected


def native(client, claims):
    """Observe exact verified positives and separate plain, body-identical fault controls."""
    from mcp_e2e import scope

    workspace = author(client, FAULTS, "negative_native", False)
    assert "authoring_error" not in workspace, workspace
    subjects = graph(client, workspace, FAULTS, False)
    for name, subject in subjects.items():
        expected = claims[name]["subject"]
        assert subject["body"] == expected["body"] and subject["implementation"] != expected["implementation"]
    report = verification(client, workspace)["result"]
    assert report["report"]["status"] == "NO_OBLIGATIONS"
    plain = client.call("commit_workspace", scope(workspace))["snapshot_id"]
    builds = [((name,), claims[name]["snapshot"]) for name in POSITIVE] + [(FAULTS, plain)]
    modes = {}
    for mode, optimize in (("O0", False), ("O3", True)):
        outcomes = {}
        for variants, snapshot in builds:
            build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                "artifact_kind": "c_shared", "optimize": optimize})
            artifact, header = (Path(build[key]) for key in ("artifact", "header"))
            try:
                assert build["verification_status"] == "unchecked" and build["snapshot_id"] == snapshot
                library = ctypes.CDLL(str(artifact))
                for name in variants:
                    entry = getattr(library, "llmlang_c_pob031_" + name)
                    entry.argtypes, entry.restype = (ctypes.c_int64,) * 6, ctypes.c_int64
                    outcomes[name] = {"rows": [[*values, entry(*values)] for values in CARRIERS],
                                      "artifact_sha256": digest(artifact.read_bytes()),
                                      "header_sha256": digest(header.read_bytes()), "snapshot": snapshot,
                                      "verification_status": build["verification_status"]}
            finally:
                artifact.unlink()
                header.unlink()
        modes[mode] = outcomes
    return {"plain_fault_report": report, "plain_fault_subjects": subjects, "modes": modes}


def replay(args, scratch):
    """Capture unmodified backend inputs through forwarding wrappers."""
    from mcp_e2e import server, shutdown_suite_daemons

    wire = scratch / "wire"
    wire.mkdir()
    environment = {"BOOGIE": str(args.checkout / BOOGIE_CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
                   "LLMLANG_BPL_CAPTURE": str(wire), "Z3": str(args.checkout / Z3_CAPTURE),
                   "LLMLANG_REAL_Z3": str(args.z3), "LLMLANG_Z3_CAPTURE": str(wire),
                   "RUSTC": str(args.rustc), "TMPDIR": str(scratch)}
    try:
        with patch.dict(os.environ, environment), server(args.server, scratch / "catalog") as client:
            ordinary = proofs(client)
            events = native(client, ordinary)
    finally:
        shutdown_suite_daemons()
    args.archive.mkdir(exist_ok=True)
    archived = []
    for captured in sorted(wire.iterdir()):
        material = captured.read_bytes()
        filename = digest(material) + captured.suffix
        (args.archive / filename).write_bytes(material)
        archived.append(filename)
    return {"claims": ordinary, "native": events, "wire": sorted(archived)}


def main():
    """Validate the pinned clean inputs and produce the machine-readable receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "boogie", "z3", "archive"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    sources = {}
    baseline = PROTOCOL["baseline"]
    paths = (BENCH + "/" + PROTOCOL["case"], BOOGIE_CAPTURE, Z3_CAPTURE, TESTS + "/mcp_e2e.py",
             TESTS + "/mcp_test_daemon.py", "draft/build/server/mcp_client.py", BENCH + "/composed_oracles.py",
             BENCH + "/POB015-DEFINED-DIVISION-01/check.py", BENCH + "/POB-037-COMMIT-MARKER/audit.py")
    for path in paths:
        exact = run("git", "-C", args.checkout, "show", f"{baseline}:{path}")
        assert exact == (args.checkout / path).read_bytes()
        sources[path] = digest(exact)
    assert not run("git", "-C", args.checkout, "diff", "--name-only", PROTOCOL["server_source"],
                   baseline, "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "rustc", "boogie", "z3")}
    assert tools["server"] == PROTOCOL["server_sha256"]
    assert sources[BENCH + "/" + PROTOCOL["case"]] == PROTOCOL["case_sha256"]
    versions = {"python": sys.version.split()[0], "rustc": run(args.rustc, "--version").decode().strip(),
                "z3": run(args.z3, "--version").decode().strip(),
                "boogie": run(args.boogie, "/version").decode().splitlines()[0]}
    inputs = {name: digest((HERE / name).read_bytes()) for name in ("protocol.json", "bodies.json", "check.py")}
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    with TemporaryDirectory(prefix="llmlang-pob031-") as temporary:
        evidence = replay(args, Path(temporary))
    print(json.dumps({"sources": sources, "tools": tools, "versions": versions,
                      "inputs": inputs, **evidence}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

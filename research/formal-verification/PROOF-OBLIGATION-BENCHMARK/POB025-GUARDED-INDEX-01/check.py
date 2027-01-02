"""Check a guarded slice and scalar selectors through ordinary authoring and native builds."""

import argparse
import ctypes
from hashlib import sha256
import importlib.util
import itertools
import json
import os
from pathlib import Path
import re
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BASELINE = PROTOCOL["baseline"]
PREDECESSOR = HERE.parent / "POB014-OPTION-ROUTING-01/check.py"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
SUITE = "draft/build/server/tests"
VARIANTS = ("reference", "alternative", "shifted")
BODY_RECORD = HERE / "bodies.json"
SPEC = importlib.util.spec_from_file_location("option_route_helpers", PREDECESSOR)
HELPERS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(HELPERS)


def author(client, package, names, bodies, strong):
    """Author separate contracts for exact slice and scalar selector claims."""
    from mcp_e2e import apply_request, local

    workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name in names:
        rules = [
            {"kind": "requires", "predicate": "0 <= n <= 3"},
            {"kind": "requires", "predicate": "0 <= i < n"},
            {"kind": "ensures", "predicate": "0 <= result < n"},
            {"kind": "ensures", "predicate": "result == i"},
        ] if strong else []
        signature = "(n: I64, i: I64) -> I64"
        if name.startswith("slice_"):
            signature = "safe " + signature
        contract = name + "_contract"
        interface = name + "_api"
        operations.extend([
            {"op": "put_contract", "id": contract, "rules": rules},
            {"op": "put_function", "id": name, "signature": signature,
             "canonical_body": bodies[name], "provided_contract": local(contract)},
            {"op": "put_interface", "id": interface, "name": name, "public_contract": local(contract)},
            {"op": "bind", "interface": local(interface), "implementation": local(name),
             "expected_implementation": None},
            {"op": "put_export", "interface": local(interface),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob025_" + name}},
        ])
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "author-index", operations))


def resolve(client, address, workspace, names, bodies):
    """Read back the exact function, provided/public identity and selected binding."""
    tables = client.call("inspect_spg", address)["tables"]
    ids = workspace["identities"]
    results = {}
    for name in names:
        implementation = ids[name]
        function = tables["functions"][implementation]
        interface = ids[name + "_api"]
        contract = ids[name + "_contract"]
        row, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert row["implHash"] == implementation
        assert function["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == contract
        assert function["canonicalBody"] == bodies[name]
        results[name] = {"implementation": implementation, "contract": contract, "interface": interface,
                         "canonicalBody": function["canonicalBody"]}
    return results


def proof_routes(client, bodies):
    """Run ordinary required checks without substituting independent test verdicts."""
    from mcp_e2e import scope

    routes = {}
    for name in bodies:
        workspace = author(client, "pob025_claim_" + name, (name,), bodies, True)
        identity = resolve(client, {"workspace_id": workspace["workspace_id"]}, workspace, (name,), bodies)
        report = HELPERS.report(client, workspace)
        publish = client.call("commit_workspace", scope(workspace), succeeds=report["ok"])
        decision = "published" if report["ok"] else publish["code"]
        if name == "scalar_reference":
            assert decision == "published" and report["status"] == "VERIFIED", (name, report, publish)
        elif name == "scalar_alternative":
            assert decision == "VerificationFailed" and report["status"] == "UNSUPPORTED", (name, report, publish)
        elif name == "scalar_shifted":
            assert decision == "VerificationFailed", (name, report, publish)
        else:
            assert decision == ("published" if report["status"] == "VERIFIED" else "VerificationFailed")
            assert name != "slice_shifted" or decision != "published"
        commit_details = publish.get("verification", {}).get("report", {}).get("report", {})
        routes[name] = {"identity": identity[name], "report": report, "admission": decision,
                        "floating_checks_at_refusal": commit_details.get("floating_checks", [])}
    return routes


def oracle(length, requested, variant):
    """Generate expected returns from explicit list membership and successor traversal."""
    logical = tuple(range(length))
    if requested not in logical:
        return False, -1
    if variant != "shifted":
        return True, logical[requested]
    for entry, successor in itertools.pairwise(logical):
        if entry == requested:
            return True, successor
    return True, -2


def observe(client, bodies, claims):
    """Compare plain-contract exact slice implementations with the independent list oracle."""
    from mcp_e2e import scope

    names = tuple("slice_" + variant for variant in VARIANTS)
    workspace = author(client, "pob025_native_observation", names, bodies, False)
    report = HELPERS.report(client, workspace)
    assert report["ok"] and report["status"] == "NO_OBLIGATIONS"
    snapshot = client.call("commit_workspace", scope(workspace))
    identities = resolve(client, {"snapshot_id": snapshot["snapshot_id"]}, workspace, names, bodies)
    for name in names:
        assert identities[name]["canonicalBody"] == claims[name]["identity"]["canonicalBody"]
        assert identities[name]["implementation"] != claims[name]["identity"]["implementation"]

    runs = {}
    for mode, optimize in (("O0", False), ("O3", True)):
        build = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": optimize})
        artifact = Path(build["artifact"])
        try:
            handle = ctypes.CDLL(str(artifact))
            rows = {}
            for variant, name in zip(VARIANTS, names, strict=True):
                function = getattr(handle, "llmlang_c_pob025_" + name)
                function.argtypes = (ctypes.c_int64, ctypes.c_int64)
                function.restype = ctypes.c_int64
                samples = []
                for length, index in itertools.product(PROTOCOL["domain"]["length"], PROTOCOL["domain"]["index"]):
                    admitted, expected = oracle(length, index, variant)
                    actual = function(length, index)
                    assert expected == actual, (mode, variant, length, index, expected, actual)
                    samples.append({"n": length, "i": index, "admitted": admitted, "expected": expected,
                                    "actual": actual, "O1": 0 <= actual < length if admitted else None,
                                    "O2": actual == index if admitted else None})
                admitted = [row for row in samples if row["admitted"]]
                assert len(admitted) == 6 and len(samples) == 20
                expected_failures = (3, 6) if variant == "shifted" else (0, 0)
                assert tuple(sum(not row[goal] for row in admitted) for goal in ("O1", "O2")) == expected_failures
                rows[name] = samples
            assert build["verification_status"] == "unchecked"
            runs[mode] = {"artifact_sha256": HELPERS.digest(artifact), "artifact_bytes": artifact.stat().st_size,
                          "verification_status": build["verification_status"], "observations": rows}
        finally:
            artifact.unlink()
    return {"report": report, "identities": identities, "runs": runs}


def main():
    """Pin source inputs and record exact submitted queries and bounded native outcomes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("server", type=Path)
    parser.add_argument("queries", type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    sources = {}
    for relative in (PROTOCOL["fixture"], CAPTURE, f"{SUITE}/mcp_e2e.py",
                     f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py",
                     str(PREDECESSOR.relative_to(HERE.parents[3]))):
        material = subprocess.check_output(["git", "-C", root, "show", BASELINE + ":" + relative])
        assert material == (root / relative).read_bytes()
        sources[relative] = HELPERS.digest(root / relative)
    assert HELPERS.digest(args.server) == HELPERS.SERVER_HASH
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", HELPERS.SERVER_SOURCE, BASELINE,
                                        "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons

    bodies = {name: row["canonicalBody"] for name, row in json.loads(BODY_RECORD.read_text()).items()}
    solver_capture = HERE / "capture-z3.sh"
    solver_streams = {}
    try:
        with TemporaryDirectory(prefix="llmlang-guarded-index-") as directory:
            streams = Path(directory) / "solver"
            streams.mkdir()
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory,
                                         "Z3": str(solver_capture), "LLMLANG_REAL_Z3": os.environ["Z3"],
                                         "LLMLANG_Z3_CAPTURE": str(streams)}):
                with server(args.server.resolve(), Path(directory) / "catalog") as client:
                    claims = proof_routes(client, bodies)
                    native = observe(client, bodies, claims)
            args.queries.mkdir(exist_ok=True)
            for name, claim in claims.items():
                digest = claim["report"]["wire_sha256"]
                if digest:
                    captured = Path(directory) / (digest + ".bpl")
                    assert digest == HELPERS.digest(captured)
                    (args.queries / (name + ".bpl")).write_bytes(captured.read_bytes())
            for stream in streams.iterdir():
                raw = stream.read_bytes()
                if b"(check-sat)" not in raw:
                    continue
                normalized = re.sub(rb"(?m)^\(set-option :timeout [0-9]+\)$",
                                    b"(set-option :timeout OBSERVED)", raw)
                key = sha256(normalized).hexdigest()
                if key in solver_streams:
                    assert raw == (args.queries / (key + ".smt2")).read_bytes()
                (args.queries / (key + ".smt2")).write_bytes(raw)
                replay_output = subprocess.check_output([os.environ["Z3"], str(stream)], text=True)
                answers = [row for row in replay_output.splitlines() if row in ("sat", "unsat", "unknown")]
                assert len(answers) == raw.count(b"(check-sat)")
                solver_streams[key] = {"sha256": HELPERS.digest(stream), "answers": answers}
            assert solver_streams, "no direct solver query observed"
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"baseline": BASELINE, "source_hashes": sources, "python": platform.python_version(),
                      "runner": HELPERS.digest(Path(__file__)), "bodies": HELPERS.digest(BODY_RECORD),
                      "solver_capture": HELPERS.digest(solver_capture), "solver_streams": solver_streams,
                      "server": HELPERS.SERVER_HASH, "verifiers": {name: HELPERS.digest(Path(os.environ[name]))
                      for name in ("BOOGIE", "Z3")}, "claims": claims, "native": native}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

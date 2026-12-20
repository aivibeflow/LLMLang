"""Capture exact ordinary POB-033 ordinary obligations and execute the admitted bodies."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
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
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
VERIFY = BENCH + "/POB-037-COMMIT-MARKER/check.py"
TESTS = "draft/build/server/tests"
SERVER_HASH = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SIGNATURE = "(available: I64, old: I64, failed: I64, cut: I64) -> I64"
ACTIVE = tuple(point for point in product((1,), range(3), range(2), range(7))
               if point[3] != 4 or point[2] == 0)
ACTIVE = tuple(point for point in ACTIVE if point[3] not in (5, 6) or point[2] == 1)
DOMAIN = (*ACTIVE, *product((0,), range(3), range(2), (0,)))
PRIOR = "((cut == 1 and 0 <= result and result < 128) or (cut != 1 and 256 * old + 128 <= result and result < 256 * old + 256))"
RESULTS = (
    "(cut != 0 or failed != 0 or result == 256 * old + 128 + 20 * (old + 1) + 1)",
    "(cut != 0 or failed != 1 or result == 256 * old + 128 + 20 * old + 1)",
    "(cut != 1 or result == 16 * old)",
    "(cut != 2 or result == 256 * old + 192 + 16 * old)",
    "(cut != 3 or result == 256 * old + 192 + 16 * (old + 1))",
    "(cut != 4 or result == 256 * old + 128 + 16 * (old + 1))",
    "(cut != 5 or result == 256 * old + 192 + 16 * old)",
    "(cut != 6 or result == 256 * old + 128 + 16 * old)",
)
ACCEPTED = {"reference": True, "ignore_undo": False, "return_only": False}
PHASES = {"accepted": ACCEPTED, "ignore_undo_full": {"ignore_undo": True},
          "return_only_full": {"return_only": True}, "wrong_prior_o1": {"wrong_prior": False}}



def digest(material):
    """Name exact archived bytes."""
    return sha256(material).hexdigest()


def run(*arguments):
    """Read a bounded tool response."""
    return subprocess.check_output(arguments, timeout=30)


def rules(full):
    """State the prepared-prior and exact checkpoint observations separately."""
    requires = ("available == 1", "0 <= old <= 2", "0 <= failed <= 1", "0 <= cut <= 6",
                "(cut != 4 or failed == 0)", "(cut != 5 or failed == 1)", "(cut != 6 or failed == 1)")
    ensures = (PRIOR, *RESULTS) if full else (PRIOR,)
    return [{"kind": kind, "predicate": text}
            for kind, conditions in (("requires", requires), ("ensures", ensures)) for text in conditions]


def author(client, label, subjects):
    """Author the exact offered and required claims through ordinary editing."""
    from c_import_target import VERSION, binding
    from mcp_e2e import apply_request, local

    package = client.call("create_package", {"name": "pob033_" + label, "language_version": "2.5.8.1.1"})
    operations = [VERSION]
    for name, full in subjects.items():
        contract = local(name + "_contract")
        operations.extend([{"op": "put_contract", "id": contract["local"], "rules": rules(full)},
                           {"op": "put_function", "id": name, "signature": SIGNATURE,
                            "canonical_body": BODIES[name], "provided_contract": contract}])
        declarations = binding(name, exported=True)
        declarations[0]["public_contract"] = contract
        operations.extend(declarations)
    return client.call("apply_change_set", apply_request(package["workspace_id"], 0, label, operations))


def graph(client, workspace, subjects):
    """Verify read-back subject, binding and exact rules before running the gate."""
    ids = workspace["identities"]
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    result = {}
    for name, full in subjects.items():
        impl, interface, contract = (ids[key] for key in (name, name + "_api", name + "_contract"))
        function = tables["functions"][impl]
        selected, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert selected["implHash"] == impl and function["canonicalBody"] == BODIES[name]
        assert function["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == contract
        actual = sorted((row["kind"], row["predicate"]["expression"])
                        for row in tables["contract_rules"].values() if row["contractHash"] == contract)
        assert actual == sorted((row["kind"], row["predicate"]) for row in rules(full))
        result[name] = {"implementation": impl, "interface": interface, "contract": contract,
                        "canonicalBody": function["canonicalBody"], "rules": actual}
    return result


def observe(client, snapshot):
    """Read each result on the finite original carrier without assuming its operation."""
    modes = {}
    for mode, optimized in (("O0", False), ("O3", True)):
        output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                               "artifact_kind": "c_shared", "optimize": optimized})
        artifact, header = (Path(output[key]) for key in ("artifact", "header"))
        try:
            assert artifact.stat().st_size < 5 * 1024 * 1024
            library = ctypes.CDLL(str(artifact))
            values = {}
            for name in ACCEPTED:
                abi = getattr(library, "llmlang_c_" + name)
                abi.argtypes, abi.restype = (ctypes.c_int64,) * 4, ctypes.c_int64
                values[name] = [[*point, abi(*point)] for point in DOMAIN]
            modes[mode] = {"rows": values, "status": output["verification_status"],
                           "elf_sha256": digest(artifact.read_bytes()), "elf_bytes": artifact.stat().st_size}
        finally:
            artifact.unlink()
            header.unlink()
    return modes


def evidence(args, scratch):
    """Collect actual ordinary proof inputs and admission outcomes."""
    from mcp_e2e import scope, server, shutdown_suite_daemons

    captured = scratch / "boogie"
    captured.mkdir()
    archive_function = runpy.run_path(str(args.checkout / VERIFY))["verify"]
    environment = {"BOOGIE": str(args.checkout / CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
                   "LLMLANG_BPL_CAPTURE": str(captured), "RUSTC": str(args.rustc), "Z3": str(args.z3),
                   "TMPDIR": str(scratch)}
    try:
        with patch.dict(os.environ, environment), server(args.server, scratch / "catalog") as client:
            proof = {}
            for label, subjects in PHASES.items():
                workspace = author(client, label, subjects)
                identities = graph(client, workspace, subjects)
                observed = archive_function(client, workspace, captured, args.archive, label)
                allowed = label == "accepted"
                assert observed["ok"] == allowed, (label, observed)
                decision = client.call("commit_workspace", scope(workspace), succeeds=allowed)
                assert allowed or decision["code"] == "VerificationFailed", decision
                if allowed:
                    snapshot = decision["snapshot_id"]
                proof[label] = {"expected_scope": identities, "evidence": observed,
                                "gate": "published" if allowed else decision["code"]}
            hosted = observe(client, snapshot)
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
    history = str(Path(PROTOCOL["historical_evidence"]).parent)
    archived = tuple(BENCH + "/" + history + "/" + key
                     for key in ("evidence.json", "journal.py", "protocol.json", "check.py"))
    required = (BENCH + "/" + PROTOCOL["case"], VERIFY, CAPTURE, *archived,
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
    args.archive.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-pob027-run-") as temporary:
        results = evidence(args, Path(temporary))
    fixtures = {name: digest((HERE / name).read_bytes()) for name in ("bodies.json", "protocol.json", "check.py")}
    print(json.dumps({"sources": sources, "tools": tools, "fixtures": fixtures, **results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

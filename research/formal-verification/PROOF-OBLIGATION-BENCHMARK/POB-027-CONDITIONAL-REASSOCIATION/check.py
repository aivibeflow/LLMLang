"""Capture exact ordinary POB-027 obligations and execute the admitted bodies."""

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
SIGNATURE = "(op: I64, x: I64, y: I64, z: I64) -> I64"
DOMAIN = tuple(product(range(2), range(3), range(3), range(3)))
GROUPS = "((op == 0 and ((x + y) + z) == (x + (y + z))) or (op == 1 and ((x - y) - z) == (x - (y - z))))"
RESULT = "((op == 0 and result == ((x + y) + z)) or (op == 1 and result == ((x - y) - z)))"
ACCEPTED = {"reference": (True, True, True), "alternative": (True, True, True), "mutation": (True, True, False)}
PHASES = {"accepted": ACCEPTED,
          "mutation_full": {"mutation": (True, True, True)},
          "wide_body_o1": {"reference": (False, False, False)},
          "wide_public": {"reference": (True, False, True)}}


def digest(material):
    """Name exact archived bytes."""
    return sha256(material).hexdigest()


def run(*arguments):
    """Read a bounded tool response."""
    return subprocess.check_output(arguments, timeout=30)


def rules(admitted, equality):
    """Return the explicit input admission and independently stated O1/O2."""
    domain = ("0 <= op <= 1", "0 <= x <= 2", "0 <= y <= 2", "0 <= z <= 2")
    requires = (*domain, "op == 0") if admitted else domain
    ensures = (GROUPS, RESULT) if equality else (GROUPS,)
    return [{"kind": kind, "predicate": text}
            for kind, conditions in (("requires", requires), ("ensures", ensures)) for text in conditions]


def author(client, label, subjects):
    """Author scoped provided/public contracts through stock Toolchain."""
    from c_import_target import VERSION, binding
    from mcp_e2e import apply_request, local

    package = client.call("create_package", {"name": "pob027_" + label, "language_version": "2.5.8.1.1"})
    operations = [VERSION]
    for name, (admitted, public_admitted, equality) in subjects.items():
        provided = local(name + "_provided")
        public = local(name + "_public") if admitted != public_admitted else provided
        operations.append({"op": "put_contract", "id": provided["local"], "rules": rules(admitted, equality)})
        if public != provided:
            operations.append({"op": "put_contract", "id": public["local"], "rules": rules(public_admitted, equality)})
        operations.append({"op": "put_function", "id": name, "signature": SIGNATURE,
                           "canonical_body": BODIES[name], "provided_contract": provided})
        declarations = binding(name, exported=True)
        declarations[0]["public_contract"] = public
        operations.extend(declarations)
    return client.call("apply_change_set", apply_request(package["workspace_id"], 0, label, operations))


def graph(client, workspace, subjects):
    """Check read-back bodies, exact rule sets and selected implementation."""
    ids = workspace["identities"]
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    result = {}
    for name, (admitted, public_admitted, equality) in subjects.items():
        impl, interface, provided = (ids[key] for key in (name, name + "_api", name + "_provided"))
        public = ids[name + "_public"] if admitted != public_admitted else provided
        function = tables["functions"][impl]
        selected, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert selected["implHash"] == impl and function["canonicalBody"] == BODIES[name]
        assert function["providedContractHash"] == provided
        assert tables["interfaces"][interface]["publicContractHash"] == public
        scopes = {}
        for role, identifier, accepts_add_only in (("provided", provided, admitted), ("public", public, public_admitted)):
            declared = {(row["kind"], row["predicate"]["expression"])
                        for row in tables["contract_rules"].values() if row["contractHash"] == identifier}
            assert declared == {(row["kind"], row["predicate"]) for row in rules(accepts_add_only, equality)}
            scopes[role] = {"identity": identifier, "rules": sorted(declared)}
        result[name] = {"implementation": impl, "interface": interface,
                        "scopes": scopes, "canonicalBody": function["canonicalBody"]}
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
    required = (BENCH + "/" + PROTOCOL["case"], VERIFY, CAPTURE,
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

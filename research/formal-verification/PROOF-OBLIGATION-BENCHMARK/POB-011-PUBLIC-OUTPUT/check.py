"""Observe exact ordinary proof admission for finite inert public projections."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import product
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {name: row["canonicalBody"] for name, row in json.loads((HERE / "bodies.json").read_bytes()).items()}
BENCH = Path("research/formal-verification/PROOF-OBLIGATION-BENCHMARK")
TESTS = Path("draft/build/server/tests")
BOOGIE_CAPTURE = Path("research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh")
Z3_CAPTURE = BENCH / "POB025-GUARDED-INDEX-01/capture-z3.sh"
SIGNATURE = "(public_value: I64, left_marker: I64, right_marker: I64, read_granted: I64) -> I64"
PROJECTION = "(public_value: I64, marker: I64, read_granted: I64) -> I64"
PUBLIC = "0 <= public_value <= 2"
PROVIDED = (PUBLIC, "0 <= marker <= 2", "read_granted == 0")
PAIR = (PUBLIC, "0 <= left_marker <= 2", "0 <= right_marker <= 2")
PAIR_RESULT = "result == 5 * public_value"


def digest(path):
    """Hash exact source or locally produced immutable bytes."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def command(*args):
    """Run the fixed pinned program with a bounded wait."""
    return subprocess.check_output(args, timeout=30)


def contract(name, preconditions, consequences):
    """Construct an ordinary callable requirement."""
    rules = [{"kind": kind, "predicate": rule}
             for kind, clauses in (("requires", preconditions), ("ensures", consequences)) for rule in clauses]
    return {"op": "put_contract", "id": name, "rules": rules}


def function(name, signature, body, provided):
    """Authorize only the named inert scalar body under its supplied declared contract."""
    return {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
            "provided_contract": provided}


def author(mcp, client, label):
    """Offer the exact body and freeze the provider and contract pins before writing the caller."""
    work = client.call("create_package", {"name": "pob011_" + label, "language_version": "2.5.8.1.1"})
    plain = label == "plain_constant"
    calls = label in ("pair", "widened")
    bounds = PAIR + ("0 <= read_granted <= 1" if label == "widened" else "read_granted == 0",)
    expected = {"pair": (bounds, (PAIR_RESULT,))} if not plain else {"pair": ((), ())}
    if calls:
        expected["projection"] = (PROVIDED, ("result == public_value",))
    definitions = [{"op": "set_version", "version": "1", "expected_version": None}]
    definitions.extend(contract(name + "_contract", *rules) for name, rules in expected.items())
    if calls:
        definitions.append(function("projection", PROJECTION, BODIES["projection"], mcp.local("projection_contract")))
    defined = client.call("apply_change_set", mcp.apply_request(work["workspace_id"], 0, "declarations", definitions))
    known = defined["identities"]
    if calls:
        body = BODIES["pair"].replace("PROJECTION", known["projection"]).replace("REQUIRED", known["projection_contract"])
    else:
        body = BODIES["constant"]
    declaration = [
        function("pair", SIGNATURE, body, known["pair_contract"]),
        {"op": "put_interface", "id": "pair_api", "name": "pair", "public_contract": known["pair_contract"]},
        {"op": "bind", "interface": mcp.local("pair_api"), "implementation": mcp.local("pair"),
         "expected_implementation": None},
        {"op": "put_export", "interface": mcp.local("pair_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob011_pair"}},
    ]
    workspace = client.call("apply_change_set", mcp.apply_request(work["workspace_id"], defined["revision"],
                            "bound pair", declaration))
    ids = known | workspace["identities"]
    tables = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})["tables"]
    observed = {}
    for name, (requires, ensures) in expected.items():
        row = tables["functions"][ids[name]]
        exact = ids[name + "_contract"]
        assert row["providedContractHash"] == exact
        actual = sorted((rule["kind"], rule["predicate"]["expression"]) for rule in tables["contract_rules"].values()
                        if rule["contractHash"] == exact)
        assert actual == sorted((kind, clause) for kind, clauses in (("requires", requires), ("ensures", ensures))
                                for clause in clauses)
        assert row["canonicalBody"] == (body if name == "pair" else BODIES["projection"])
        observed[name] = {"implementation": ids[name], "contract": exact, "rules": actual, "body": row["canonicalBody"]}
    interface = ids["pair_api"]
    binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
    assert binding["implHash"] == ids["pair"] and tables["interfaces"][interface]["publicContractHash"] == ids["pair_contract"]
    return workspace, observed


def account(mcp, client, label):
    """Read persisted obligation roles and the required commit disposition."""
    workspace, subjects = author(mcp, client, label)
    query = mcp.scope(workspace)
    checked = client.call("verify_workspace", query)
    report = checked["report"]["report"]
    ok = label in ("pair", "plain_constant")
    assert checked["report"]["ok"] == ok
    result = client.call("commit_workspace", query, succeeds=ok)
    if not ok:
        assert result["code"] == "VerificationFailed" and "snapshot_id" not in result
    root = f"llmlang://workspace/{query['workspace_id']}/object"
    rows = []
    for run in checked.get("run_ids", []):
        evidence = mcp.read_object(client, f"{root}/verification_runs/{run}")["row"]
        obligation = mcp.read_object(client, f"{root}/verification_obligations/{evidence['obligation_hash']}")["row"]
        rows.append({"status": evidence["status"], "obligation": obligation})
    return {"subjects": subjects, "report": report, "failures": checked["failures"],
            "runs": sorted(rows, key=lambda row: row["obligation"]["obligation_hash"]),
            "gate": "published" if ok else result["code"], "snapshot": result.get("snapshot_id")}


def observe(client, claims):
    """Run only the published positive and harmless constant, always in no-read scope."""
    results = {}
    assert claims["constant"]["subjects"]["pair"]["body"] == claims["plain_constant"]["subjects"]["pair"]["body"]
    for mode, optimize in (("O0", False), ("O3", True)):
        results[mode] = {}
        for name in ("pair", "plain_constant"):
            snapshot = claims[name]["snapshot"]
            built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                "artifact_kind": "c_shared", "optimize": optimize})
            assert built["snapshot_id"] == snapshot and built["verification_status"] == "unchecked"
            artifact, header = Path(built["artifact"]), Path(built["header"])
            try:
                binary = ctypes.CDLL(str(artifact))
                symbol = binary.llmlang_c_pob011_pair
                symbol.argtypes, symbol.restype = (ctypes.c_int64,) * 4, ctypes.c_int64
                calls = [[*values, 0, symbol(*values, 0)] for values in product(range(3), repeat=3)]
                results[mode][name] = {"artifact_sha256": digest(artifact), "header_sha256": digest(header),
                                       "snapshot": snapshot, "status": built["verification_status"], "rows": calls}
            finally:
                artifact.unlink()
                header.unlink()
    return results


def main():
    """Use the unchanged Toolchain and capture its exact underlying backend inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "boogie", "z3", "archive"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    paths = [BENCH / PLAN["case"], BOOGIE_CAPTURE, Z3_CAPTURE, TESTS / "mcp_e2e.py", TESTS / "mcp_test_daemon.py",
             Path("draft/build/server/mcp_client.py"), BENCH / "POB015-DEFINED-DIVISION-01/check.py"]
    pins = {}
    for path in paths:
        archived = command("git", "-C", args.checkout, "show", f"{PLAN['baseline']}:{path}")
        assert archived == (args.checkout / path).read_bytes()
        pins[str(path)] = sha256(archived).hexdigest()
    assert pins[str(BENCH / PLAN["case"])] == PLAN["case_sha256"]
    assert not command("git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"], PLAN["baseline"],
                       "--", "draft/src/library", "draft/src/server", "draft/build/server/Cargo.lock")
    binaries = {name: digest(getattr(args, name)) for name in ("server", "rustc", "boogie", "z3")}
    assert binaries["server"] == PLAN["server_sha256"]
    sys.path.insert(0, str(args.checkout / TESTS))
    import mcp_e2e as mcp

    args.archive.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-pob011-") as temporary:
        root = Path(temporary)
        submitted = root / "wire"
        submitted.mkdir()
        environment = {"BOOGIE": str(args.checkout / BOOGIE_CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
                       "LLMLANG_BPL_CAPTURE": str(submitted), "Z3": str(args.checkout / Z3_CAPTURE),
                       "LLMLANG_REAL_Z3": str(args.z3), "LLMLANG_Z3_CAPTURE": str(submitted), "RUSTC": str(args.rustc)}
        try:
            with patch.dict(os.environ, environment), mcp.server(args.server, root / "catalog") as client:
                claims = {label: account(mcp, client, label) for label in ("pair", "constant", "widened", "plain_constant")}
                rows = observe(client, claims)
        finally:
            mcp.shutdown_suite_daemons()
        wire = sorted({digest(path) + path.suffix for path in submitted.iterdir()})
        for path in submitted.iterdir():
            (args.archive / (digest(path) + path.suffix)).write_bytes(path.read_bytes())
    versions = {"python": sys.version.split()[0], "rustc": command(args.rustc, "--version").decode().strip(),
                "boogie": command(args.boogie, "/version").decode().splitlines()[0],
                "z3": command(args.z3, "--version").decode().strip()}
    print(json.dumps({"claims": claims, "native": rows, "wire": wire, "sources": pins, "tools": binaries,
                      "versions": versions, "inputs": {name: digest(HERE / name)
                                   for name in ("check.py", "protocol.json", "bodies.json")}}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

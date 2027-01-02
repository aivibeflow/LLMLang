"""Run the maintained ordinary concurrency gate on exact POB-020 subjects."""

import argparse
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
from shutil import copytree
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {name: item["canonicalBody"] for name, item in json.loads((HERE / "bodies.json").read_bytes()).items()}
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
TESTS = "draft/build/server/tests"
SERVER_HASH = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
LEGAL = "result == 6 or result == 9 or result == 10"
CLAIMS = {"reference": ("reference", "result == -1 or " + LEGAL),
          "alternative": ("alternative", "result == -1 or " + LEGAL),
          "mutation": ("mutation", "result == -1 or " + LEGAL),
          "no_start_failure": ("reference", LEGAL),
          "truthful_mutation": ("mutation", "result == -1 or result == 5 or " + LEGAL)}


def digest(payload):
    """Identify exact evidence bytes."""
    return sha256(payload).hexdigest()


def run(*arguments):
    """Bound every local subtool."""
    return subprocess.check_output(arguments, timeout=35)


def author(client, primitives, name, variant, predicate):
    """Select the normal hosted-builtin provider and attach the exact claim."""
    from atomic_builtins import EDITION
    from c_import_target import VERSION, binding
    from mcp_e2e import apply_request, local

    package = client.call("create_package", {"name": "pob020_" + name, "language_version": EDITION})
    contract = local("proof")
    declarations = binding("probe", exported=True)
    declarations[0]["public_contract"] = contract
    actions = [
        VERSION,
        {"op": "pin_dependency", "name": "builtin", "version": primitives["version"], "expected_version": None},
        {"op": "put_contract", "id": contract["local"], "rules": [{"kind": "ensures", "predicate": predicate}]},
        {"op": "put_function", "id": "probe", "signature": "() -> I64",
         "canonical_body": BODIES[variant], "provided_contract": contract},
        *declarations,
    ]
    return client.call("apply_change_set", apply_request(package["workspace_id"], 0, name, actions))


def graph(client, workspace, variant, predicate):
    """Resolve exact body and both contract roles in the normal catalog."""
    ids = workspace["identities"]
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    implementation, interface, claim = (ids[name] for name in ("probe", "probe_api", "proof"))
    binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
    body = tables["functions"][implementation]
    rule, = [row for row in tables["contract_rules"].values() if row["contractHash"] == claim]
    assert body["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == claim
    assert binding["implHash"] == implementation and body["canonicalBody"] == BODIES[variant]
    assert rule["predicate"]["expression"] == predicate
    return {"implementation": implementation, "interface": interface, "contract": claim,
            "rule": rule["ruleHash"], "body": body["canonicalBody"], "predicate": predicate}


def verify(client, workspace):
    """Preserve actual bounded model jobs, result sets, failures and saved scopes."""
    from mcp_e2e import read_object, scope

    request = scope(workspace)
    verified = client.call("verify_workspace", request)
    root = f"llmlang://workspace/{request['workspace_id']}/object"
    records = []
    for run_id in verified.get("run_ids", []):
        run_record = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{root}/verification_obligations/{run_record['obligation_hash']}")["row"]
        records.append({"status": run_record["status"], "obligation": obligation})
    report = verified["report"]
    return {"ok": report["ok"], "status": report["report"]["status"],
            "sequence": report["report"].get("concurrency_checks", []),
            "failures": verified["failures"],
            "runs": sorted(records, key=lambda row: row["obligation"]["obligation_hash"])}


def proof_claims(client, primitives):
    """Capture all variants at the required publication boundary."""
    from mcp_e2e import scope

    records, published = {}, {}
    for name, (variant, predicate) in CLAIMS.items():
        workspace = author(client, primitives, name, variant, predicate)
        identity = graph(client, workspace, variant, predicate)
        report = verify(client, workspace)
        should_publish = name in ("reference", "alternative", "truthful_mutation")
        assert report["ok"] == should_publish, (name, report)
        decision = client.call("commit_workspace", scope(workspace), succeeds=should_publish)
        if should_publish:
            published[name] = decision["snapshot_id"]
        else:
            assert decision["code"] == "VerificationFailed", decision
        records[name] = {"subject": identity, "proof": report,
                         "gate": "published" if should_publish else decision["code"]}
    return records, published


def execute_artifact(client, snapshot, optimize):
    """Run finite ordinary hosted samples without forcing a worker schedule."""
    build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    image, header = (Path(build[key]) for key in ("artifact", "header"))
    try:
        assert image.stat().st_size < 5 * 1024 * 1024
        library = ctypes.CDLL(str(image))
        entry = library.llmlang_c_probe
        entry.argtypes, entry.restype = (), ctypes.c_int64
        samples = [entry() for _ in range(64)]
        return {"samples": samples, "digest": digest(image.read_bytes()),
                "size": image.stat().st_size, "verification_status": build["verification_status"]}
    finally:
        image.unlink()
        header.unlink()


def replay(args, directory):
    """Use the stocked hosted-thread fixture without changing any gate."""
    from atomic_builtins import publish
    from mcp_e2e import server, shutdown_suite_daemons

    environment = {"RUSTC": str(args.rustc), "BOOGIE": str(args.boogie), "Z3": str(args.z3),
                   "TMPDIR": str(directory)}
    try:
        with patch.dict(os.environ, environment), server(args.server, directory / "catalog") as client:
            if args.primitive:
                primitives = client.call("import_package", {"path": str(args.primitive)})
            else:
                primitives = publish(client.call, host_threads=True)
                if args.export_primitive:
                    copytree(primitives["package_path"], args.export_primitive)
            records, snapshots = proof_claims(client, primitives)
            outcomes = {name: {mode: execute_artifact(client, snapshot, optimize)
                               for mode, optimize in (("O0", False), ("O3", True))}
                        for name, snapshot in snapshots.items()}
        return {"proof": records, "native": outcomes,
                "primitive_snapshot": primitives["snapshot_id"], "primitive_version": primitives["version"]}
    finally:
        shutdown_suite_daemons()


def main():
    """Bind all executable and stock helper identities to the preregistration."""
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("checkout", "server", "rustc", "boogie", "z3"):
        parser.add_argument(label, type=lambda path: Path(path).resolve())
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument("--primitive", type=lambda path: Path(path).resolve())
    sources.add_argument("--export-primitive", type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    baseline = PROTOCOL["baseline"]
    paths = (BENCH + "/" + PROTOCOL["case"], TESTS + "/mcp_e2e.py", TESTS + "/c_import_target.py",
             TESTS + "/mcp_test_daemon.py", "draft/build/server/mcp_client.py",
             "draft/build/server/atomic_builtins.py")
    sources = {}
    if args.primitive:
        identity = json.loads((HERE / "primitive-identity.json").read_bytes())
        members = {path.name: digest(path.read_bytes()) for path in args.primitive.iterdir()}
        assert members == identity["files"]
    for relative in paths:
        material = run("git", "-C", args.checkout, "show", baseline + ":" + relative)
        assert material == (args.checkout / relative).read_bytes()
        sources[relative] = digest(material)
    assert not run("git", "-C", args.checkout, "diff", "--name-only", PROTOCOL["server_revision"], baseline, "--",
                   "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "rustc", "boogie", "z3")}
    assert tools["server"] == SERVER_HASH
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    with TemporaryDirectory(prefix="llmlang-pob020-run-") as temporary:
        ordinary = replay(args, Path(temporary))
    print(json.dumps({"sources": sources, "tools": tools, **ordinary}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

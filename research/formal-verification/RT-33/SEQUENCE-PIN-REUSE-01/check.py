"""Observe exact ordinary sequence obligations around a versioned provider rebind."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = {key: row["canonicalBody"] for key, row in json.loads((HERE / "bodies.json").read_text()).items()}
BASELINE = PROTOCOL["baseline"]
TESTS = "draft/build/server/tests"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
RULE = "append_initialized_byte(dst, prefix, byte)"
NAME = "byte_storage_rebind"
CONSUMER = "sequence_rebind_probe"


def run(arguments, **kwargs):
    """Run a bounded independent source or solver observation."""
    return subprocess.check_output(arguments, timeout=20, **kwargs)


def digest(data):
    """Identify exact transport bytes."""
    return sha256(data).hexdigest()


def check_inputs(args):
    """Pin the maintained authoring fixture, proof source and cached executable."""
    paths = (f"{TESTS}/byte_prefix_target.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
             "draft/build/server/stdlib_io_packages.py", "draft/build/server/mcp_client.py",
             "draft/src/server/sequence_proof.rs", "draft/src/server/verification_runs.rs",
             "draft/src/server/lib.rs")
    observed = {}
    for path in paths:
        source = run(["git", "-C", args.checkout, "show", f"{BASELINE}:{path}"])
        assert source == (args.checkout / path).read_bytes()
        observed[path] = digest(source)
    assert not run(["git", "-C", args.checkout, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    assert digest(args.server.read_bytes()) == SERVER_SHA
    return observed


def version(value, expected=None):
    """Emit an ordinary semantic version operation."""
    return {"op": "set_version", "version": value, "expected_version": expected}


def pin(dependency, expected=None):
    """Use the package revision returned by the normal publication API."""
    return {"op": "pin_dependency", "name": NAME, "version": dependency,
            "expected_version": expected}


def provider(client, label, release):
    """Author a maintained append body with the unchanged proof claim."""
    from mcp_e2e import apply_request, local
    from stdlib_io_packages import APPEND_BYTE_SIGNATURE

    workspace = client.call("create_package", {"name": NAME, "language_version": "2.5.8.1.1"})
    contract, implementation, interface = map(local, ("contract", "body", "interface"))
    operations = [
        version(release),
        {"op": "put_contract", "id": "contract", "rules": [{"kind": "ensures", "predicate": RULE}]},
        {"op": "put_function", "id": "body", "signature": APPEND_BYTE_SIGNATURE,
         "canonical_body": BODIES[label], "provided_contract": contract},
        {"op": "put_interface", "id": "interface", "name": f"{NAME}.append", "public_contract": contract},
        {"op": "bind", "interface": interface, "implementation": implementation,
         "expected_implementation": None},
    ]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, release, operations))


def consumer(client, dependency, release, *, unrelated=False):
    """Author the unchanged maintained-style sequence forwarding body."""
    from mcp_e2e import apply_request, local
    from stdlib_io_packages import APPEND_BYTE_SIGNATURE

    workspace = client.call("create_package", {"name": CONSUMER, "language_version": "2.5.8.1.1"})
    operations = [
        version(release), pin(dependency),
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "probe", "signature": APPEND_BYTE_SIGNATURE,
         "canonical_body": BODIES["caller"], "provided_contract": local("plain")},
        {"op": "put_interface", "id": "entry", "name": f"{CONSUMER}.probe", "public_contract": local("plain")},
        {"op": "bind", "interface": local("entry"), "implementation": local("probe"),
         "expected_implementation": None},
    ]
    if unrelated:
        operations.append({"op": "put_contract", "id": "unused", "rules": [
            {"kind": "ensures", "predicate": "result == 77"},
        ]})
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, release, operations))


def stream_lengths(directory):
    """Record solver stream offsets before one ordinary request."""
    return {path: path.stat().st_size for path in directory.glob("*.smt2")}


def retain_wire(directory, offsets, bundle, queries):
    """Retain each actual solver request and attach its stable assertion/query identity."""
    transports = []
    for path in directory.glob("*.smt2"):
        received = path.read_bytes()[offsets.get(path, 0):]
        for part in received.split(b"(reset)\n")[1:]:
            if b"(check-sat)" not in part:
                continue
            wire = b"(reset)\n" + part.split(b'(echo "llmlang-response-end")', 1)[0]
            normalized = re.sub(rb"(?m)^\(set-option :timeout [0-9]+\)$",
                                b"(set-option :timeout OBSERVED)", wire)
            archived = queries / (digest(wire) + ".smt2")
            archived.write_bytes(wire)
            bundle.add(archived)
            transports.append({"exact_sha256": digest(wire), "normalized_sha256": digest(normalized)})
    return sorted(transports, key=lambda row: (row["normalized_sha256"], row["exact_sha256"]))


def sequence_check_rows(report):
    """Retain exact proof role fields while excluding transient solver process identity."""
    return [{field: value for field, value in row.items() if field != "solver"}
            for row in report["sequence_checks"]]


def verify(client, workspace, directory, bundle, queries):
    """Record production role, solver-check and saved obligation identities."""
    from mcp_e2e import read_object, scope

    request = scope(workspace)
    offsets = stream_lengths(directory)
    returned = client.call("verify_workspace", request)
    wires = retain_wire(directory, offsets, bundle, queries)
    data = returned["report"]["report"]
    prefix = f"llmlang://workspace/{request['workspace_id']}/object"
    runs = []
    for run_id in returned["run_ids"]:
        run_row = read_object(client, f"{prefix}/verification_runs/{run_id}")["row"]
        subject = read_object(client, f"{prefix}/verification_obligations/{run_row['obligation_hash']}")["row"]
        runs.append({"status": run_row["status"], "subject": subject})
    checks = sequence_check_rows(data)
    assert data["sequence_solver"]["version"] == "4.13.3"
    launched = sum(row["solver_check"] for row in checks)
    assert len(wires) == launched, (checks, wires, returned["cache_stats"])
    return {"status": data["status"], "ok": returned["report"]["ok"], "checks": checks,
            "wires": wires, "direct_z3_checks": returned["cache_stats"]["direct_z3_checks_started"],
            "runs": sorted(runs, key=lambda row: row["subject"]["obligation_hash"])}


def call_row(record, provider_hash):
    """Enforce exactly one ordinary consumed sequence rule for the chosen provider."""
    row, = [row for row in record["checks"] if row["kind"] == "call_refinement"]
    assert row["predicate"] == RULE and row["status"] == "VERIFIED"
    assert row["implementation_hash"] == provider_hash
    return row


def replay(args, scratch, queries):
    """Measure the normalized exact pin change and an independent fresh B check."""
    from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons

    stream = scratch / "streams"
    stream.mkdir()
    bundle = set()
    rows = {}
    environments = {"Z3": str(HERE / "capture.sh"), "LLMLANG_SEQUENCE_STREAMS": str(stream),
                    "LLMLANG_SEQUENCE_REAL_Z3": str(args.z3)}
    try:
        with patch.dict(os.environ, environments):
            with server(args.server, scratch / "shared") as client:
                provider_packages = {}
                provider_ids = {}
                for label, release in (("A", "1"), ("B", "2"), ("bad", "3")):
                    workspace = provider(client, label, release)
                    provider_ids[label] = workspace["identities"]
                    result = verify(client, workspace, stream, bundle, queries)
                    rows["provider_" + label] = result
                    if label == "bad":
                        assert not result["ok"] and result["status"] == "UNKNOWN"
                        assert "a verification condition has a countermodel" in {
                            row.get("reason") for row in result["checks"]
                        }
                        rejected = client.call("commit_workspace", scope(workspace), succeeds=False)
                        assert rejected["code"] == "VerificationFailed"
                        result["publication"] = rejected["code"]
                    else:
                        assert result["ok"]
                        provider_packages[label] = client.call("commit_workspace", scope(workspace))
                        assert provider_packages[label]["snapshot_id"]
                        result["publication"] = "published"
                assert provider_ids["A"]["body"] != provider_ids["B"]["body"]
                assert provider_ids["A"]["contract"] == provider_ids["B"]["contract"]
                a, b = (provider_packages[label]["version"] for label in ("A", "B"))
                workspace = consumer(client, a, "1")
                rows["A_cold"] = verify(client, workspace, stream, bundle, queries)
                rows["A_exact_repeat"] = verify(client, workspace, stream, bundle, queries)
                edited = client.call("apply_change_set", apply_request(
                    workspace["workspace_id"], workspace["revision"], "rebind-b", [version("2", "1"), pin(b, a)]))
                rows["B_rebound"] = verify(client, edited, stream, bundle, queries)
                rows["B_exact_repeat"] = verify(client, edited, stream, bundle, queries)
                unrelated = client.call("apply_change_set", apply_request(
                    edited["workspace_id"], edited["revision"], "unused-contract", [
                        {"op": "put_contract", "id": "unused", "rules": [
                            {"kind": "ensures", "predicate": "result == 77"},
                        ]},
                    ]))
                rows["B_unselected_edit"] = verify(client, unrelated, stream, bundle, queries)
                assert all(rows[label]["ok"] for label in
                           ("A_cold", "A_exact_repeat", "B_rebound", "B_exact_repeat", "B_unselected_edit"))
                assert client.call("commit_workspace", scope(unrelated))["snapshot_id"]
                rows["B_unselected_edit"]["publication"] = "published"
            with server(args.server, scratch / "cold") as client:
                for package in provider_packages.values():
                    result = client.call("import_package", {"path": package["package_path"]})
                    assert result["snapshot_id"] == package["snapshot_id"]
                fresh = consumer(client, b, "2", unrelated=True)
                rows["B_fresh"] = verify(client, fresh, stream, bundle, queries)
                assert rows["B_fresh"]["ok"]
                assert client.call("commit_workspace", scope(fresh))["snapshot_id"]
                rows["B_fresh"]["publication"] = "published"
    finally:
        shutdown_suite_daemons()
    for name in ("A_cold", "A_exact_repeat"):
        call_row(rows[name], provider_ids["A"]["body"])
    for name in ("B_rebound", "B_exact_repeat", "B_unselected_edit", "B_fresh"):
        call_row(rows[name], provider_ids["B"]["body"])

    exact_responses = {}
    for path in sorted(bundle):
        replies = run([args.z3, path], text=True).splitlines()
        verdict, = [line for line in replies if line in ("sat", "unsat", "unknown")]
        assert verdict in ("sat", "unsat")
        exact_responses[path.stem] = verdict
    return {"provider": provider_ids, "rows": rows, "solver_replay": exact_responses}


def main():
    """Use existing tools only and emit exact bound sequence evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "z3", "boogie", "queries"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    args.checkout = args.checkout.resolve()
    args.server = args.server.resolve()
    args.z3 = args.z3.resolve()
    args.boogie = args.boogie.resolve()
    args.queries.mkdir(exist_ok=True)
    sources = check_inputs(args)
    sys.path.insert(0, str(args.checkout / TESTS))
    sys.path.insert(0, str(args.checkout / "draft/build/server"))
    from stdlib_io_packages import APPEND_BYTE_BODY
    assert BODIES["A"] == APPEND_BYTE_BODY
    witness = (args.checkout / TESTS / "byte_prefix_target.py").read_text()
    assert BODIES["B"] in witness
    assert BODIES["bad"] == BODIES["A"].replace("= byte;", "= 7u8;")
    with TemporaryDirectory(prefix="llmlang-sequence-pin-") as temporary:
        with patch.dict(os.environ, {"BOOGIE": str(args.boogie)}):
            experiment = replay(args, Path(temporary), args.queries)
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "z3", "boogie")}
    print(json.dumps({"baseline": BASELINE, "source_sha256": sources, "tools": tools,
                      "experiment_inputs_sha256": {name: digest((HERE / name).read_bytes()) for name in
                                                   ("protocol.json", "bodies.json", "capture.sh", "check.py")},
                      "version": run([args.z3, "--version"], text=True).strip(),
                      "experiment": experiment}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

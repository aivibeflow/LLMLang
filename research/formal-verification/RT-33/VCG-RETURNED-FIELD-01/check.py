"""Observe ordinary typed record return generation, fixture controls, and native C results."""

import argparse
import gzip
from hashlib import sha256
from itertools import product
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
BASELINE = PROTOCOL["baseline"]
BODIES = {name: row["canonicalBody"] for name, row in json.loads((HERE / "bodies.json").read_text()).items()}
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TESTS = "draft/build/server/tests"
CAPTURE = "research/formal-verification/RT-33/SEQUENCE-PIN-REUSE-01/capture.sh"
EDITION = "2.5.8.1.1"
PACKAGE = "returned_field"
RECORD = f"{PACKAGE}.Pair"
SIGNATURE = f"(value: U8, stamp: U8) -> Structure<{RECORD}>"
EXACT = "record_result(advanced = value + 1, preserved = stamp)"
REORDERED = "record_result(preserved = stamp, advanced = value + 1)"
OMITTED = "record_result(advanced = value + 1)"
PROFILES = {
    "reference": (BODIES["reference"], EXACT, EXACT),
    "wrong_preserved": (BODIES["wrong_preserved"], EXACT, EXACT),
    "different_public": (BODIES["reference"], EXACT, REORDERED),
    "omitted_field": (BODIES["reference"], OMITTED, OMITTED),
}


def digest(data):
    """Record precise file or transport identity."""
    return sha256(data).hexdigest()


def run(arguments, **kwargs):
    """Bound each subordinate tool and propagate failure."""
    return subprocess.check_output(arguments, timeout=30, **kwargs)


def pins(args):
    """Check the maintained server source and exactly reused fixture paths."""
    paths = (CAPTURE, "draft/src/server/record_result.rs", "draft/src/server/state_solver.rs",
             "draft/src/server/lib.rs", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
             "draft/build/server/mcp_client.py", f"{TESTS}/decimal_target.py")
    observed = {}
    for path in paths:
        named = run(["git", "-C", args.checkout, "show", BASELINE + ":" + path])
        assert named == (args.checkout / path).read_bytes(), path
        observed[path] = digest(named)
    assert not run(["git", "-C", args.checkout, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    assert digest(args.server.read_bytes()) == SERVER_SHA
    return observed


def clause(identifier, predicate):
    """Declare an exact provided or public result mapping."""
    return {"op": "put_contract", "id": identifier, "rules": [{"kind": "ensures", "predicate": predicate}]}


def author(client, body, provided, public):
    """Author one ordinary source package using its normal C export route."""
    from mcp_e2e import apply_request, local

    root = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    public_ref = local("public" if public != provided else "provided")
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_structure", "id": "record", "name": RECORD, "parents": [], "copy_policy": "copyable",
         "fields": [{"name": "advanced", "type": "U16"}, {"name": "preserved", "type": "U8"}]},
        {"op": "bind_structure", "name": RECORD, "structure": local("record"), "expected_structure": None},
        clause("provided", provided),
        {"op": "put_function", "id": "constructor", "signature": SIGNATURE, "canonical_body": body,
         "provided_contract": local("provided")},
        {"op": "put_interface", "id": "entry", "name": f"{PACKAGE}.advance", "public_contract": public_ref},
        {"op": "bind", "interface": local("entry"), "implementation": local("constructor"),
         "expected_implementation": None},
        {"op": "put_export", "interface": local("entry"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_returned_field"}},
    ]
    if public != provided:
        operations.append(clause("public", public))
    return client.call("apply_change_set", apply_request(root["workspace_id"], 0, "fixture", operations))


def graph(client, workspace):
    """Read exact source, signature, interface and result field names from SPG."""
    ids = workspace["identities"]
    inspected = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})
    tables = inspected["tables"]
    function = tables["functions"][ids["constructor"]]
    interface = tables["interfaces"][ids["entry"]]
    signature = tables["function_signatures"][function["functionSignatureHash"]]
    binding, = tables["bindings"].values()
    inputs, returned = signature["functionSignatureContent"].split(" -> ", 1)
    assert inputs == "(value: U8, stamp: U8)"
    assert json.loads(returned) == {"struct_impl_hash": ids["record"]}
    assert binding["interfaceHash"] == ids["entry"] and binding["implHash"] == ids["constructor"]
    assert function["providedContractHash"] == ids["provided"]
    assert interface["publicContractHash"] == ids.get("public", ids["provided"])
    mapped = {row["contractHash"]: row for row in tables["contract_rules"].values()}
    return {"implementation": ids["constructor"], "interface": ids["entry"], "structure": ids["record"],
            "signature": signature["functionSignatureContent"], "body": function["canonicalBody"],
            "provider_rule": mapped[function["providedContractHash"]],
            "public_rule": mapped[interface["publicContractHash"]]}


def capture_since(streams, offsets, queries, z3):
    """Preserve each direct wire request and verify its actual SAT/UNSAT answer again."""
    records = []
    for stream in streams.glob("*.smt2"):
        recent = stream.read_bytes()[offsets.get(stream, 0):]
        for query in recent.split(b"(reset)\n")[1:]:
            if b"(check-sat)" not in query:
                continue
            exact = b"(reset)\n" + query.split(b'(echo "llmlang-response-end")', 1)[0]
            normalized = re.sub(rb"(?m)^\(set-option :timeout [0-9]+\)$",
                                b"(set-option :timeout OBSERVED)", exact)
            path = queries / (digest(exact) + ".smt2")
            path.write_bytes(exact)
            result = run([z3, path], text=True).splitlines()
            assert result == ["sat"] or result == ["unsat"], result
            records.append({"sha256": path.stem, "normalized_sha256": digest(normalized), "verdict": result[0]})
    return sorted(records, key=lambda row: (row["normalized_sha256"], row["sha256"]))


def verify(client, workspace, streams, args):
    """Collect ordinary state roles and exact persisted scope."""
    from mcp_e2e import read_object, scope

    request = scope(workspace)
    offsets = {path: path.stat().st_size for path in streams.glob("*.smt2")}
    checked = client.call("verify_workspace", request)
    report = checked["report"]["report"]
    uri = f"llmlang://workspace/{request['workspace_id']}/object"
    runs = []
    for run_id in checked.get("run_ids", []):
        run_row = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{run_row['obligation_hash']}")["row"]
        runs.append({"status": run_row["status"], "subject": obligation})
    return {"status": report["status"], "ok": checked["report"]["ok"],
            "record_result_checks": report.get("record_result_checks", []),
            "unsupported": report.get("unsupported", []),
            "runs": sorted(runs, key=lambda row: row["subject"]["obligation_hash"]),
            "wire": capture_since(streams, offsets, args.queries, args.z3),
            "direct_checks": checked["cache_stats"]["direct_z3_checks_started"]}


def native(client, published, args, scratch):
    """Run a fresh ordinary C consumer over the complete 16-bit input product."""
    imported = client.call("import_package", {"path": published["package_path"]})
    assert imported["snapshot_id"] == published["snapshot_id"]
    response = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                           "artifact_kind": "c_shared", "optimize": True})
    assert response["verification_status"] == "unchecked"
    artifact = Path(response["artifact"])
    header = Path(response["header"])
    assert artifact.stat().st_size < 5 * 1024 * 1024
    probe = scratch / "observe"
    flags = ["-std=gnu17", "-Wall", "-Wextra", "-Werror", "-O2", "-include"]
    run([args.cc, *flags, header, HERE / "observe.c", artifact, "-o", probe])
    actual = run([probe])
    expected = b"".join((value + 1).to_bytes(2, "little") + bytes((stamp,))
                        for value, stamp in product(range(256), repeat=2))
    assert actual == expected
    encoded = gzip.compress(actual, mtime=0)
    (args.queries / "native-return.bin.gz").write_bytes(encoded)
    result = {"elf": {"sha256": digest(artifact.read_bytes()), "bytes": artifact.stat().st_size},
              "header": header.read_text(), "output_sha256": digest(actual),
              "observations": len(actual) // 3, "output_bytes": len(actual),
              "compressed_output_sha256": digest(encoded),
              "verification_status": response["verification_status"]}
    artifact.unlink()
    header.unlink()
    return result


def replay(args, scratch):
    """Run positive and ordinary negative cases without changing any gates or tool behavior."""
    from mcp_e2e import scope, server, shutdown_suite_daemons

    rows = {}
    try:
        for label, profile in PROFILES.items():
            streams = scratch / (label + "-streams")
            streams.mkdir()
            environments = {"Z3": str(args.checkout / CAPTURE), "LLMLANG_SEQUENCE_REAL_Z3": str(args.z3),
                            "LLMLANG_SEQUENCE_STREAMS": str(streams),
                            "BOOGIE": str(args.boogie), "RUSTC": str(args.rustc)}
            with patch.dict(os.environ, environments):
                with server(args.server, scratch / label) as client:
                    workspace = author(client, *profile)
                    exact = graph(client, workspace)
                    compiled_body = profile[0].replace("record::returned_field::Pair", "Record_" + exact["structure"])
                    assert re.sub(r"\s+", "", exact["body"]) == re.sub(r"\s+", "", compiled_body)
                    assert [exact[k]["predicate"]["expression"] for k in ("provider_rule", "public_rule")] == list(profile[1:])
                    if label == "omitted_field":
                        refused = client.call("verify_workspace", scope(workspace), succeeds=False)
                        assert "record_result must specify every field" in refused["message"], refused
                        failure = client.call("commit_workspace", scope(workspace), succeeds=False)
                        assert "record_result must specify every field" in failure["message"], failure
                        rows[label] = {"graph": exact, "admission": failure["code"], "validation": failure}
                    else:
                        observed = verify(client, workspace, streams, args)
                        acceptance = label == "reference"
                        assert observed["ok"] is acceptance, (label, observed)
                        committed = client.call("commit_workspace", scope(workspace), succeeds=acceptance)
                        if acceptance:
                            assert committed["snapshot_id"]
                            output = native(client, committed, args, scratch)
                            rows[label] = {"graph": exact, "verification": observed, "admission": "published",
                                           "native": output}
                        else:
                            assert committed["code"] == "VerificationFailed"
                            rows[label] = {"graph": exact, "verification": observed, "admission": committed["code"]}
    finally:
        shutdown_suite_daemons()
    return rows


def main():
    """Capture exact production output files and raw independent observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for entry in ("checkout", "server", "z3", "boogie", "rustc", "queries"):
        parser.add_argument(entry, type=lambda value: Path(value).resolve())
    parser.add_argument("--cc", default="cc")
    args = parser.parse_args()
    args.queries.mkdir(exist_ok=True)
    sources = pins(args)
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    with TemporaryDirectory(prefix="llmlang-returned-field-") as temporary:
        rows = replay(args, Path(temporary))
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "z3", "boogie", "rustc")}
    print(json.dumps({"source_pins": sources, "baseline": BASELINE, "tools": tools, "rows": rows,
                      "tool_versions": {"python": sys.version.split()[0],
                                        "z3": run([args.z3, "--version"], text=True).strip(),
                                        "cc": run([args.cc, "--version"], text=True).splitlines()[0],
                                        "rustc": run([args.rustc, "--version"], text=True).strip()},
                      "input_sha256": {name: digest((HERE / name).read_bytes()) for name in
                                       ("bodies.json", "protocol.json", "check.py", "observe.c")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

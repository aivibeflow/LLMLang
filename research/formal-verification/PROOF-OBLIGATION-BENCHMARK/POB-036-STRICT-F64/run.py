"""Check the exact seven-word POB-036 binary64 contract and native route."""

import argparse
import ctypes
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
BASELINE = PROTOCOL["baseline"]
DOMAIN = {label: int(word, 16) for label, word in PROTOCOL["domain"]}
BODIES = {name: record["canonicalBody"] for name, record in json.loads((HERE / "bodies.json").read_text()).items()}
CAPTURE = "research/formal-verification/RT-33/SEQUENCE-PIN-REUSE-01/capture.sh"
TESTS = "draft/build/server/tests"
BENCHMARK = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"


def run(command, **kwargs):
    """Run one bounded executable with checked completion."""
    return subprocess.check_output(command, timeout=25, **kwargs)


def digest(data):
    """Identify exact checked inputs and outputs."""
    return sha256(data).hexdigest()


def source_pins(args):
    """Match existing server source and relevant fixture artifacts to the pinned revision."""
    paths = (CAPTURE, PROTOCOL["benchmark"], BENCHMARK + "/composed_oracles.py",
             "draft/src/server/floating_native.rs", "draft/src/server/floating_terms.rs",
             "draft/src/server/verification_runs.rs", f"{TESTS}/mcp_e2e.py",
             f"{TESTS}/mcp_test_daemon.py", "draft/build/server/mcp_client.py")
    inputs = {}
    for path in paths:
        data = run(["git", "-C", args.checkout, "show", BASELINE + ":" + path])
        assert data == (args.checkout / path).read_bytes()
        inputs[path] = digest(data)
    assert not run(["git", "-C", args.checkout, "diff", "--name-only", SERVER, BASELINE, "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    assert digest(args.server.read_bytes()) == SERVER_SHA
    return inputs


def rules(native, full):
    """Express the exact finite domain and the two separately identifiable observations."""
    input_bits = "word" if native else "bits(value)"
    result_bits = "result" if native else "bits(result)"
    input_value = "f64_from_bits(word)" if native else "value"
    result_value = "f64_from_bits(result)" if native else "result"
    domain = " or ".join(f"({input_bits} == {word:#018x})" for word in DOMAIN.values())
    class_equal = (f"((is_nan({input_value}) and is_nan({result_value})) or "
                   f"(not is_nan({input_value}) and not is_nan({result_value})))")
    infinity_equal = (f"(({input_bits} != {DOMAIN['+inf']:#018x} and "
                      f"{input_bits} != {DOMAIN['-inf']:#018x}) or {result_bits} == {input_bits})")
    conditions = [{"kind": "requires", "predicate": domain},
                  {"kind": "ensures", "predicate": class_equal + " and " + infinity_equal}]
    if full:
        conditions.append({"kind": "ensures", "predicate": f"is_nan({input_value}) or {result_bits} == {input_bits}"})
    return conditions


def operation(name, body, full, *, native):
    """Create one stock function/interface pair with exact equal provided and public contracts."""
    from mcp_e2e import local

    contract_id = name + "_contract"
    interface_id = name + "_api"
    scope = {} if native else {"arch": "x86_64"}
    return [
        {"op": "put_contract", "id": contract_id, "rules": rules(native, full)},
        {"op": "put_function", "id": name, "signature": "(word: U64) -> U64" if native else "(value: F64) -> F64",
         "canonical_body": BODIES[body], "provided_contract": local(contract_id), **scope},
        {"op": "put_interface", "id": interface_id, "name": "pob036." + name,
         "public_contract": local(contract_id)},
        {"op": "bind", "interface": local(interface_id), "implementation": local(name),
         "expected_implementation": None, **scope},
        *([{"op": "put_export", "interface": local(interface_id),
            "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob036_" + name}}] if native else []),
    ]


def author(client, name, specifications, *, native=False):
    """Author typed experiment subjects in an isolated ordinary workspace."""
    from mcp_e2e import apply_request

    root = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for identifier, body, full in specifications:
        for item in operation(identifier, body, full, native=native):
            if item["op"] == "put_interface":
                item["name"] = name + "." + identifier
            operations.append(item)
    return client.call("apply_change_set", apply_request(root["workspace_id"], 0, "subject", operations))


def read_graph(client, workspace, specification, native):
    """Retain exact source, provided/rule and public binding identity."""
    identifier, body, full = specification
    ids = workspace["identities"]
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    function = tables["functions"][ids[identifier]]
    interface = tables["interfaces"][ids[identifier + "_api"]]
    contract = ids[identifier + "_contract"]
    assert function["canonicalBody"] == BODIES[body]
    assert function["providedContractHash"] == interface["publicContractHash"] == contract
    rules_found = [row for row in tables["contract_rules"].values() if row["contractHash"] == contract]
    assert sorted((row["kind"], row["predicate"]["expression"]) for row in rules_found) == sorted(
        (row["kind"], row["predicate"]) for row in rules(native, full))
    binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == ids[identifier + "_api"]]
    assert binding["implHash"] == ids[identifier]
    return {"implementation": ids[identifier], "interface": ids[identifier + "_api"],
            "contract": contract, "body": function["canonicalBody"], "rules": rules_found}


def transport(streams, offsets, raw, z3):
    """Capture actual solver requests and re-execute their exact inputs independently."""
    queries = []
    for source in streams.glob("*.smt2"):
        current = source.read_bytes()[offsets.get(source, 0):]
        for part in current.split(b"(reset)\n")[1:]:
            if b"(check-sat)" not in part:
                continue
            command = b"(reset)\n" + part.split(b'(echo "llmlang-response-end")', 1)[0]
            exact_digest = digest(command)
            destination = raw / (exact_digest + ".smt2")
            destination.write_bytes(command)
            canonical = re.sub(rb"(?m)^\(set-option :timeout [0-9]+\)$",
                               b"(set-option :timeout OBSERVED)", command)
            verdict = run([z3, destination], text=True).strip()
            assert verdict in ("sat", "unsat", "unknown")
            queries.append({"sha256": exact_digest, "normalized_sha256": digest(canonical), "verdict": verdict})
    return sorted(queries, key=lambda row: (row["normalized_sha256"], row["sha256"]))


def verify(client, workspace, streams, args):
    """Observe exact generated result and saved ordinary proof roles."""
    from mcp_e2e import read_object, scope

    request = scope(workspace)
    offsets = {path: path.stat().st_size for path in streams.glob("*.smt2")}
    checked = client.call("verify_workspace", request)
    summary = checked["report"]["report"]
    prefix = f"llmlang://workspace/{request['workspace_id']}/object"
    histories = []
    for run_id in checked["run_ids"]:
        run_row = read_object(client, f"{prefix}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{prefix}/verification_obligations/{run_row['obligation_hash']}")["row"]
        histories.append({"status": run_row["status"], "obligation": obligation})
    return {"ok": checked["report"]["ok"], "status": summary["status"],
            "floating": summary.get("floating_checks", []),
            "unsupported": summary.get("unsupported", []),
            "runs": sorted(histories, key=lambda row: row["obligation"]["obligation_hash"]),
            "wire": transport(streams, offsets, args.raw, args.z3)}


def native(client, package, specifications):
    """Observe exact input and returned words through the normal C ABI."""
    result = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                           "artifact_kind": "c_shared", "optimize": True})
    assert result["verification_status"] == "unchecked"
    artifact = Path(result["artifact"])
    header = Path(result["header"])
    assert artifact.stat().st_size < 5 * 1024 * 1024
    executable = ctypes.CDLL(str(artifact))
    rows = {}
    for name, _, _ in specifications:
        operation_pointer = getattr(executable, "llmlang_c_pob036_" + name)
        operation_pointer.argtypes = [ctypes.c_uint64]
        operation_pointer.restype = ctypes.c_uint64
        rows[name] = {label: f"{operation_pointer(word):016x}" for label, word in DOMAIN.items()}
    receipt = {"observations": rows, "verification_status": result["verification_status"],
               "artifact": {"bytes": artifact.stat().st_size, "sha256": digest(artifact.read_bytes())},
               "header": header.read_text()}
    artifact.unlink()
    header.unlink()
    return receipt


def replay(args, work):
    """Run full and limited claims while preserving the existing required publication gate."""
    from mcp_e2e import scope, server, shutdown_suite_daemons

    streams = work / "streams"
    streams.mkdir()
    env = {"Z3": str(args.checkout / CAPTURE), "LLMLANG_SEQUENCE_STREAMS": str(streams),
           "LLMLANG_SEQUENCE_REAL_Z3": str(args.z3), "RUSTC": str(args.rustc), "BOOGIE": str(args.boogie)}
    rows = {}
    cases = {"identity_full": ("identity", True), "round_trip_full": ("round_trip", True),
             "arithmetic_full": ("positive_zero_add", True), "arithmetic_o1": ("positive_zero_add", False)}
    try:
        with patch.dict(os.environ, env), server(args.server, work / "catalog") as client:
            for label, (body, full) in cases.items():
                specification = (("operation", body, full),)
                subject = author(client, "pob036_" + label, specification)
                observed = verify(client, subject, streams, args)
                graphs = [read_graph(client, subject, item, False) for item in specification]
                published = client.call("commit_workspace", scope(subject), succeeds=observed["ok"])
                if observed["ok"]:
                    assert published["snapshot_id"]
                else:
                    assert published["code"] == "VerificationFailed"
                rows[label] = {"graph": graphs, "ordinary": observed,
                               "admission": "published" if observed["ok"] else published["code"]}
            bridge = (("identity", "bridge_identity", True),
                      ("round_trip", "bridge_round_trip", True),
                      ("arithmetic", "bridge_positive_zero_add", False))
            subject = author(client, "pob036_native", bridge, native=True)
            observed = verify(client, subject, streams, args)
            graphs = [read_graph(client, subject, item, True) for item in bridge]
            result = client.call("commit_workspace", scope(subject), succeeds=observed["ok"])
            rows["native"] = {"graph": graphs, "ordinary": observed,
                              "admission": "published" if observed["ok"] else result["code"]}
            if observed["ok"]:
                rows["native"]["output"] = native(client, result, bridge)
    finally:
        shutdown_suite_daemons()
    return rows


def main():
    """Keep all exact solver and C results under the preregistered finite POB scope."""
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("checkout", "server", "z3", "boogie", "rustc", "raw"):
        parser.add_argument(field, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    args.raw.mkdir(exist_ok=True)
    pins = source_pins(args)
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    with TemporaryDirectory(prefix="llmlang-pob036-") as scratch:
        results = replay(args, Path(scratch))
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "z3", "boogie", "rustc")}
    print(json.dumps({"baseline": BASELINE, "source_pins": pins, "tools": tools,
                      "tool_versions": {"python": sys.version.split()[0], "rustc": run([args.rustc, "--version"], text=True).strip(),
                                        "z3": run([args.z3, "--version"], text=True).strip()},
                      "domain": PROTOCOL["domain"], "rows": results,
                      "input_sha256": {name: digest((HERE / name).read_bytes()) for name in
                                       ("protocol.json", "bodies.json", "run.py")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

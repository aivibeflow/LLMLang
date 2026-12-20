"""Check a complete deterministic roster under an explicit rational measure."""

import argparse
import ctypes
from fractions import Fraction
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["baseline"]
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_HASH = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
SUITE = "draft/build/server/tests"
CASE = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases/POB-019.json"


def digest(path):
    """Identify an observed file."""
    return sha256(path.read_bytes()).hexdigest()


def author(client, profile, table, bodies):
    """Publish candidate expressions under exact mapping and composition claims."""
    from mcp_e2e import apply_request, local

    ws = client.call("create_package", {"name": "pob019_" + profile, "language_version": "2.5.8.1.1"})
    terms = [f"(n == {n} and result == {result})" for n, result in enumerate(table)]
    first = client.call("apply_change_set", apply_request(ws["workspace_id"], 0, "map", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "table", "rules": [
            {"kind": "requires", "predicate": "0 <= n <= 3"},
            {"kind": "ensures", "predicate": " or ".join(terms)},
        ]},
        {"op": "put_function", "id": "mapper", "signature": "(n: I64) -> I64",
         "canonical_body": bodies[profile], "provided_contract": local("table")},
    ]))
    ids = first["identities"]
    tally = bodies["tally"].replace("@MAPPER@", ids["mapper"]).replace("@REQUIRED@", ids["table"])
    operations = [
        {"op": "put_contract", "id": "half_mass", "rules": [{"kind": "ensures", "predicate": "result == 2"}]},
        {"op": "put_function", "id": "tally", "signature": "() -> I64",
         "canonical_body": tally, "provided_contract": local("half_mass")},
    ]
    for name, call, claim in (("mapper", ids["mapper"], ids["table"]),
                              ("tally", local("tally"), local("half_mass"))):
        interface = local(name + "_api")
        operations.extend([
            {"op": "put_interface", "id": name + "_api", "name": name, "public_contract": claim},
            {"op": "bind", "interface": interface, "implementation": call, "expected_implementation": None},
            {"op": "put_export", "interface": interface,
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob019_" + name}},
        ])
    final = client.call("apply_change_set", apply_request(ws["workspace_id"], first["revision"], "tally", operations))
    return final, ids | final["identities"], tally


def observe(client, snapshot, table):
    """Compare the actual native C exports to ordered mapping data and exact count."""
    output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                         "artifact_kind": "c_shared", "optimize": True})
    artifact = Path(output["artifact"])
    lib = ctypes.CDLL(str(artifact))
    mapping = lib.llmlang_c_pob019_mapper
    mapping.argtypes, mapping.restype = (ctypes.c_int64,), ctypes.c_int64
    tally = lib.llmlang_c_pob019_tally
    tally.argtypes, tally.restype = (), ctypes.c_int64
    actual = [mapping(n) for n in range(4)]
    count = tally()
    assert actual == table and count == sum(table)
    observed = {"mapping": actual, "count": count, "digest": digest(artifact),
                "bytes": artifact.stat().st_size, "artifact_status": output["verification_status"]}
    artifact.unlink()
    return observed


def replay(client, profile, table, bodies, scratch, captures):
    """Check exact call rosters, body decision and independent rational mass."""
    from mcp_e2e import scope

    workspace, ids, tally = author(client, profile, table, bodies)
    verdict = client.call("verify_workspace", scope(workspace))["report"]
    report = verdict["report"]
    rows = {report["identities"][item["function"]]["implementation_hash"]: item for item in report["checks"]}
    assert rows[ids["mapper"]]["body"] == "verified"
    balanced = profile != "biased"
    assert verdict["ok"] is balanced
    assert rows[ids["tally"]]["refinement"] == "verified"
    assert rows[ids["tally"]]["body"] == ("verified" if balanced else "error")
    submitted = scratch / (report["boogie_source_sha256"] + ".bpl")
    assert digest(submitted) == report["boogie_source_sha256"]
    wire = submitted.read_text()
    caller = wire.split("procedure " + rows[ids["tally"]]["body_procedure"] + "(", 1)[1].split("\n}", 1)[0]
    for n in range(4):
        assert f'call("{ids["mapper"]}", "{ids["table"]}", {n})' in tally
        assert any(line.lstrip().startswith("call ") and f"({n});" in line
                   for line in caller.splitlines()), (profile, n)
    (captures / (profile + ".bpl")).write_text(wire)
    committed = client.call("commit_workspace", scope(workspace), succeeds=balanced)
    address = {"snapshot_id": committed["snapshot_id"]} if balanced else {"workspace_id": workspace["workspace_id"]}
    graph = client.call("inspect_spg", address)
    assert graph["tables"]["functions"][ids["mapper"]]["canonicalBody"] == bodies[profile]
    assert graph["tables"]["functions"][ids["tally"]]["canonicalBody"] == tally
    edges = [(row["callee"], row["required_contract_hash"])
             for row in graph["call_graph"]["edges"] if row["caller"] == ids["tally"]]
    assert edges and set(edges) == {(ids["mapper"], ids["table"])}
    weights = [Fraction(*item) for item in PROTOCOL["cohort"]["weights"]]
    mass = {str(b): str(sum(w for n,w in zip(table, weights, strict=True) if n == b)) for b in (0,1)}
    assert (mass == {"0": "1/2", "1": "1/2"}) is balanced
    result = {"subjects": ids, "stored_edge_count": len(edges), "exact_occurrence_count": 4,
              "body_checks": rows, "wire_sha256": digest(submitted), "mass": mass}
    if balanced:
        result["native"] = observe(client, committed["snapshot_id"], table)
    else:
        assert committed["code"] == "VerificationFailed"
        failure = rows[ids["tally"]]["body_counterexamples"]
        assert any(row["status"] == "confirmed-source" and
                   row["observed_outcome"] == {"error": None, "value": 1} for row in failure)
        result["ordinary_commit"] = committed["code"]
    return result


def main():
    """Pin the prepared tools and evidence collection before ordinary authoring."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "capture"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    assert digest(args.server) == SERVER_HASH
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, PIN,
                                        "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    sources = {}
    for path in (CASE, CAPTURE, f"{SUITE}/mcp_e2e.py", f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        raw = subprocess.check_output(["git", "-C", root, "show", PIN + ":" + path])
        assert raw == (root / path).read_bytes()
        sources[path] = sha256(raw).hexdigest()
    bodies = {k: v["canonicalBody"] for k, v in json.loads((HERE / "bodies.json").read_text()).items()}
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons
    args.capture.mkdir()
    hashes = {name: digest(Path(os.environ[name])) for name in ("BOOGIE", "Z3")}
    results = {}
    try:
        with TemporaryDirectory(prefix="llmlang-pob019-") as directory:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory}):
                with server(args.server, Path(directory) / "catalog") as client:
                    for profile, table in PROTOCOL["cohort"]["mappings"].items():
                        results[profile] = replay(client, profile, table, bodies, Path(directory), args.capture)
    finally:
        shutdown_suite_daemons()
    nonuniform = [Fraction(1, 8), Fraction(3, 8), Fraction(1, 8), Fraction(3, 8)]
    assert sum(nonuniform) == 1
    low = PROTOCOL["cohort"]["mappings"]["low"]
    changed_mass = sum(w for bit, w in zip(low, nonuniform, strict=True) if bit == 1)
    assert changed_mass == Fraction(3, 4)
    print(json.dumps({"baseline": PIN, "server": SERVER_HASH, "source_hashes": sources, "verifiers": hashes,
                      "protocol": digest(HERE / "protocol.json"), "bodies": digest(HERE / "bodies.json"),
                      "checker": digest(Path(__file__)), "measure_check": {"weights": list(map(str, nonuniform)),
                      "low_output_one": str(changed_mass)}, "results": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

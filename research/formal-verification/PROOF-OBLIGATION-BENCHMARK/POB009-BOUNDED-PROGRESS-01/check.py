"""Compare all exact POB-009 service schedules and ordinary proof obligations."""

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
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["baseline"]
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
CASE = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases/POB-009.json"
SUITE = "draft/build/server/tests"


def digest(path):
    """Identify exactly the bytes read or executed."""
    return sha256(path.read_bytes()).hexdigest()


def oracle(ticks, variant="reference"):
    """Execute three abstract transition steps and serialize the complete trace."""
    waiting = True
    first = 0
    events = []
    for position, enabled in enumerate(ticks, 1):
        service = waiting and enabled and (variant != "ignored" or position == 3)
        if service:
            first = position
            waiting = False
        events.append(bool(service and variant != "status_only"))
    event_mask = sum(int(bit) << index for index, bit in enumerate(events))
    return event_mask * 8 + first * 2 + int(waiting)


def authorize(client, name, body, fair):
    """Install one exact scoped body using the ordinary proof configuration."""
    from mcp_e2e import apply_request, local

    workspace = client.call("create_package", {"name": "pob009_" + name, "language_version": "2.5.8.1.1"})
    rules = [{"kind": "requires", "predicate": f"0 <= {field} <= 1"} for field in "abc"]
    if fair:
        rules.append({"kind": "requires", "predicate": "a == 1 or b == 1"})
    trace = "(a == 1 and result == 10) or (a == 0 and b == 1 and result == 20)"
    if not fair:
        trace += " or (a == 0 and b == 0 and c == 1 and result == 38)"
        trace += " or (a == 0 and b == 0 and c == 0 and result == 1)"
    rules.append({"kind": "ensures", "predicate": trace})
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "author-tick-trace", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "trace", "rules": rules},
        {"op": "put_function", "id": "stepper", "signature": "(a: I64, b: I64, c: I64) -> I64",
         "canonical_body": body, "provided_contract": local("trace")},
        {"op": "put_interface", "id": "api", "name": "tick_trace", "public_contract": local("trace")},
        {"op": "bind", "interface": local("api"), "implementation": local("stepper"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob009_trace"}},
    ]))


def observe(client, snapshot, cases, optimize):
    """Compare actual native output with the complete independent tick traces."""
    built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                        "artifact_kind": "c_shared", "optimize": optimize})
    path = Path(built["artifact"])
    lib = ctypes.CDLL(str(path))
    fn = lib.llmlang_c_pob009_trace
    fn.argtypes, fn.restype = (ctypes.c_int64,) * 3, ctypes.c_int64
    actual = [[*case, fn(*case)] for case in cases]
    assert actual == [[*case, oracle(case)] for case in cases]
    record = {"sha256": digest(path), "artifact_bytes": path.stat().st_size,
              "artifact_status": built["verification_status"], "results": actual}
    path.unlink()
    return record


def replay(client, bodies, scratch, captures):
    """Retain actual proof routes, native observations and independent controls."""
    from mcp_e2e import scope

    cases = list(product((0, 1), repeat=3))
    admitted = [case for case in cases if any(case[:2])]
    assert len(admitted) == 6
    result = {}
    for profile, variant, fair in (("total", "reference", False), ("fair", "reference", True),
                                   ("ignored", "ignored", True), ("status_only", "status_only", True)):
        ws = authorize(client, profile, bodies[variant], fair)
        verified = client.call("verify_workspace", scope(ws))["report"]
        report = verified["report"]
        row, = report["checks"]
        accepted = variant == "reference"
        assert verified["ok"] is accepted and row["refinement"] == "verified"
        assert row["body"] == ("verified" if accepted else "error")
        emitted = scratch / (report["boogie_source_sha256"] + ".bpl")
        wire = emitted.read_text()
        assert digest(emitted) == report["boogie_source_sha256"]
        body = wire.split("procedure " + row["body_procedure"] + "(", 1)[1].split("\n}", 1)[0]
        for ordinal in range(3):
            assert f"(0 <= arg_{ordinal}) && (arg_{ordinal} <= 1)" in body
        assert ("((arg_0 == 1) || (arg_1 == 1))" in body) == fair
        assert all(f"result_value == {n}" in body for n in (10, 20))
        (captures / (profile + ".bpl")).write_text(wire)
        committed = client.call("commit_workspace", scope(ws), succeeds=accepted)
        address = {"snapshot_id": committed["snapshot_id"]} if accepted else {"workspace_id": ws["workspace_id"]}
        tables = client.call("inspect_spg", address)["tables"]
        ids = ws["identities"]
        assert tables["functions"][ids["stepper"]]["canonicalBody"] == bodies[variant]
        assert tables["functions"][ids["stepper"]]["providedContractHash"] == ids["trace"]
        assert tables["interfaces"][ids["api"]]["publicContractHash"] == ids["trace"]
        one = {"subjects": ids, "proof": row, "wire_sha256": digest(emitted)}
        if accepted:
            active_cases = admitted if fair else cases
            one["native"] = {mode: observe(client, committed["snapshot_id"], active_cases, optimize)
                             for mode,optimize in (("O0",False),("O3",True))}
        else:
            assert committed["code"] == "VerificationFailed"
            failing = [case for case in admitted if oracle(case, variant) != oracle(case)]
            assert failing == admitted
            witnesses = [w for w in row["body_counterexamples"] if w["status"] == "confirmed-source"]
            assert witnesses
            for witness in witnesses:
                case = tuple(witness["arguments"][name] for name in "abc")
                assert case in failing and witness["observed_outcome"]["value"] == oracle(case, variant)
            one["published"] = committed["code"]
            one["oracle_disagreements"] = [[*case, oracle(case), oracle(case, variant)] for case in failing]
        result[profile] = one
    return result


def main():
    """Pin the server and input sources and retain exact replay observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "captures"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    assert digest(args.server) == SERVER
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, PIN, "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    sources = {}
    for path in (CASE, CAPTURE, f"{SUITE}/mcp_e2e.py", f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        raw = subprocess.check_output(["git", "-C", root, "show", PIN + ":" + path])
        assert raw == (root / path).read_bytes()
        sources[path] = sha256(raw).hexdigest()
    bodies = {key: row["canonicalBody"] for key, row in json.loads((HERE / "bodies.json").read_text()).items()}
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons
    args.captures.mkdir()
    try:
        with TemporaryDirectory(prefix="llmlang-pob009-") as directory:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory}):
                with server(args.server, Path(directory) / "catalog") as client:
                    records = replay(client, bodies, Path(directory), args.captures)
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"baseline": PIN, "server": SERVER, "sources": sources,
                      "verifiers": {n: digest(Path(os.environ[n])) for n in ("BOOGIE", "Z3")},
                      "protocol": digest(HERE / "protocol.json"), "bodies": digest(HERE / "bodies.json"),
                      "checker": digest(Path(__file__)), "results": records}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

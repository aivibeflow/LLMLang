"""Run a matched ordinary state-composition and legacy Boogie benchmark."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shlex
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

PROTOCOL = Path(__file__).with_name("protocol.json")
POLARITY = {True: "VERIFIED", False: "REJECTED"}
BOUND = 2**63


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def timed(call, *args):
    start = time.perf_counter_ns()
    value = call(*args)
    return value, time.perf_counter_ns() - start


def fixture(invariant, local, relation, comparison, mode):
    package = f"phase_{relation}_{comparison}_{mode}"
    parents = [{"name": "part", "struct_impl_hash": local("base")}] if relation == "parent" else []
    fields = [] if parents else [{"name": "part", "type": {"struct_impl_hash": local("base")}}]
    return package, [
        {"op": "set_version", "version": "1", "expected_version": None},
        invariant("base_rules", ["amount"], "ge"),
        invariant("outer_rules", ["part", "amount"], comparison, mode),
        {"op": "put_structure", "id": "base", "name": package + ".Base",
         "copy_policy": "copyable", "parents": [], "fields": [{"name": "amount", "type": "I64"}],
         "contract_hash": local("base_rules")},
        {"op": "put_structure", "id": "outer", "name": package + ".Outer",
         "copy_policy": "copyable", "parents": parents, "fields": fields,
         "contract_hash": local("outer_rules")},
    ]


def legacy_derive(operations):
    _, base, outer, base_structure, enclosing = operations
    assert base_structure["fields"] == [{"name": "amount", "type": "I64"}]
    edge, = enclosing["parents"] or enclosing["fields"]
    assert edge["name"] == "part"
    translated = []
    for rule, path in [(base, ["amount"]), (outer, ["part", "amount"])]:
        predicate = rule["rules"][0]["predicate"]
        assert predicate["left"]["path"] == path and predicate["right"]["value"] == 0
        translated.append(predicate["operator"])
    return translated


def legacy_encode(comparisons):
    operator = {"ge": ">=", "lt": "<"}
    requirements = "".join(f"  requires amount {operator[key]} 0;\n" for key in comparisons)
    return (f"procedure consistency(amount: int)\n"
            f"  requires -{BOUND} <= amount && amount < {BOUND};\n"
            f"{requirements}  ensures false;\n{{\n}}\n")


def run_legacy(work, args, timer, operations):
    derived, derive_ns = timed(legacy_derive, operations)
    file = work / "match.bpl"
    source, encode_ns = timed(legacy_encode, derived)
    file.write_text(source)
    trials = []
    for _ in range(2):
        metric = work / "legacy.metric"
        cmd = [timer, metric, args.boogie, "/proc:consistency", "/proverOpt:SOLVER=z3",
               f"/proverOpt:PROVER_PATH={args.z3}", file.name]
        reply = subprocess.run(cmd, cwd=work, text=True, capture_output=True, timeout=20)
        ns, rss_kib = map(int, metric.read_text().split())
        trials.append({"command_ns": ns, "peak_wait4_kib": rss_kib, "exit": reply.returncode,
                       "stdout": reply.stdout, "stderr": reply.stderr})
    return {"derive_ns": derive_ns, "encode_ns": encode_ns, "bytes": file.stat().st_size,
            "source": source, "trials": trials}


def hwm(pid):
    status = Path(f"/proc/{pid}/status").read_text()
    return int(re.search(r"^VmHWM:\s+(\d+) kB$", status, re.M)[1])


def receipts(client, authored, timing, pid):
    from mcp_e2e import scope
    results = []
    for label in ("cold", "repeat"):
        before = timing.stat().st_size
        start = time.monotonic_ns()
        result = client.call("verify_workspace", scope(authored))
        elapsed = time.monotonic_ns() - start
        events = [json.loads(line) for line in timing.read_bytes()[before:].splitlines()]
        phases = [{"category": event["category"], "step": event["step"],
                   "offset_ns": event["start_ns"] - start, "elapsed_ns": event["elapsed_ns"],
                   "status": event["status"]} for event in events]
        report = result["report"]["report"]
        results.append({"mode": label, "mcp_ns": elapsed, "daemon_lifetime_peak_kib": hwm(pid),
                        "phases": phases, "rows": report["state_composition_checks"],
                        "compatibility": report["state_compatibility_checks"],
                        "reused_state_checks": report["reused_state_checks"], "failures": result["failures"]})
    return results


def native(args, work, name, operations, wire=False):
    from mcp_e2e import SUITE_DAEMONS, apply_request, server, stop_suite_daemon
    state = work / ("wire-state" if wire else "state")
    journal = work / "timing.jsonl"
    journal.touch()
    env = {"Z3": str(args.z3), "LLMLANG_TIMING_JOURNAL": str(journal)}
    trace = work / "stream.smt2"
    if wire:
        launcher = work / "trace-z3"
        launcher.write_text("#!/bin/sh\n"
                            f"tee {shlex.quote(str(trace))} | "
                            f"{shlex.quote(str(args.z3))} \"$@\"\n")
        launcher.chmod(0o755)
        env["Z3"] = str(launcher)
    try:
        with patch.dict(os.environ, env), server(args.server, state) as client:
            workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
            authored = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], workspace["revision"], "compose-structure", operations))
            pid = SUITE_DAEMONS[str(state.resolve())]["pid"]
            trials = receipts(client, authored, journal, pid)
    finally:
        stop_suite_daemon(state)
    if not wire:
        return authored["identities"], trials
    # Keep the exact selected transport block. Exclude only the separator preceding reset.
    blocks = re.findall(
        r'\(reset\)\n(?:(?!\(reset\)).)*?\(check-sat\)\n\(echo "llmlang-response-end"\)\n',
        trace.read_text(), re.S)
    return {"requests": [block for block in blocks
                         if ":named rule_0" in block and ":named rule_1" in block],
            "diagnostic_rows": trials[0]["rows"]}


def oracle(comparison):
    values = [-BOUND, -1, 0, 1, BOUND - 1]
    return [a for a in values if a >= 0 and (a >= 0 if comparison == "ge" else a < 0)]


def check_case(row):
    relation, comparison, mode = row["fixture"]
    assert any(structure["parents"] for structure in row["operations"][-1:]) == (relation == "parent")
    expected = None if mode == "runtime" else bool(oracle(comparison))
    identities = row["identities"]
    first, repeat = row["native"]
    assert first["reused_state_checks"] == 0
    assert repeat["reused_state_checks"] == (1 if expected is None else 2 + int(expected))
    assert first["rows"] == repeat["rows"] == row["wire"]["diagnostic_rows"]
    assert len(row["wire"]["requests"]) == (0 if expected is None else 1 + int(not expected))
    assert len(first["failures"]) == int(expected is False)
    expected_calls = (1, 0) if expected is None else (3, int(not expected))
    for phase, trial, solver_calls in zip(("cold", "repeat"), row["native"], expected_calls):
        assert trial["mode"] == phase and trial["mcp_ns"] > 0 and trial["daemon_lifetime_peak_kib"] > 0
        generation = [e for e in trial["phases"] if e["step"] == "state composition obligations"]
        solving = [e for e in trial["phases"] if e["category"] == "solver" and e["step"] == "Z3"]
        assert len(generation) == int(phase == "cold")
        assert len(solving) == solver_calls
        for e in generation + solving:
            assert 0 <= e["offset_ns"] < e["offset_ns"] + e["elapsed_ns"] <= trial["mcp_ns"]
            assert e["status"] == "passed"
    if expected is None:
        assert not first["rows"] and row["legacy"] is None
        assert {r["status"] for r in first["compatibility"]} == {"VERIFIED", "DEFERRED"}
        return
    check, = first["rows"]
    assert check["status"] == POLARITY[expected] and check["struct_impl_hash"] == identities["outer"]
    origins = {(tuple(rule["component_path"]), rule["struct_impl_hash"], rule["contract_hash"])
               for rule in check["rules"]}
    assert origins == {(("part",), identities["base"], identities["base_rules"]),
                       ((), identities["outer"], identities["outer_rules"])}
    if expected:
        value = check["witness"]["part"]["amount"]
        assert 0 <= value < BOUND
    else:
        assert check["conflicts"] == check["rules"]
        assert first["failures"][0]["kind"] == "incompatible-structure-invariants"
        assert first["failures"][0]["evidence"] == check
    for request in row["wire"]["requests"]:
        wanted = ">=" if comparison == "ge" else "<"
        lines = request.splitlines()
        assert any("(declare-const field_0 Int)" in line for line in lines)
        assert f"(assert (! ({wanted} field_0 0) :named rule_0))" in lines
        assert "(assert (! (>= field_0 0) :named rule_1))" in lines
        assert f"(assert (<= field_0 {BOUND - 1}))" in lines
        assert f"(assert (>= field_0 (- {BOUND})))" in lines
    for trial in row["legacy"]["trials"]:
        summary = re.search(r"finished with (\d+) verified, (\d+) errors?", trial["stdout"])
        assert trial["exit"] == 0 and not trial["stderr"] and summary, trial
        assert tuple(map(int, summary.groups())) == ((0, 1) if expected else (1, 0)), trial
        if expected:
            assert "postcondition" in trial["stdout"].lower(), trial


def run(args):
    from state_composition_target import invariant
    from mcp_e2e import local
    protocol = json.loads(PROTOCOL.read_text())
    outputs = []
    files = {"server": args.server, "z3": args.z3, "boogie": args.boogie,
             "composition_fixture": args.root / "draft/build/server/tests/state_composition_target.py",
             "measure_c": args.root / "research/formal-verification/RT-33/PROOF-CACHE-BENCHMARK-01/measure.c"}
    with tempfile.TemporaryDirectory(prefix="vcg-compose-") as temp:
        work = Path(temp)
        timer = work / "measure"
        subprocess.run(["cc", "-O2", files["measure_c"], "-o", timer], check=True)
        for index, (relation, comparison, mode) in enumerate(protocol["fixtures"]):
            case_work = work / str(index)
            case_work.mkdir()
            name, operations = fixture(invariant, local, relation, comparison, mode)
            identities, measures = native(args, case_work, name, operations)
            legacy = None if mode == "runtime" else run_legacy(case_work, args, timer, operations)
            wire = native(args, case_work, name, operations, wire=True)
            row = {"fixture": [relation, comparison, mode], "operations": operations, "identities": identities,
                   "native": measures, "legacy": legacy, "wire": wire}
            _, check_ns = timed(check_case, row)
            outputs.append({**row, "independent_receipt_check_ns": check_ns})
    return {"protocol_sha256": digest(PROTOCOL), "python": platform.python_version(), "os": platform.system(),
            "machine": platform.machine(), "kernel": platform.release(), "seed": os.environ.get("PYTHONHASHSEED"),
            "digests": {key: digest(path) for key, path in files.items()}, "cases": outputs}


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("root", type=Path)
    cli.add_argument("server", type=Path)
    cli.add_argument("z3", type=Path)
    cli.add_argument("boogie", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    for key in ("root", "server", "z3", "boogie"):
        setattr(args, key, getattr(args, key).resolve())
    for directory in ("draft/build/server", "draft/build/server/tests"):
        sys.path.insert(0, str(args.root / directory))
    args.output.write_text(json.dumps(run(args), sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()

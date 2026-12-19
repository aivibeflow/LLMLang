"""Qualify a bounded process result policy for the existing direct scalar SMT route."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from os import environ, killpg
from pathlib import Path
import platform
import re
import runpy
import signal
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
DIRECT = HERE.parent / "NATIVE-VCG-DIRECT-SMT-01"
PIN = "ae4a96e359f5bd083ecd27bd40f8fa6b08fbcabb"
ENV = environ | {"LC_ALL": "C"}
WALL_SECONDS = 10
CONTROL_SECONDS = 0.5


def sha(raw):
    """Identify the complete query or artifact bytes."""
    return sha256(raw).hexdigest()


def run_worker(command, wire, timeout):
    """Enforce a wall deadline and preserve only a reaped worker's outcome."""
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          start_new_session=True, env=ENV) as worker:
        try:
            stdout, stderr = worker.communicate(wire.encode(), timeout=timeout)
        except subprocess.TimeoutExpired:
            # This is a newly created, dedicated process group, independent of other queries.
            try:
                killpg(worker.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            stdout, stderr = worker.communicate(timeout=5)
            return "wall-timeout", worker.returncode, stdout, stderr
    if worker.returncode < 0:
        return "worker-signal", worker.returncode, stdout, stderr
    if worker.returncode or stderr:
        return "worker-error", worker.returncode, stdout, stderr
    return "completed", worker.returncode, stdout, stderr


def policy(outputs, query, adapter, model_requested):
    """Distinguish raw search replies, replayed witnesses, and unreliable transport."""
    process, code, stdout, stderr = outputs
    result = {"status": process, "exit": code, "stdout_hex": stdout.hex(), "stderr_hex": stderr.hex()}
    if process != "completed":
        return result
    try:
        reply = stdout.decode("ascii").strip()
    except UnicodeError:
        return result | {"status": "protocol-error"}
    if reply == "unknown":
        return result | {"status": "solver-unknown"}
    if reply == "unsat":
        return result | {"status": "solver-only-unsat"}
    if reply == "sat" and not model_requested:
        return result | {"status": "solver-only-sat"}
    if not model_requested:
        return result | {"status": "protocol-error"}
    witness = re.fullmatch(r"sat\s+\(\(n (\d+|\(- \d+\))\)\)", reply)
    if witness is None:
        return result | {"status": "protocol-error"}
    numeral = int(witness[1]) if witness[1].isdigit() else -int(witness[1][3:-1])
    if not (query.lower <= numeral <= query.upper and adapter["evaluate"](query.formula, numeral) is True):
        return result | {"status": "witness-refused"}
    return result | {"status": "witness-replayed", "n": numeral}


def decode_term(value, term):
    """Restore the frozen canonical term data before the existing type check."""
    assert set(value) == {"op", "sort", "args", "atom"}
    return term(value["op"], value["sort"], tuple(decode_term(arg, term) for arg in value["args"]), value["atom"])


def invocation(label, command, case, adapter, *, model=True, timeout=WALL_SECONDS, prefix=""):
    """Bind an execution result to its frozen typed subject and exact wire."""
    typed = case["typed_query"]
    query = adapter["Query"](**(typed | {"formula": decode_term(typed["formula"], adapter["Term"])}))
    original = adapter["compile_query"](query)
    assert original == case["wire_smt2"] and sha(original.encode()) == case["wire_sha256"]
    wire = prefix + ("(set-option :produce-models true)\n" if model else "") + original
    wire += "(get-value (n))\n" if model else ""
    wire += "(exit)\n"
    result = policy(run_worker(command, wire, timeout), query, adapter, model)
    return label, {"query_name": query.label, "frozen_wire_sha256": case["wire_sha256"],
                   "transport_sha256": sha(wire.encode()), **result}


def control_commands():
    """Use explicit standalone process controls with no use of solver internals."""
    return {
        "deadline": ("import os, signal; print('unsat', flush=True); os.kill(os.getpid(), signal.SIGSTOP)", "wall-timeout"),
        "signal": ("import os, signal; print('unsat', flush=True); os.kill(os.getpid(), signal.SIGKILL)", "worker-signal"),
        "error": ("import sys; print('unsat', flush=True); sys.exit(3)", "worker-error"),
        "extra_status": ("print('sat\\nunsat')", "protocol-error"),
        "missing_model": ("print('sat')", "protocol-error"),
        "wrong_model": ("print('sat\\n((n 1))')", "witness-refused"),
        "exit0_invalid_bytes": ("import sys; sys.stdout.buffer.write(b'\\xff')", "protocol-error"),
    }


def main():
    """Interleave two actual solvers, exercise real process failures and repeat cold queries."""
    cli = argparse.ArgumentParser(description=__doc__)
    for tool in ("z3", "cvc5"):
        cli.add_argument(tool, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    input_path = DIRECT / "evidence.json"
    raw = input_path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{input_path.relative_to(ROOT)}"], cwd=ROOT)
    fixture = json.loads(raw)
    cases = fixture["cases"]
    adapter = runpy.run_path(str(DIRECT / "check.py"))
    sat = cases["changed-guard-cut"]
    unsat = cases["saturating.coverage"]
    status = {}
    requests = [(tool, variant, case) for tool in ("z3", "cvc5") for variant, case in (("sat", sat), ("unsat", unsat))]
    with ThreadPoolExecutor(max_workers=4) as pool:
        scheduled = [
            pool.submit(invocation, f"{tool}-{variant}", adapter["command"](getattr(args, tool), tool),
                        case, adapter, model=variant == "sat")
            for tool, variant, case in requests
        ]
        status.update(future.result() for future in scheduled)
    for tool in ("z3", "cvc5"):
        assert status[f"{tool}-sat"]["status"] == "witness-replayed" and status[f"{tool}-sat"]["n"] == 0
        assert status[f"{tool}-unsat"]["status"] == "solver-only-unsat"
    solver_limits = {}
    for tool, option in (("z3", ":rlimit"), ("cvc5", ":rlimit-per")):
        key, observed = invocation(tool, adapter["command"](getattr(args, tool), tool), cases["missing-overflow"],
                                   adapter, model=False, prefix=f"(set-option {option} 1)\n")
        assert observed["status"] == "solver-unknown" and observed["exit"] == 0
        solver_limits[key] = observed
    controls = {}
    for name, (program, expected) in control_commands().items():
        command = [sys.executable, "-c", program]
        _, outcome = invocation(name, command, sat, adapter, timeout=CONTROL_SECONDS if name == "deadline" else WALL_SECONDS)
        assert outcome["status"] == expected
        if name in ("deadline", "signal"):
            assert outcome["exit"] == -signal.SIGKILL and bytes.fromhex(outcome["stdout_hex"]) == b"unsat\n"
        controls[name] = outcome
    recovered = {}
    for backend, variant, case in requests:
        key, observed = invocation(f"{backend}-{variant}", adapter["command"](getattr(args, backend), backend),
                                   case, adapter, model=variant == "sat")
        assert observed == status[key]
        recovered[key] = observed
    print(json.dumps({
        "source_revision": PIN, "python": platform.python_version(), "os_architecture": platform.machine(),
        "query_source_sha256": sha(raw), "max_parallel_workers": 4, "wall_timeout_seconds": WALL_SECONDS,
        "deadline_control_seconds": CONTROL_SECONDS,
        "tools_sha256": {tool: sha(getattr(args, tool).read_bytes()) for tool in ("z3", "cvc5")},
        "cold": status, "solver_limits": solver_limits, "fault_controls": controls, "recovery": recovered,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

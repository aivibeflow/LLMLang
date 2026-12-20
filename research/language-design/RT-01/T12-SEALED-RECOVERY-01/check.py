"""Replay ten frozen histories through actual native effects and SQLite process exits."""
import argparse
from contextlib import closing
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
import traceback

from case_storage import BASELINE, HERE, PROTOCOL, private_read, private_write, restricted, sealed_roster

DOMAIN = runpy.run_path(str(HERE.parent / "T08-ORDER-COMPOSITION-01/run.py"))
STOCK, PRICE = DOMAIN["STOCK"], DOMAIN["PRICE"]
WORKER = HERE / "worker.py"


def providers(client):
    authored = STOCK["author"](client, "reference", False)
    stock = client.call("commit_workspace", STOCK["scope"](authored))
    _, pricing = PRICE["provider"](client, "base")
    prepared = PRICE["consumer"](client, "checkout", "1", pricing)
    proof = PRICE["observe"](client, prepared)
    assert proof["status"] == "VERIFIED"
    PRICE["check_call"](proof, prepared["identities"]["function"], pricing)
    checkout = PRICE["commit"](client, prepared, "1")
    prior = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    exact = {"stock_ids": authored["identities"], "pricing_ids": pricing,
             "checkout_ids": prepared["identities"], "checkout_call": proof["calls"]}
    assert all(value == prior[key] for key, value in exact.items())
    return stock, checkout, exact | {"checkout_status": proof["status"]}


def worker(path, binary, command, payload, expected=0):
    result = subprocess.run([sys.executable, "-B", WORKER, path, binary, command], input=json.dumps(payload),
                            text=True, capture_output=True, timeout=30)
    assert result.returncode == expected, (command, result.returncode, expected)
    stdout = json.loads(result.stdout) if result.stdout else None
    trace = json.loads(result.stderr) if result.stderr else None
    return {"exit": result.returncode, "output": stdout, "trace": trace}


def run_case(path, binary, case, omit):
    params = {name: case[name] for name in ("axis", "limit", "totals")} | {"omit": omit}
    assert worker(path, binary, "init", params) == {"exit": 0, "output": None, "trace": None}

    def inspect():
        observed = worker(path, binary, "read", params)
        assert observed["trace"] is None
        return observed["output"]

    def process(event, cut=None):
        return worker(path, binary, "apply", params | {"event": event, "cut": cut},
                      expected={"before_commit": 73, "after_commit": 74, None: 0}[cut])

    seed = [process(event) for event in case["prefix"]]
    prefix = inspect()
    crashed = process(case["target"], case["cut"])
    assert crashed["output"] is None
    recovery = [inspect(), inspect()]
    retried = process(case["target"])
    retry_after = [inspect(), inspect()]
    tail = []
    for event in case["followup"]:
        tail.append({"call": process(event), "after": inspect()})
    final = inspect()
    return {"prefix_acks": seed, "prefix": prefix, "crash": crashed, "recovery": recovery,
            "retry": retried, "retry_after": retry_after, "tail": tail, "final": final}


def observe(root, executable, label):
    records = private_read(root, "manifest.json")
    assert sealed_roster(records) == private_read(root, "frozen-commitments.json")
    digest = sha256(executable.read_bytes()).hexdigest()
    assert digest == PROTOCOL["server_sha256"]
    cases = [entry["case"] for entry in records]
    rustc = os.environ.get("RUSTC", "rustc")
    optimise = label == "second"
    with TemporaryDirectory(dir=root, prefix="scratch-") as folder:
        work = Path(folder)
        try:
            with STOCK["server"](executable, work / "catalog") as client:
                stock, checkout, pins = providers(client)
                binary = DOMAIN["build"](client, stock, checkout, optimise, work, rustc)
                rows = {}
                for omit in (False, True):
                    results = []
                    for index, case in enumerate(cases):
                        path = work / f"case-{index}.sqlite"
                        results.append(run_case(path, binary, case, omit))
                        for suffix in ("", "-wal", "-shm"):
                            Path(str(path) + suffix).unlink(missing_ok=True)
                    rows["omitted_policy" if omit else "reference"] = results
        finally:
            STOCK["shutdown_suite_daemons"]()
    with closing(sqlite3.connect(":memory:")) as db:
        source_id, = db.execute("SELECT sqlite_source_id()").fetchone()
    private_write(root, f"observation-{label}.json", {
        "baseline": BASELINE, "server_sha256": digest, "provider_pins": pins,
        "optimization": "O3" if optimise else "O0", "observations": rows,
        "sqlite_source_id": source_id, "sqlite_version": sqlite3.sqlite_version, "python": platform.python_version(),
        "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
    })


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted, required=True)
    parser.add_argument("--server", type=lambda path: Path(path).resolve(strict=True), required=True)
    parser.add_argument("--label", choices=("first", "second"), required=True)
    args = parser.parse_args()
    try:
        observe(args.private_root, args.server, args.label)
    except Exception as error:
        frames = [{"name": frame.name, "line": frame.lineno, "file": Path(frame.filename).name}
                  for frame in traceback.extract_tb(error.__traceback__)]
        private_write(args.private_root, f"failure-{args.label}.json", {"class": type(error).__name__, "frames": frames})
        raise SystemExit("T12 organizer run failed. The failure location remains in restricted custody.") from None

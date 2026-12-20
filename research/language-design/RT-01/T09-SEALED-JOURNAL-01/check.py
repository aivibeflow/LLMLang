"""Execute sealed T09 histories against the exact ordinary T08 native runner."""
import argparse
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory
import traceback

from case_storage import BASELINE, HERE, PROTOCOL, private_read, private_write, restricted, sealed_roster
from journal import Session

DOMAIN = runpy.run_path(str(HERE.parent / "T08-ORDER-COMPOSITION-01/run.py"))
STOCK, PRICE = DOMAIN["STOCK"], DOMAIN["PRICE"]


def domain_call(binary, session, command):
    values = (*session.totals, *session.stock, *session.orders[0], *session.orders[1], *command)
    data = ",".join(map(str, values)) + "\n"
    completed = subprocess.run([binary, "reference"], input=data, text=True, capture_output=True,
                               check=True, timeout=15)
    assert not completed.stderr
    result = [int(value) for value in completed.stdout.strip().split(",")]
    assert len(result) == 18
    return result


def pin_providers(client):
    authored = STOCK["author"](client, "reference", False)
    stock = client.call("commit_workspace", STOCK["scope"](authored))
    _, pricing = PRICE["provider"](client, "base")
    caller = PRICE["consumer"](client, "checkout", "1", pricing)
    proof = PRICE["observe"](client, caller)
    assert proof["status"] == "VERIFIED"
    PRICE["check_call"](proof, caller["identities"]["function"], pricing)
    checkout = PRICE["commit"](client, caller, "1")
    prior = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    pins = {"stock_ids": authored["identities"], "pricing_ids": pricing,
            "checkout_ids": caller["identities"], "checkout_call": proof["calls"]}
    assert pins == {name: prior[name] for name in pins}
    return stock, checkout, pins | {"checkout_status": proof["status"]}


def exercise(binary, cases, omit):
    def invoke(session, command):
        return domain_call(binary, session, command)

    observations = []
    for case in cases:
        journal = Session(case["totals"], case["axis"], omit)
        observations.append([journal.submit(event, invoke) for event in case["history"]])
    return observations


def observe(root, executable, label):
    records = private_read(root, "manifest.json")
    assert sealed_roster(records) == private_read(root, "frozen-commitments.json")
    binary_sha = DOMAIN["digest"](executable.read_bytes())
    assert binary_sha == PROTOCOL["server_sha256"]
    rustc = os.environ.get("RUSTC", "rustc")
    cases = [entry["case"] for entry in records]
    with TemporaryDirectory(dir=root, prefix="scratch-") as folder:
        work = Path(folder)
        rows = {}
        try:
            with STOCK["server"](executable, work / "catalog") as client:
                stock, checkout, pins = pin_providers(client)
                for optimize in (False, True):
                    binary = DOMAIN["build"](client, stock, checkout, optimize, work, rustc)
                    try:
                        rows["O3" if optimize else "O0"] = {
                            "reference": exercise(binary, cases, False),
                            "omitted_policy": exercise(binary, cases, True),
                        }
                    finally:
                        binary.unlink()
        finally:
            STOCK["shutdown_suite_daemons"]()
    private_write(root, f"observation-{label}.json", {
        "baseline": BASELINE, "server_sha256": binary_sha, "provider_pins": pins, "observations": rows,
        "python": platform.python_version(),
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
        raise SystemExit("T09 organizer run failed. Details remain in restricted custody.") from None

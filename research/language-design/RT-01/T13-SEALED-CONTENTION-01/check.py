"""Run each sealed T13 case through real controlled SQLite overlap and native effects."""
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
from tempfile import TemporaryDirectory
import traceback

from case_storage import BASELINE, HERE, PROTOCOL, private_read, private_write, restricted, sealed_roster
from host import schedule_case

ROOT = HERE.parent
STOCK = runpy.run_path(str(ROOT / "T07-STOCK-LEDGER-01/run.py"))
PRICE = runpy.run_path(str(ROOT / "T05-T06-PROVIDER-REPLAY-01/run.py"))


def build(client, work, optimise, rustc):
    edited = STOCK["author"](client, "reference", False)
    stock = client.call("commit_workspace", STOCK["scope"](edited))
    pricing, pricing_ids = PRICE["provider"](client, "base")
    reopened = client.call("open_workspace", {"snapshot_id": pricing["snapshot_id"]})
    proof = PRICE["observe"](client, reopened)
    assert proof["status"] == "VERIFIED"
    archived = json.loads((ROOT / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    pins = {"stock_ids": edited["identities"], "pricing_ids": pricing_ids}
    assert all(value == archived[key] for key, value in pins.items())
    target = {"target": "linux-x86_64", "optimize": optimise}
    stock_lib = client.call("build_package", {"snapshot_id": stock["snapshot_id"], **target})
    price_lib = client.call("build_package", {"snapshot_id": pricing["snapshot_id"],
                                              "artifact_kind": "c_shared", **target})
    shared = Path(price_lib["artifact"])
    text = (HERE / "native.rs").read_text()
    for name in ("construct", *STOCK["OPERATIONS"]):
        text = text.replace(f"@{name}@", stock_lib["exports"][f"t07_reference.{name}"])
    source = work / "basket.rs"
    binary = source.with_suffix("")
    source.write_text(text)
    subprocess.run([rustc, "--edition=2021", source, "-C", f"opt-level={3 if optimise else 0}",
                    "--extern", f"stock_native={stock_lib['artifact']}", "-L", f"native={shared.parent}",
                    "-l", f"dylib:+verbatim={shared.name}", "-C", f"link-arg=-Wl,-rpath,{shared.parent}",
                    "-o", binary], check=True, capture_output=True, timeout=60)
    return binary, pins | {"pricing_status": proof["status"]}


def observe(root, executable, label):
    records = private_read(root, "manifest.json")
    assert sealed_roster(records) == private_read(root, "frozen-commitments.json")
    binary_sha = sha256(executable.read_bytes()).hexdigest()
    assert binary_sha == PROTOCOL["server_sha256"]
    optimise = label == "second"
    rustc = os.environ.get("RUSTC", "rustc")
    with TemporaryDirectory(dir=root, prefix="scratch-") as folder:
        work = Path(folder)
        try:
            with STOCK["server"](executable, work / "catalog") as client:
                binary, pins = build(client, work, optimise, rustc)
                rows = {}
                for omit in (False, True):
                    observations = []
                    for index, item in enumerate(records):
                        path = work / f"case-{index}.sqlite"
                        observations.append(schedule_case(path, binary, item["case"], omit))
                        for suffix in ("", "-wal", "-shm"):
                            Path(str(path) + suffix).unlink(missing_ok=True)
                    rows["omitted_policy" if omit else "reference"] = observations
        finally:
            STOCK["shutdown_suite_daemons"]()
    with closing(sqlite3.connect(":memory:")) as db:
        source_id, = db.execute("SELECT sqlite_source_id()").fetchone()
    private_write(root, f"observation-{label}.json", {
        "baseline": BASELINE, "server_sha256": binary_sha, "provider_pins": pins,
        "optimization": "O3" if optimise else "O0", "observations": rows,
        "python": platform.python_version(), "sqlite_version": sqlite3.sqlite_version, "sqlite_source_id": source_id,
        "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
    })


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", required=True, type=restricted)
    parser.add_argument("--server", required=True, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--label", required=True, choices=("first", "second"))
    args = parser.parse_args()
    try:
        observe(args.private_root, args.server, args.label)
    except Exception as error:
        frames = [{"name": frame.name, "line": frame.lineno, "file": Path(frame.filename).name}
                  for frame in traceback.extract_tb(error.__traceback__)]
        private_write(args.private_root, f"failure-{args.label}.json", {"class": type(error).__name__, "frames": frames})
        raise SystemExit("Private T13 observation failed. Details remain in organizer custody.") from None

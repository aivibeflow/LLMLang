"""Build the pinned stock and checkout dependencies and run sealed T08 histories."""
import argparse
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory
import traceback

from case_storage import AXES, BASELINE, HERE, PROTOCOL, private_read, private_write, restricted, sealed_roster

PUBLIC = runpy.run_path(str(HERE.parent / "T08-ORDER-COMPOSITION-01/run.py"))
STOCK, PRICE = PUBLIC["STOCK"], PUBLIC["PRICE"]
VARIANTS = ("reference", "omitted_policy")


def pin_providers(client):
    edits = STOCK["author"](client, "reference", False)
    stock = client.call("commit_workspace", STOCK["scope"](edits))
    _, pricing_ids = PRICE["provider"](client, "base")
    caller = PRICE["consumer"](client, "checkout", "1", pricing_ids)
    current = PRICE["observe"](client, caller)
    assert current["status"] == "VERIFIED"
    PRICE["check_call"](current, caller["identities"]["function"], pricing_ids)
    prior = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    observed = {"stock_ids": edits["identities"], "pricing_ids": pricing_ids,
                "checkout_ids": caller["identities"], "checkout_call": current["calls"]}
    assert observed == {label: prior[label] for label in observed}
    checkout = PRICE["commit"](client, caller, "1")
    return stock["snapshot_id"], checkout["snapshot_id"], observed | {"checkout_status": current["status"]}


def native_rows(client, snapshots, optimize, data, work, rustc):
    target = {"target": "linux-x86_64", "optimize": optimize}
    stock = client.call("build_package", {"snapshot_id": snapshots[0], **target})
    pricing = client.call("build_package", {"snapshot_id": snapshots[1], "artifact_kind": "c_shared", **target})
    shared = Path(pricing["artifact"])
    body = (HERE / "drive.rs").read_text()
    for name in ("construct", *STOCK["OPERATIONS"]):
        body = body.replace(f"@{name}@", stock["exports"][f"t07_reference.{name}"])
    source = work / "order-replay.rs"
    binary = source.with_suffix("")
    source.write_text(body)
    try:
        subprocess.run([rustc, "--edition=2021", source, "-C", f"opt-level={3 if optimize else 0}",
                        "--extern", f"stock_native={stock['artifact']}", "-L", f"native={shared.parent}",
                        "-l", f"dylib:+verbatim={shared.name}", "-C", f"link-arg=-Wl,-rpath,{shared.parent}",
                        "-o", binary], check=True, capture_output=True, timeout=60)
        result = {}
        for variant in VARIANTS:
            observed = subprocess.run([binary, variant], input=data, capture_output=True, check=True, timeout=30)
            assert not observed.stderr
            result[variant] = [[int(value) for value in row.split(",")]
                               for row in observed.stdout.decode("ascii").splitlines()]
        return result
    finally:
        binary.unlink(missing_ok=True)
        source.unlink(missing_ok=True)


def observe(root, executable, label):
    records = private_read(root, "manifest.json")
    assert sealed_roster(records) == private_read(root, "frozen-commitments.json")
    binary_sha = PUBLIC["digest"](executable.read_bytes())
    assert binary_sha == PROTOCOL["server_sha256"]
    rustc = os.environ.get("RUSTC", "rustc")
    lines = []
    for record in records:
        case = record["case"]
        header = [*case["totals"], AXES.index(case["axis"]) + 1, case["limit"], len(case["prefix"])]
        commands = case["prefix"] + case["commands"]
        lines.append(",".join(str(value) for value in header + [item for command in commands for item in command]))
    data = ("\n".join(lines) + "\n").encode("ascii")
    with TemporaryDirectory(dir=root, prefix="scratch-") as folder:
        work = Path(folder)
        try:
            with STOCK["server"](executable, work / "catalog") as client:
                stock, checkout, receipt = pin_providers(client)
                optimizations = {f"O{3 if optimize else 0}": native_rows(
                    client, (stock, checkout), optimize, data, work, rustc) for optimize in (False, True)}
        finally:
            STOCK["shutdown_suite_daemons"]()
        private_write(root, f"observation-{label}.json", {
            "baseline": BASELINE, "server_sha256": binary_sha, "provider_receipt": receipt,
            "python": platform.python_version(),
            "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
            "optimizations": optimizations,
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
        details = {"class": type(error).__name__, "frames": frames}
        if isinstance(error, subprocess.CalledProcessError):
            details["stderr"] = error.stderr.decode() if isinstance(error.stderr, bytes) else error.stderr
        private_write(args.private_root, f"failure-{args.label}.json", details)
        raise SystemExit("T08 organizer run failed. Details remain in restricted custody.") from None

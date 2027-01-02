"""Run T11 logical expiry against exact native stock and rebate providers."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory
import traceback

from case_storage import AXES, BASELINE, HERE, PROTOCOL, private_read, private_write, restricted, sealed_roster

PUBLIC = runpy.run_path(str(HERE.parent / "T11-EXPIRY-COMPOSITION-01/run.py"))
STOCK, PRICE = PUBLIC["STOCK"], PUBLIC["PRICE"]


def providers(client):
    edited = STOCK["author"](client, "reference", False)
    stock = client.call("commit_workspace", STOCK["scope"](edited))
    pricing, pricing_ids = PRICE["provider"](client, "base")
    reopened = client.call("open_workspace", {"snapshot_id": pricing["snapshot_id"]})
    proof = PRICE["observe"](client, reopened)
    assert proof["status"] == "VERIFIED"
    prior = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    exact = {"stock_ids": edited["identities"], "pricing_ids": pricing_ids}
    assert all(prior[name] == value for name, value in exact.items())
    return stock["snapshot_id"], pricing["snapshot_id"], exact | {"pricing_status": proof["status"]}


def native_rows(client, snapshots, data, optimise, work, rustc):
    target = {"target": "linux-x86_64", "optimize": optimise}
    stock = client.call("build_package", {"snapshot_id": snapshots[0], **target})
    pricing = client.call("build_package", {"snapshot_id": snapshots[1], "artifact_kind": "c_shared", **target})
    shared = Path(pricing["artifact"])
    code = (HERE / "drive.rs").read_text()
    for name in ("construct", *STOCK["OPERATIONS"]):
        code = code.replace(f"@{name}@", stock["exports"][f"t07_reference.{name}"])
    source = work / "expiry.rs"
    binary = source.with_suffix("")
    source.write_text(code)
    try:
        subprocess.run([rustc, "--edition=2021", source, "-C", f"opt-level={3 if optimise else 0}",
                        "--extern", f"stock_native={stock['artifact']}", "-L", f"native={shared.parent}",
                        "-l", f"dylib:+verbatim={shared.name}", "-C", f"link-arg=-Wl,-rpath,{shared.parent}",
                        "-o", binary], check=True, capture_output=True, timeout=60)
        observations = {}
        for subject in ("reference", "omitted_policy"):
            result = subprocess.run([binary, subject], input=data, capture_output=True, check=True, timeout=30)
            assert not result.stderr
            observations[subject] = [[int(item) for item in row.split(",")]
                                     for row in result.stdout.decode("ascii").splitlines()]
        return observations
    finally:
        binary.unlink(missing_ok=True)
        source.unlink(missing_ok=True)


def observe(root, executable, label):
    records = private_read(root, "manifest.json")
    assert private_read(root, "frozen-commitments.json") == sealed_roster(records)
    binary_sha = sha256(executable.read_bytes()).hexdigest()
    assert binary_sha == PROTOCOL["server_sha256"]
    rustc = os.environ.get("RUSTC", "rustc")
    lines = []
    for entry in records:
        case = entry["case"]
        words = [*case["totals"], AXES.index(case["axis"]) + 1, case["limit"]]
        for event in case["history"]:
            lines_count = len(event["lines"])
            words.extend([event["tick"], event["key"], event["action"], event["order"],
                          event["member"], lines_count])
            words.extend(value for pair in event["lines"] for value in pair)
        lines.append(",".join(map(str, words)))
    data = ("\n".join(lines) + "\n").encode("ascii")
    with TemporaryDirectory(dir=root, prefix="scratch-") as folder:
        work = Path(folder)
        try:
            with STOCK["server"](executable, work / "catalog") as client:
                stock, pricing, pins = providers(client)
                observations = {f"O{3 if optimise else 0}": native_rows(
                    client, (stock, pricing), data, optimise, work, rustc) for optimise in (False, True)}
        finally:
            STOCK["shutdown_suite_daemons"]()
    private_write(root, f"observation-{label}.json", {
        "baseline": BASELINE, "server_sha256": binary_sha, "provider_pins": pins, "observations": observations,
        "python": platform.python_version(),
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
        info = {"class": type(error).__name__, "frames": frames}
        if isinstance(error, subprocess.CalledProcessError) and error.stderr:
            info["stderr"] = error.stderr.decode(errors="replace")
        private_write(args.private_root, f"failure-{args.label}.json", info)
        raise SystemExit("Private T11 observation failed. Details remain in organizer custody.") from None

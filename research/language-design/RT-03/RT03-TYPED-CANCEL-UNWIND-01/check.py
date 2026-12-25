"""Use the prior stock request harness with a single composed worker."""
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "RT03-TYPED-SETTLEMENT-STOCK-01"
sys.path.insert(0, str(OLD))
import importlib.util
spec = importlib.util.spec_from_file_location("settlement", OLD / "check.py")
stock = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stock)

stock.HERE = HERE
stock.PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
stock.BODIES = json.loads((HERE / "bodies.json").read_bytes())


base_edit = stock.edit


def edit(client, row, workspace, key, changes):
    if key == "base":
        owner, = [op for op in changes if op.get("id") == "owner"]
        owner["fields"].append({"name": "steps", "type": "I32"})
        changes.extend([stock.put("finish"), *stock.publish_as("finish")])
    return base_edit(client, row, workspace, key, changes)


stock.edit = edit


def trials(author, fresh, base, contract, evidence):
    for label, steps in [*stock.PROTOCOL["revisions"].items(), ("moved", 2)]:
        calls = []
        row = {"case": label, "calls": calls, "runs": []}
        evidence["trials"].append(row)
        ws = stock.observe(author, calls, "open_workspace", {"snapshot_id": base["snapshot_id"]})
        changes = [stock.version(label, "1")]
        for key in ("sync_acquire", "sync_event", "sync_ready", "sync_closed",
                    "sync_alive", "worker", "peer", "cancel_main"):
            name = "main" if key == "cancel_main" else key
            reuse = "let again = settlement::release(owner, loan, 1i32);" if label == "moved" else ""
            changes.extend([stock.put(key, contract, name=name, AFTER=reuse, STEPS=str(steps)),
                            *stock.publish_as(name, contract=contract)])
        applied = stock.edit(author, calls, ws, label, changes)
        if applied is None:
            continue
        stock.observe(author, calls, "verify_workspace", stock.scope(applied) | {"termination_budget": 1})
        committed = stock.close_edit(author, calls, applied)
        if committed is None:
            continue
        loaded = stock.observe(fresh, calls, "import_package", {"path": committed["package_path"]})
        if loaded is None:
            continue
        build = stock.observe(fresh, calls, "build_package", {"snapshot_id": loaded["snapshot_id"],
                              "target": "linux-x86_64", "optimize": False})
        if build is None:
            continue
        row["artifact_sha256"] = stock.digest(build["artifact"])
        if label == "moved":
            continue
        for mode in "012":
            try:
                p = subprocess.run([build["artifact"]], env=dict(os.environ, MODE=mode),
                                   capture_output=True, text=True, timeout=3)
                result = dict(exit=p.returncode, stdout=p.stdout, stderr=p.stderr)
            except subprocess.TimeoutExpired as e:
                result = dict(timeout=3, stdout=(e.stdout or b"").decode(), stderr=(e.stderr or b"").decode())
            row["runs"].append(dict(mode=mode, **result))


if __name__ == "__main__":
    stock.run_arms = trials
    stock.main()

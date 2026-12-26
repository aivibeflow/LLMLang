"""Retain actual requests, solver streams, responses, and preview program."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "VCG-MODULAR-WAVE-01"))
import capture as wave
from stdlib_io_packages import first_byte_declarations

exe = Path(sys.argv[1]).resolve(strict=True)
out = Path(sys.argv[2]).resolve()
out.touch(exist_ok=False)
git = lambda *a: subprocess.check_output(["git", *a], text=True).strip()
sha = git("rev-parse", "HEAD")
assert not git("status", "--porcelain")
start = time.monotonic_ns()
data = dict(sha=sha, tree=git("rev-parse", "HEAD^{tree}"), server=wave.digest(exe),
            solver=wave.digest(os.environ["Z3"]), cases={})
with tempfile.TemporaryDirectory(dir=out.parent) as tmp:
    proxy, logs = wave.traced_z3(Path(tmp))
    data["wrapper"] = proxy.read_text()
    with patch.dict(os.environ, Z3=str(proxy), LC_ALL="C"):
        try:
            for name, body in json.loads((HERE / "cases.json").read_text()).items():
                root = Path(tmp) / name
                with wave.server(exe, root, state_store="json", timeout=45) as client:
                    t = wave.Transcript(client, logs)
                    arm = data["cases"][name] = dict(events=t.entries)
                    w = t.call("create_package", dict(name="guard_scan", language_version="2.5.8.1.1"))
                    ops = [wave.version("1"), *first_byte_declarations("guard_scan", body)]
                    args = wave.scope(t.apply(w, "scan", ops))
                    t.call("inspect_spg", dict(workspace_id=args["workspace_id"]))
                    preview = t.call("verify_workspace", args | dict(review_obligations="guarded_remaining"))
                    arm["program"] = json.loads((root / "state.json").read_bytes())["workspaces"][args["workspace_id"]]["program"]
                    pin = preview["required_obligations"]
                    ids = pin["ids"]
                    def attempt(roster):
                        t.call("commit_workspace", args | dict(required_obligations=pin | dict(ids=roster)))
                    if name in ("normal", "reverse"):
                        for i in (-8, -7):
                            attempt(ids[:i] + ids[i+1:])
                        attempt(ids + ids[-8:-7])
                        attempt(ids[::-1])
                        if name == "reverse":
                            attempt(ids[:-8] + prior[-8:-7] + ids[-7:])
                        prior = ids
                    attempt(ids)
        finally:
            wave.shutdown_suite_daemons()
            data["durationNs"] = time.monotonic_ns() - start
            out.write_text(json.dumps(data) + "\n")

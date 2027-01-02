"""Parent retains private memfds, waits for each generation and reads actual bytes."""
import json
import os
from pathlib import Path
import subprocess
import sys
from pin import provenance


def invoke(device, checkpoint, request):
    cmd = [sys.executable, "-B", "worker.py", str(device), str(checkpoint)]
    result = subprocess.run(cmd, input=json.dumps(request, sort_keys=True), text=True,
                            pass_fds=(device, checkpoint), capture_output=True, timeout=3)
    return dict(request=request, exit=result.returncode, stdout=result.stdout,
                stderr=result.stderr, effects=os.pread(device, 4096, 0).decode(),
                snapshot=os.pread(checkpoint, 16, 0).decode())


def run():
    meta = provenance()
    fixture = json.loads(Path("fixture.json").read_text())
    for policy in fixture["policies"]:
        for cut in fixture["cuts"]:
            with os.fdopen(os.memfd_create("effects"), "r+b") as effects, \
                    os.fdopen(os.memfd_create("checkpoint"), "r+b") as snap:
                fds = effects.fileno(), snap.fileno()
                first = dict(generation=1, requests=fixture["requests"], cut=cut)
                row = invoke(*fds, first)
                print(json.dumps(dict(meta, policy=policy, cut=cut, **row), sort_keys=True), flush=True)
                if row["exit"] not in (41, 42, 43):
                    raise SystemExit("Unexpected worker exit")
                # Exact duplicate then conflicting payload, including a deliberate duplicate
                # after acknowledged publication. Never disclose the cut to the replacement.
                second = dict(generation=2, policy=policy,
                              queries=[fixture["requests"][-1], fixture["conflict"]])
                row = invoke(*fds, second)
                print(json.dumps(dict(meta, policy=policy, cut=cut, **row), sort_keys=True), flush=True)
                if row["exit"]:
                    raise SystemExit("Replacement failed")


if __name__ == "__main__":
    run()

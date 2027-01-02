"""Freeze each private memory file before either parser can access it."""
import fcntl
import json
import os
from pathlib import Path
import subprocess
import sys
from pin import provenance
from qualify import probe

SEALS = fcntl.F_SEAL_GROW | fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_WRITE | fcntl.F_SEAL_SEAL


def run():
    receipt = probe()
    print(json.dumps(receipt, sort_keys=True), file=sys.stderr, flush=True)
    if receipt != json.loads(Path("qualification.json").read_text()):
        raise SystemExit("Empty memfd did not match the qualification")
    meta = provenance()
    fixture = json.loads(Path("fixture.json").read_text())
    request = dict(generation=2, policy="reconstruct", queries=fixture["queries"])
    for case, text in fixture["cases"]:
        with os.fdopen(os.memfd_create("fixture", os.MFD_ALLOW_SEALING), "r+b") as stream:
            fd = stream.fileno()
            if os.write(fd, text.encode("ascii")) != len(text):
                raise OSError("short seed")
            if fcntl.fcntl(fd, fcntl.F_ADD_SEALS, SEALS) != 0:
                raise RuntimeError("seal installation failed")
            mask = fcntl.fcntl(fd, fcntl.F_GET_SEALS)
            if mask != SEALS or mask != 15:
                raise RuntimeError("unsealed fixture")
            for worker in ("../OS-06-APPEND-C1/worker.py", "strict.py"):
                before = os.pread(fd, 4096, 0)
                # Original generation 2 accepts a checkpoint descriptor but never uses
                # it under reconstruction. Alias it to this same immutable input.
                cmd = [sys.executable, "-B", worker, str(fd), str(fd)]
                child = subprocess.run(cmd, input=json.dumps(request, sort_keys=True),
                                       capture_output=True, text=True, pass_fds=(fd,), timeout=2)
                after = os.pread(fd, 4096, 0)
                row = dict(meta, case=case, worker=worker, request=request, seals=mask,
                           before=before.hex(), after=after.hex(), exit=child.returncode,
                           stdout=child.stdout, stderr=child.stderr)
                print(json.dumps(row, sort_keys=True), flush=True)
                if before != after:
                    raise RuntimeError("device changed")


if __name__ == "__main__":
    run()

"""One authorized boot, with serial bytes written directly to a fresh file."""
import json
import os
from pathlib import Path
import resource
import subprocess
import sys
import time

from prepare import prepare, require


def collect(bundle, tools, out, revision):
    require(subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == revision,
            "revision mismatch")
    require(not subprocess.check_output(["git", "status", "--porcelain"]), "dirty checkout")
    command = prepare(bundle, tools)
    command["revision"] = revision
    out.mkdir()
    (out / "identity.json").write_text(json.dumps(command, indent=2) + "\n")
    serial = out / "serial.log"
    with serial.open("xb") as stdout, (out / "stderr.log").open("xb") as stderr:
        resource.setrlimit(resource.RLIMIT_FSIZE, (8 << 20, 8 << 20))
        start = time.monotonic_ns()
        reason = "deadline"
        with subprocess.Popen(command["argv"], env=command["env"], stdin=subprocess.DEVNULL,
                              stdout=stdout, stderr=stderr, cwd=out) as child:
            try:
                while time.monotonic_ns() - start < 120_000_000_000:
                    if child.poll() is not None:
                        reason = "early exit"
                        break
                    os.fsync(stdout.fileno())
                    if b"All is well in the universe" in serial.read_bytes():
                        reason = "marker"
                        break
                    time.sleep(0.1)
            finally:
                child.terminate()
                try:
                    child.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    reason = "forced stop"
                    child.kill()
                    child.wait()
                os.fsync(stdout.fileno())
                os.fsync(stderr.fileno())
                result = dict(reason=reason, exit=child.returncode,
                              elapsed_ns=time.monotonic_ns() - start)
                (out / "stop.json").write_text(json.dumps(result) + "\n")


if __name__ == "__main__":
    collect(*(Path(p).resolve() for p in sys.argv[1:4]), sys.argv[4])

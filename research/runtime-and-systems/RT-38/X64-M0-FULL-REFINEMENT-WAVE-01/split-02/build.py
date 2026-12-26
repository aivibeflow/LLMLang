"""Bound the actual cold Isabelle invocation. Read session verdicts separately."""
import csv
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time


def sample():
    root = Path("/sys/fs/cgroup")
    values = {}
    for name in ("memory.events", "memory.stat"):
        values.update(dict(line.split() for line in (root / name).read_text().splitlines()))
    return [round(time.monotonic() - start, 2),
            *(int((root / name).read_text()) for name in ("memory.current", "memory.peak")),
            *(int(values[key]) for key in ("anon", "file", "oom", "oom_kill"))]


def interrupt(*_):
    raise KeyboardInterrupt


signal.signal(signal.SIGTERM, interrupt)
limit = min(21600, int(os.environ.get("RT38_BUILD_SECONDS", "21600")))
start = time.monotonic()
reason = "process exited"
argv = sys.argv[1:]
with open("build.log", "xb") as log, open("memory.csv", "x", buffering=1) as samples:
    out = csv.writer(samples, lineterminator="\n")
    out.writerow("elapsed_s,current_B,peak_B,anon_B,file_B,oom,oom_kill".split(","))
    baseline = sample()
    out.writerow(baseline)
    next_sample = 10
    proc = subprocess.Popen(argv, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        while proc.poll() is None:
            row = sample()
            if row[-2:] != baseline[-2:]:
                reason = "new cgroup OOM"
                break
            if row[0] >= limit:
                reason = "proof deadline"
                break
            if row[0] >= next_sample:
                out.writerow(row)
                next_sample += 10
            time.sleep(1)
    except KeyboardInterrupt:
        reason = "external interruption"
    finally:
        if proc.poll() is None:
            try:
                os.killpg(proc.pid, signal.SIGTERM)
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        status = proc.wait()
        last = sample()
        out.writerow(last)
        result = dict(command=argv, reason=reason, exit=status, elapsed_s=last[0])
        Path("termination.json").write_text(json.dumps(result, indent=2) + "\n")
        print(result)
if status or reason != "process exited" or last[-2:] != baseline[-2:]:
    sys.exit(1)

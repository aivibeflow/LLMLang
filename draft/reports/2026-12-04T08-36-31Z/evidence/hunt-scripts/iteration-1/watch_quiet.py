"""Watch the concurrency suite run; when the journal goes quiet and the server
stalls, capture the server state and force a core dump with SIGSEGV."""
import glob
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

CANDIDATES = sorted(glob.glob("draft/build/server/target/timings/native-build-e2e-concurrency-*.jsonl"),
                    key=os.path.getmtime)
journal = Path(CANDIDATES[-1])
print(f"watching {journal}", flush=True)


def server_process():
    out = subprocess.check_output(["ps", "-eo", "pid,ppid,stat,time,args"], text=True)
    for line in out.splitlines():
        if "llmlang-server --state-dir /tmp/tmp" in line and "issue-fix-concurrency-hang" in line:
            return int(line.split()[0]), line
    return None, None


quiet_since = None
last_size = -1
deadline = time.monotonic() + 900
while time.monotonic() < deadline:
    time.sleep(5)
    try:
        size = journal.stat().st_size
    except OSError:
        continue
    if size != last_size:
        last_size = size
        quiet_since = None
        continue
    if quiet_since is None:
        quiet_since = time.monotonic()
        continue
    if time.monotonic() - quiet_since < 120:
        continue
    pid, line = server_process()
    print(f"JOURNAL QUIET {time.monotonic() - quiet_since:.0f}s; server: {line}", flush=True)
    if pid is None:
        print("no server process found", flush=True)
        sys.exit(2)
    fields = Path(f"/proc/{pid}/stat").read_text().split()
    state = fields[2]
    utime, stime = int(fields[13]), int(fields[14])
    threads = len(list(Path(f"/proc/{pid}/task").iterdir()))
    try:
        children = Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
    except OSError:
        children = []
    print(f"before dump: state={state} cpu_ticks={utime + stime} threads={threads} children={children}",
          flush=True)
    time.sleep(10)
    fields = Path(f"/proc/{pid}/stat").read_text().split()
    utime2, stime2 = int(fields[13]), int(fields[14])
    print(f"after 10s:   cpu_ticks={utime2 + stime2} delta={utime2 + stime2 - utime - stime}", flush=True)
    os.kill(pid, signal.SIGSEGV)
    time.sleep(5)
    cores = sorted(glob.glob("core*"), key=os.path.getmtime)
    print(f"core files: {cores}", flush=True)
    if cores:
        print(f"core size: {os.path.getsize(cores[-1])}", flush=True)
    sys.exit(0)
print("TIMEOUT: journal never went quiet", flush=True)
sys.exit(1)

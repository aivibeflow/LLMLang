"""Wait for the concurrency suite to hang: journal quiet 60s with a live server."""
import glob
import os
import signal
import subprocess
import sys
import time
from pathlib import Path


def newest_journal():
    candidates = sorted(
        glob.glob("draft/build/server/target/timings/native-build-e2e-concurrency-*.jsonl"),
        key=os.path.getmtime,
    )
    return Path(candidates[-1]) if candidates else None


def server_process():
    out = subprocess.run(
        ["ps", "-eo", "pid,ppid,stat,time,args"], capture_output=True, text=True
    ).stdout
    for line in out.splitlines():
        if (
            "llmlang-server --state-dir /tmp/tmp" in line
            and "issue-fix-concurrency-hang" in line
            and "pgrep" not in line
        ):
            return int(line.split()[0])
    return None


journal = newest_journal()
if journal is None:
    print("no journal yet", flush=True)
    sys.exit(1)
print(f"watching {journal}", flush=True)
quiet_since = None
last_size = -1
deadline = time.monotonic() + 950
while time.monotonic() < deadline:
    time.sleep(4)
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
    quiet = time.monotonic() - quiet_since
    if quiet < 60:
        continue
    pid = server_process()
    print(f"journal quiet {quiet:.0f}s", flush=True)
    if pid is None:
        print("server exited: run finished without hang", flush=True)
        sys.exit(2)
    fields = Path(f"/proc/{pid}/stat").read_text().split()
    state = fields[2]
    cpu = int(fields[13]) + int(fields[14])
    threads = len(list(Path(f"/proc/{pid}/task").iterdir()))
    children = Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
    print(f"hung server pid={pid} state={state} cpu_ticks={cpu} threads={threads} children={children}",
          flush=True)
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith(("State", "Threads", "VmRSS")):
            print(line, flush=True)
    time.sleep(10)
    fields = Path(f"/proc/{pid}/stat").read_text().split()
    cpu2 = int(fields[13]) + int(fields[14])
    print(f"after 10s: state={fields[2]} cpu_ticks={cpu2} delta={cpu2 - cpu}", flush=True)
    wchan = Path(f"/proc/{pid}/wchan").read_text().strip()
    print(f"wchan={wchan}", flush=True)
    try:
        syscalls = Path(f"/proc/{pid}/syscall").read_text().strip()
        print(f"syscall={syscalls}", flush=True)
    except OSError as error:
        print(f"syscall: {error}", flush=True)
    os.kill(pid, signal.SIGSEGV)
    time.sleep(6)
    cores = sorted(glob.glob("core*"), key=os.path.getmtime)
    print(f"core files: {[(c, os.path.getsize(c)) for c in cores]}", flush=True)
    sys.exit(0)
print("watcher timeout: journal never went quiet", flush=True)
sys.exit(1)

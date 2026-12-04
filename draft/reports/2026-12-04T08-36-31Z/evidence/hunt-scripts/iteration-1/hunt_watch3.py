"""Wait for the concurrency suite to hang, then sample the stack via gdb SIGINTs."""
import glob
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

REAL = ("/home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang/"
        "draft/build/server/target/debug/llmlang-server")


def newest_journal():
    candidates = sorted(
        glob.glob("draft/build/server/target/timings/native-build-e2e-concurrency-*.jsonl"),
        key=os.path.getmtime,
    )
    return Path(candidates[-1]) if candidates else None


def server_process():
    out = subprocess.run(["ps", "-eo", "pid,args"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        parts = line.split(None, 1)
        if len(parts) == 2 and parts[1].startswith(REAL) and "--state-dir /tmp/tmp" in parts[1]:
            return int(parts[0]), parts[1]
    return None, None


def state_dir(args_line):
    tokens = args_line.split()
    for i, token in enumerate(tokens):
        if token == "--state-dir":
            return Path(tokens[i + 1])
    return None


def temp_sizes(state):
    if state is None:
        return []
    return [(p.name, p.stat().st_size) for p in sorted(state.glob(".tmp*"))]


journal = newest_journal()
if journal is None:
    print("no journal yet", flush=True)
    sys.exit(1)
print(f"watching {journal}", flush=True)
quiet_since = None
last_size = -1
deadline = time.monotonic() + 1050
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
    pid, args_line = server_process()
    print(f"journal quiet {quiet:.0f}s", flush=True)
    if pid is None:
        print("server exited: run finished without hang", flush=True)
        sys.exit(2)
    fields = Path(f"/proc/{pid}/stat").read_text().split()
    cpu = int(fields[13]) + int(fields[14])
    state = state_dir(args_line)
    status = Path(f"/proc/{pid}/status").read_text()
    rss = next(line for line in status.splitlines() if line.startswith("VmRSS"))
    print(f"hung server pid={pid} state={fields[2]} cpu_ticks={cpu} state_dir={state} {rss}",
          flush=True)
    print(f"temp files: {temp_sizes(state)} state.json={os.path.getsize(state / 'state.json')}",
          flush=True)
    for sample in range(4):
        time.sleep(12)
        try:
            fields = Path(f"/proc/{pid}/stat").read_text().split()
            cpu2 = int(fields[13]) + int(fields[14])
            print(f"sample {sample}: cpu_ticks={cpu2} delta={cpu2 - cpu} "
                  f"temps={temp_sizes(state)}", flush=True)
            cpu = cpu2
        except OSError:
            print(f"sample {sample}: server gone", flush=True)
            break
        os.kill(pid, signal.SIGINT)
        time.sleep(4)
    time.sleep(8)
    logs = sorted(glob.glob(os.path.expanduser("~/tmp/conc-hang/gdblog-*.log")),
                  key=os.path.getmtime)
    for log in logs[-2:]:
        print(f"--- {log} (size {os.path.getsize(log)}) ---", flush=True)
        text = Path(log).read_text(errors="replace")
        for part in text.split("===SAMPLE-")[1:]:
            print("===SAMPLE-" + part[:8000], flush=True)
    sys.exit(0)
print("watcher timeout: journal never went quiet", flush=True)
sys.exit(1)

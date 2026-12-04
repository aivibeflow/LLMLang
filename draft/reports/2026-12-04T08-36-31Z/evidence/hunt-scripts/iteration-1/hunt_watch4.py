"""Watch for the hang; sample the stack every ~6s via gdb SIGINTs."""
import glob, os, signal, subprocess, sys, time
from pathlib import Path
REAL = ("/home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang/"
        "draft/build/server/target/debug/llmlang-server")
def newest_journal():
    c = sorted(glob.glob("draft/build/server/target/timings/native-build-e2e-concurrency-*.jsonl"), key=os.path.getmtime)
    return Path(c[-1]) if c else None
def server_process():
    out = subprocess.run(["ps", "-eo", "pid,args"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        parts = line.split(None, 1)
        if len(parts) == 2 and parts[1].startswith(REAL) and "--state-dir /tmp/tmp" in parts[1]:
            return int(parts[0])
    return None
journal = newest_journal()
print(f"watching {journal}", flush=True)
quiet_since, last_size, deadline = None, -1, time.monotonic() + 1050
while time.monotonic() < deadline:
    time.sleep(4)
    try: size = journal.stat().st_size
    except OSError: continue
    if size != last_size:
        last_size, quiet_since = size, None
        continue
    if quiet_since is None:
        quiet_since = time.monotonic(); continue
    if time.monotonic() - quiet_since < 60: continue
    pid = server_process()
    if pid is None:
        print("server exited", flush=True); sys.exit(2)
    print(f"HUNG pid={pid}", flush=True)
    for i in range(10):
        time.sleep(6)
        try:
            os.kill(pid, signal.SIGINT)
        except OSError:
            print(f"s{i}: gone", flush=True); break
        time.sleep(3)
    time.sleep(8)
    for log in sorted(glob.glob(os.path.expanduser("~/tmp/conc-hang/gdblog-*.log")), key=os.path.getmtime)[-1:]:
        print(f"--- {log}", flush=True)
    sys.exit(0)
print("watcher timeout", flush=True); sys.exit(1)

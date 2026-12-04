"""Watch for the hang; preserve the state; dense gdb samples with registers."""
import glob, os, shutil, signal, subprocess, sys, time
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
            return int(parts[0]), parts[1]
    return None, None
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
    pid, args_line = server_process()
    if pid is None:
        print("server exited", flush=True); sys.exit(2)
    tokens = args_line.split()
    state = Path(tokens[tokens.index("--state-dir") + 1])
    status = Path(f"/proc/{pid}/status").read_text()
    rss = next(l for l in status.splitlines() if l.startswith("VmRSS"))
    print(f"HUNG pid={pid} {rss} state_dir={state}", flush=True)
    print(f"state dir: {[(p.name, p.stat().st_size) for p in sorted(state.glob('*')) if p.is_file()]}", flush=True)
    keep = Path(f"/tmp/hang-state-{pid}")
    try:
        shutil.copytree(state, keep, ignore=shutil.ignore_patterns("packages", "proof-cache", "artifacts"))
        print(f"preserved {keep}", flush=True)
    except Exception as error:
        print(f"preserve failed: {error}", flush=True)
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

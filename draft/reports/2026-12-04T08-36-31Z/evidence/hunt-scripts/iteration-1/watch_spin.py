"""Watch a server process until it enters the single-thread spin state."""
import sys
import time
from pathlib import Path

pid = int(sys.argv[1])
deadline = time.monotonic() + float(sys.argv[2]) if len(sys.argv) > 2 else None


def snapshot():
    fields = Path(f"/proc/{pid}/stat").read_text().split()
    state = fields[2]
    utime, stime = int(fields[13]), int(fields[14])
    threads = len(list(Path(f"/proc/{pid}/task").iterdir()))
    try:
        children = Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
    except OSError:
        children = []
    return state, utime + stime, threads, children


prev = snapshot()
spins = 0
while True:
    if deadline is not None and time.monotonic() > deadline:
        print(f"TIMEOUT state={prev}")
        sys.exit(1)
    time.sleep(2.0)
    cur = snapshot()
    ticks_per_sec = os_tps = 100
    busy = (cur[1] - prev[1]) / ticks_per_sec / 2.0
    if busy > 0.9 and cur[3] == [] and cur[2] <= 2:
        spins += 1
    else:
        spins = 0
    if spins >= 3:
        print(f"SPINNING state={cur[0]} cpu_busy={busy:.2f} threads={cur[2]} children={cur[3]}")
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith(("Threads", "State")):
                print(line)
        wchan = Path(f"/proc/{pid}/wchan").read_text()
        print(f"wchan={wchan}")
        sys.exit(0)
    prev = cur

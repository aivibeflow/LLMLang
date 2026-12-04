"""Iteration-2 hang watcher, v3 (clean no-strace mode primary).

Detects, for one e2e harness attempt:
  * the hang: timing journal quiet 60+ s (with 12 s resume probe) while a
    llmlang-server process stays alive;
  * then OBSERVES the natural evolution at 1-2 Hz for up to 500 s without
    sending any signal: server io/state/wchan/fd table, harness process
    state (zombie-aware: 'Z' in /proc/pid/stat counts as dead), tee log
    growth. This is where the natural client timeout (mcp DEFAULT_TIMEOUT
    = 180 s -> TimeoutError traceback -> Popen finally kills the server
    after 5 s) or a genuine server-side freeze shows up;
  * finally (STAGE env): 'observe' = just record the natural sequence;
    'core' = SIGSEGV the server during the freeze for an offline core dump.

Exit codes: 0 = hang captured, 1 = timeout, 2 = run finished without hang.
"""
import glob
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

REAL = ("/home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang/"
        "draft/build/server/target/debug/llmlang-server")
WORKTREE = Path("/home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang")
ART = Path("/home/iu.diachenko/tmp/conc-hang-2")

tag = sys.argv[1]
harness_pid = int(sys.argv[2])
deadline_s = float(sys.argv[3])
stage = sys.argv[4] if len(sys.argv) > 4 else "observe"
hang_dir = ART / f"hang-{tag}"
hang_dir.mkdir(exist_ok=True)

started_wall = time.time()
started_mono = time.monotonic()


def log(message):
    print(f"[{time.time():.3f}] [watch-{tag}] {message}", flush=True)


def proc_state(pid):
    """('Z', ppid, utime, stime) or None if /proc entry is gone."""
    try:
        text = Path(f"/proc/{pid}/stat").read_text()
    except OSError:
        return None
    tail = text[text.rindex(")") + 2:].split()
    return tail[0], int(tail[1]), int(tail[11]), int(tail[12])


def proc_alive(pid):
    st = proc_state(pid)
    return st is not None and st[0] != "Z"


def read_io(pid):
    fields = {}
    for line in Path(f"/proc/{pid}/io").read_text().splitlines():
        key, _, value = line.partition(":")
        fields[key] = int(value)
    return fields


def read_wchan(pid):
    try:
        return Path(f"/proc/{pid}/wchan").read_text().strip()
    except OSError:
        return "?"


def belongs_to_harness(pid, info):
    """True if the server process was spawned by OUR harness python (direct
    child, or child of a strace wrapper that is our harness's child)."""
    ppid = info["ppid"]
    if ppid == harness_pid:
        return True
    try:
        raw = Path(f"/proc/{ppid}/cmdline").read_bytes().split(b"\0")
    except OSError:
        return False
    if not raw or b"/usr/bin/strace" not in raw[0]:
        return False
    st = proc_state(ppid)
    return st is not None and st[1] == harness_pid


def servers():
    found = {}
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        pid = int(entry)
        try:
            raw = Path(f"/proc/{pid}/cmdline").read_bytes().split(b"\0")
        except OSError:
            continue
        args = [a.decode(errors="replace") for a in raw if a]
        if not args or args[0] != REAL:
            continue
        state_dir = None
        for i, a in enumerate(args):
            if a == "--state-dir" and i + 1 < len(args):
                state_dir = args[i + 1]
        st = proc_state(pid)
        if st is None:
            continue
        info = {
            "state_dir": state_dir, "ppid": st[1], "state": st[0],
            "cpu": st[2] + st[3],
        }
        if belongs_to_harness(pid, info):
            found[pid] = info
    return found


def fd_summary(pid):
    try:
        fds = sorted(os.listdir(f"/proc/{pid}/fd"), key=lambda x: int(x))
    except OSError:
        return "<no fds: dead or zombie>"
    parts = []
    for fd in fds:
        try:
            parts.append(f"{fd}={os.readlink(f'/proc/{pid}/fd/{fd}')}")
        except OSError:
            parts.append(f"{fd}=<closed>")
    return " ".join(parts) if parts else "<empty fd table: zombie>"


def tail_file(path, lines, out):
    try:
        result = subprocess.run(["tail", "-n", str(lines), str(path)],
                                capture_output=True, text=True, timeout=30)
        Path(out).write_text(result.stdout)
    except Exception as error:  # noqa: BLE001 - diagnostics must not abort
        Path(out).write_text(f"<tail failed: {error}>")


def journal_newest():
    # exact journal: parse the "Timing report: <path>" line the harness prints
    # as its first output line; fall back to the glob.
    try:
        for line in (ART / f"hunt-{tag}.log").read_text().splitlines():
            if "Timing report: " in line:
                path = line.split("Timing report: ", 1)[1].strip()
                if os.path.isfile(path):
                    return Path(path)
    except OSError:
        pass
    candidates = [p for p in glob.glob(
        "draft/build/server/target/timings/"
        "native-build-e2e-concurrency-*.jsonl")
        if os.path.getmtime(p) >= started_wall - 5]
    if not candidates:
        return None
    return Path(max(candidates, key=os.path.getmtime))


log(f"watcher v3 start: harness={harness_pid} deadline={deadline_s}s stage={stage}")
eof_seen = False
last_size = -1
quiet_since = None
journal = None

while time.monotonic() - started_mono < deadline_s:
    time.sleep(3)
    procs = servers()
    harness_st = proc_state(harness_pid)

    if journal is None:
        journal = journal_newest()
        if journal is not None:
            log(f"journal: {journal}")

    # --- harness died while a server survives -----------------------------
    if not eof_seen and harness_st is not None and harness_st[0] == "Z" and procs:
        eof_seen = True
        wall = time.time()
        log(f"HARNESS-DEAD at {wall:.3f} while servers alive: "
            + ", ".join(f"{p}({i['state']},cpu={i['cpu']},dir={i['state_dir']})"
                        for p, i in procs.items()))
        try:
            hunt_log = ART / f"hunt-{tag}.log"
            tail_file(hunt_log, 80, hang_dir / "harness-death-tail.log")
            death_tail = (hang_dir / "harness-death-tail.log").read_text()
            log("harness death tail:\n" + death_tail[-2000:])
        except OSError as error:
            log(f"harness log unreadable: {error}")
        # keep observing: python's Popen finally kills its direct child ~5 s
        # after death; with the strace wrapper that is the tracer, without it
        # the server itself.

    # --- journal quiet detection -------------------------------------------
    if journal is None:
        continue
    try:
        size = journal.stat().st_size
    except OSError:
        continue
    if size != last_size:
        last_size, quiet_since = size, None
        continue
    if quiet_since is None:
        quiet_since = time.monotonic()
        continue
    quiet = time.monotonic() - quiet_since
    if quiet < 60:
        continue

    # Rule out a merely-slow call: journal must stay quiet for 12 more s.
    try:
        probe_size = journal.stat().st_size
    except OSError:
        probe_size = None
    time.sleep(12)
    try:
        resumed = journal.stat().st_size != probe_size
    except OSError:
        resumed = False
    if resumed:
        log("journal resumed during probe: slow call, not a hang; resetting")
        quiet_since = None
        last_size = -1
        continue

    log(f"journal quiet {quiet:.0f}s; servers: "
        + (", ".join(f"{p}(ppid={i['ppid']},{i['state']},cpu={i['cpu']},"
                     f"dir={i['state_dir']})" for p, i in procs.items()) or "none"))
    if not procs:
        log("server exited: run finished without hang")
        sys.exit(2)

    hung_pid, hung_info = max(procs.items(), key=lambda kv: kv[1]["cpu"])
    log(f"HUNG pid={hung_pid} dir={hung_info['state_dir']} state={hung_info['state']}")
    hang_start = time.time()
    journal_stop_wall = hang_start - quiet
    evidence = [
        f"HANG at {hang_start:.3f} (journal stopped ~{journal_stop_wall:.3f}) "
        f"pid={hung_pid} info={hung_info}",
    ]

    # copy state-dir snapshot (state.json + .tmp*) before anything else
    state_dir = Path(hung_info["state_dir"] or "")
    if state_dir.is_dir():
        listing = []
        copy_dir = hang_dir / "state"
        copy_dir.mkdir(exist_ok=True)
        for entry in sorted(state_dir.iterdir()):
            try:
                size_entry = entry.stat().st_size
            except OSError:
                size_entry = -1
            listing.append(f"{entry.name}:{size_entry}")
            if entry.name == "state.json" or entry.name.startswith(".tmp"):
                try:
                    shutil.copy2(entry, copy_dir / entry.name)
                except OSError as error:
                    listing.append(f"copy failed {entry.name}: {error}")
        evidence.append("state-dir: " + "; ".join(listing))
        log(f"state-dir: {listing}")

    # journal tail
    try:
        evidence.append("journal tail:\n" + "\n".join(
            journal.read_text().splitlines()[-15:]))
    except OSError as error:
        evidence.append(f"journal read failed: {error}")

    # server cwd (for core file placement)
    try:
        cwd = os.readlink(f"/proc/{hung_pid}/cwd")
    except OSError:
        cwd = str(WORKTREE)
    evidence.append(f"server cwd: {cwd}")

    # --- observation phase: 1 Hz, no signals -------------------------------
    series = []
    server_dead_at = harness_dead_at = freeze_onset_at = None
    last_syscw = None
    frozen_seconds = 0
    try:
        journal_base = journal.stat().st_size
    except OSError:
        journal_base = -1
    observe_deadline = time.monotonic() + 500
    while time.monotonic() < observe_deadline:
        time.sleep(1.0)
        now = time.time()
        st = proc_state(hung_pid)
        hst = proc_state(harness_pid)
        try:
            io = read_io(hung_pid)
        except (OSError, ValueError):
            io = None
        wchan = read_wchan(hung_pid) if st else "-"
        fds = fd_summary(hung_pid) if st else "<gone>"
        line = (f"[{now:.3f}] srv state={st[0] if st else 'GONE'} "
                f"wchan={wchan} cpu={st[2] + st[3] if st else '-'} "
                f"syscw={io['syscw'] if io else '-'} "
                f"wchar={io['wchar'] if io else '-'} fds={fds}")
        hline = (f"harness state={hst[0] if hst else 'GONE'} "
                 f"wchan={read_wchan(harness_pid) if hst else '-'}")
        try:
            jsize = journal.stat().st_size
        except OSError:
            jsize = -1
        series.append(f"{line} | {hline} | journal={jsize}")
        if st is None or st[0] == "Z":
            if server_dead_at is None:
                server_dead_at = now
                series.append(f"[{now:.3f}] SERVER GONE/ZOMBIE")
                log(f"SERVER DEAD at {now:.3f} "
                    f"(hang start +{now - hang_start:.1f}s)")
            break
        if hst is None or hst[0] == "Z":
            if harness_dead_at is None:
                harness_dead_at = now
                series.append(f"[{now:.3f}] HARNESS ZOMBIE/dead")
                log(f"HARNESS DEAD (observed) at {now:.3f} "
                    f"(hang start +{now - hang_start:.1f}s)")
        if io is not None:
            if last_syscw is not None and io["syscw"] == last_syscw:
                frozen_seconds += 1
            else:
                frozen_seconds = 0
            last_syscw = io["syscw"]
        if frozen_seconds == 8 and freeze_onset_at is None:
            freeze_onset_at = now
            log(f"FREEZE ONSET at {now:.3f} (hang start +{now - hang_start:.1f}s): "
                f"io frozen 8s, state={st[0]}, wchan={wchan}, fds={fds}")
        # journal resumption means the run is alive again: not a hang
        if journal_base >= 0 and jsize > journal_base:
            series.append(f"[{now:.3f}] JOURNAL RESUMED (+{jsize - journal_base}B): "
                          "run is progressing, not a terminal hang")
            log("journal resumed during observation: not a terminal hang")
            Path(hang_dir / "observation-series.txt").write_text("\n".join(series))
            sys.exit(2)
    evidence.append("observation series:\n" + "\n".join(series))
    Path(hang_dir / "observation-series.txt").write_text("\n".join(series))
    log(f"observation done: server_dead={server_dead_at} "
        f"harness_dead={harness_dead_at} freeze_onset={freeze_onset_at}")

    # harness death tail (if it died during observation)
    if harness_dead_at is not None:
        try:
            tail_file(ART / f"hunt-{tag}.log", 100,
                      hang_dir / "harness-death-tail.log")
        except OSError:
            pass

    # --- core stage: SIGSEGV a verifiably alive frozen server --------------
    core_result = "not attempted"
    if stage == "core":
        st = proc_state(hung_pid)
        if st and st[0] not in ("Z",) and "fd" in fd_summary(hung_pid):
            try:
                before = set(glob.glob(f"{cwd}/core*"))
                os.kill(hung_pid, signal.SIGSEGV)
                log("SIGSEGV sent for core dump")
                time.sleep(20)
                cores = [c for c in glob.glob(f"{cwd}/core*")
                         if c not in before]
                if cores:
                    target = hang_dir / f"core-{Path(cores[0]).name}"
                    shutil.move(cores[0], target)
                    core_result = f"core: {target} ({target.stat().st_size} bytes)"
                    log(f"CORE CAPTURED: {target}")
                else:
                    core_result = "no core file appeared"
                    st2 = proc_state(hung_pid)
                    core_result += f"; server state after: {st2[0] if st2 else 'GONE'}"
                    log(core_result)
            except OSError as error:
                core_result = f"SIGSEGV failed: {error}"
        else:
            core_result = f"server not alive for core (state={st[0] if st else 'gone'})"
            log(core_result)
    evidence.append(f"core stage: {core_result}")

    # --- final cleanup ------------------------------------------------------
    for pid, info in servers().items():
        try:
            os.kill(pid, signal.SIGKILL)
        except OSError:
            pass
    if proc_alive(harness_pid):
        try:
            os.kill(harness_pid, signal.SIGKILL)
        except OSError:
            pass
    Path(hang_dir / "hang-evidence.txt").write_text("\n".join(map(str, evidence)))
    log(f"HANG CAPTURED (stage={stage}); evidence in {hang_dir}")
    sys.exit(0)

log("watcher timeout")
sys.exit(1)

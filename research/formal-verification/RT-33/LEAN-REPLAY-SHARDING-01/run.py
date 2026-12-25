"""One bounded collection, direct wait4 status and complete output for every command."""

from hashlib import sha256
import gzip, json, os, platform, resource, shutil, signal, subprocess, sys, tempfile, time, traceback
from pathlib import Path
from probe import generate

HERE = Path(__file__).resolve().parent
PREV = HERE.parent / "LRAT-PARSER-CORRESPONDENCE-01/raw.json.gz"
REF = json.load(gzip.open(PREV))
ORDER = "Ordered Trace Strict Wire Dimacs Guards Bridge Main".split()
TOOLS = [
    "bin/lean",
    "bin/leanc",
    "bin/leanchecker",
    "bin/lean4lean",
    "lib/lean/libleanshared.so",
    "src/lean/LeanChecker.lean",
    "src/lean/Lean/Replay.lean",
]
CG = Path("/sys/fs/cgroup")


def sha(f):
    with f.open("rb") as stream:
        import hashlib

        return hashlib.file_digest(stream, "sha256").hexdigest()


def events():
    return {k: int(v) for k, v in (line.split() for line in (CG / "memory.events").read_text().splitlines())}


def objects(d):
    return {f.name: sha(f) for f in sorted(d.glob("*.olean*"))}


def check(row):
    if row["return"] != 0 or row["stop"]:
        raise RuntimeError(row["label"] + " " + row["stderr"][-240:] + row["stdout"][-240:])
    return row


def invoke(d, label, argv, large=False, one=False):
    env = {k: v for k, v in os.environ.items() if not k.startswith("LEAN")}
    env.update(LEAN_PATH=str(d), PATH=str(T / "bin") + ":" + env["PATH"])
    stack = 65536 if large else 8192
    if large:
        env["LEAN_STACK_SIZE_KB"] = "65536"
    if one:
        env["LEAN_NUM_THREADS"] = "1"

    def limits():
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        resource.setrlimit(resource.RLIMIT_STACK, (stack * 1024, stack * 1024))

    row = dict(label=label, argv=argv, stack_KiB=stack, one=one, before=objects(d), events=events())
    log["rows"].append(row)
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        start = time.monotonic()
        child = subprocess.Popen(
            argv, cwd=d, env=env, stdout=out, stderr=err, preexec_fn=limits, start_new_session=True
        )
        pid = child.pid
        tasks = rss = 0
        reason = None
        while True:
            done, status, usage = os.wait4(pid, os.WNOHANG)
            if done:
                break
            try:
                for line in Path(f"/proc/{pid}/status").read_text().splitlines():
                    if line.startswith("Threads:"):
                        tasks = max(tasks, int(line.split()[1]))
                    if line.startswith("VmRSS:"):
                        rss = max(rss, int(line.split()[1]))
            except (FileNotFoundError, ProcessLookupError):
                pass
            if reason is None:
                if rss > 6 * 1024**2:
                    reason = "rss"
                if time.monotonic() - start > (240 if "--fresh" in argv else 90):
                    reason = "deadline"
                if time.monotonic() - begin > 1800:
                    reason = "total"
                if reason:
                    os.killpg(pid, signal.SIGKILL)
            time.sleep(0.02)
        child.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        err.seek(0)
        row.update(
            {"return": child.returncode},
            signal=signal.Signals(-child.returncode).name if child.returncode < 0 else None,
            elapsed=time.monotonic() - start,
            peak_KiB=usage.ru_maxrss,
            status=status,
            threads=tasks,
            stop=reason,
            stdout=out.read().decode(errors="replace"),
            stderr=err.read().decode(errors="replace"),
            after=objects(d),
            events_after=events(),
        )
        print(label, child.returncode, reason, round(row["elapsed"], 2), usage.ru_maxrss, flush=True)
        if reason == "total":
            raise TimeoutError()
        return row


def build(d):
    d.mkdir()
    for m in ORDER:
        info = REF["modules"][m]
        f = d / (m + ".lean")
        shutil.copyfile(HERE.parents[3] / info["path"], f)
        assert sha(f) == info["sha256"]
        row = check(
            invoke(
                d,
                d.name + "-" + m,
                ["lean", "-DwarningAsError=true", "-o", m + ".olean", "-c", m + ".c", f.name],
            )
        )
        row.update(c=sha(d / (m + ".c")), source=sha(f))
        assert row["c"] == info["c"] and row["stdout"] == info["log"] and not row["stderr"]
    return objects(d)


def inventory(d):
    row = check(invoke(d, "inventory", ["lean", "--run", str(HERE / "Inventory.lean"), *ORDER]))
    entries = [json.loads(s) for s in row["stdout"].splitlines()]
    paths = {}
    for e in entries:
        name = e["name"]
        if name in ORDER:
            continue
        base = Path(*name.split("."))
        for suffix in [".olean", ".olean.server", ".olean.private"]:
            relative = str(base) + suffix
            f = T / "lib/lean" / relative
            if f.exists():
                paths[relative] = sha(f)
        assert str(base) + ".olean" in paths, name
    log["imports"] = paths


def replay(d, label, names, tool="leanchecker", fresh=False, **opts):
    args = [tool, "-v"] + (["--fresh"] if fresh else []) + names
    row = invoke(d, label, args, **opts)
    assert row["before"] == row["after"]
    return row


def altered(d, temp):
    for key in ["source", "dependency", "axiom", "final"]:
        lab = temp / key
        shutil.copytree(d, lab)
        if key == "dependency":
            (lab / "Guards.olean").unlink()
        else:
            f = lab / "Bridge.lean"
            text = f.read_text()
            if key == "source":
                text += "\n-- altered source only\n"
            else:
                pre, stmt = text.split("theorem decoder_history", 1)
                if key == "axiom":
                    text = (
                        pre
                        + "axiom injected : False\ntheorem decoder_history"
                        + stmt.split(":= by")[0]
                        + ":= by exact False.elim injected\n"
                    )
                else:
                    text = pre + "theorem decoder_history : True := by trivial\n"
                text += "#print axioms decoder_history\nend Bridge\n"
            f.write_text(text)
        row = invoke(
            lab,
            "change-" + key,
            ["lean", "-DwarningAsError=true", "-o", "Bridge.olean", "-c", "Bridge.c", "Bridge.lean"],
        )
        row["source"] = sha(lab / "Bridge.lean")
        if row["return"] == 0:
            row["c"] = sha(lab / "Bridge.c")
            replay(lab, "altered-" + key, ["Bridge"])


def collect(tmp):
    d = tmp / "A"
    version = check(invoke(tmp, "version", ["lean", "--version"]))
    assert "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9" in version["stdout"]
    log["A"] = build(d)
    inventory(d)
    replay(d, "all", ORDER)
    replay(d, "reverse", ORDER[::-1])
    replay(d, "larger", ORDER, large=True)
    replay(d, "one", ORDER, large=True, one=True)
    for m in ORDER:
        replay(d, "single-" + m, [m], large=True)
    for n in range(2, len(ORDER) + 1):
        prefix = ORDER[:n]
        if replay(d, f"prefix-{n}", prefix)["return"] != 0:
            break
    log["boundary"] = prefix
    replay(d, "repeat", prefix)
    replay(d, "opposite", prefix[::-1])
    tiny = tmp / "tiny"
    tiny.mkdir()
    for m, s in {
        "SmallA": "theorem a : True := True.intro",
        "SmallB": "import SmallA\ntheorem b : True := a",
        "SmallC": "theorem c : True := True.intro",
    }.items():
        (tiny / (m + ".lean")).write_text(s + "\n")
        check(invoke(tiny, "compile-" + m, ["lean", "-o", m + ".olean", m + ".lean"]))
        replay(tiny, "tiny-" + m, [m])
    for other in ["SmallB", "SmallC"]:
        names = ["SmallA", other]
        replay(tiny, "pair-" + other, names)
        replay(tiny, "rev-" + other, names[::-1])
    (tmp / "Probe.lean").write_text(generate(T))
    check(invoke(tmp, "compile-probe", ["lean", "-DwarningAsError=true", "-c", "Probe.c", "Probe.lean"]))
    check(invoke(tmp, "link", ["leanc", "-O2", "Probe.c", "-o", "probe"]))
    log["probe"] = {f: sha(tmp / f) for f in ["Probe.lean", "Probe.c", "probe"]}
    for tag, names in [("boundary", prefix), ("full", ORDER)]:
        for dispatch in ["serial", "task"]:
            for cleanup in ["release", "retain"]:
                invoke(d, "-".join([tag, dispatch, cleanup]), ["../probe", dispatch, cleanup, *names])
    log["B"] = build(tmp / "B")
    replay(d, "fresh", ["Main"], fresh=True, large=True)
    for m in ORDER:
        replay(d, "alternate-" + m, [m], "lean4lean", large=True)
    replay(d, "alternate-fresh", ["Main"], "lean4lean", fresh=True, large=True)
    altered(d, tmp)
    assert objects(d) == log["A"]


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Assertions required")
    T = Path(sys.argv[1]).resolve()
    out = Path(sys.argv[2])
    assert not out.exists()
    begin = time.monotonic()
    log = dict(
        rows=[],
        tools={f: sha(T / f) for f in TOOLS},
        host=platform.platform(),
        head=subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        inputs={f: sha(HERE / f) for f in ["Inventory.lean", "probe.py", "run.py", "protocol.md"]},
        previous=sha(PREV),
        memory_max=(CG / "memory.max").read_text().strip(),
        cpu=(CG / "cpu.max").read_text().strip(),
    )
    assert log["tools"]["bin/lean"] == REF["pins"]["lean"]
    try:
        with tempfile.TemporaryDirectory() as work:
            collect(Path(work))
    except BaseException:
        log["failure"] = traceback.format_exc()
        raise
    finally:
        log["elapsed"] = time.monotonic() - begin
        out.write_bytes(gzip.compress(json.dumps(log, sort_keys=True).encode(), mtime=0))

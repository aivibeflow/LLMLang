"""Post hoc controls only. Replay exactly the successful path via shards.py."""

from pathlib import Path
import json, gzip, sys, tempfile, time, traceback
import run as r
from audit import load


def collect(tmp):
    work = tmp / "A"
    baseline = load(r.HERE / "raw.json.gz")
    log["A"] = r.build(work)
    assert log["A"] == baseline["A"]
    (tmp / "Probe.lean").write_text(r.generate(r.T))
    r.check(r.invoke(tmp, "compile-probe", ["lean", "-DwarningAsError=true", "-c", "Probe.c", "Probe.lean"]))
    r.check(r.invoke(tmp, "link", ["leanc", "-O2", "Probe.c", "-o", "probe"]))
    log["probe"] = {k: r.sha(tmp / k) for k in baseline["probe"]}
    for dispatch in ["serial", "task"]:
        for cleanup in ["release", "retain"]:
            r.invoke(
                work,
                dispatch + "-" + cleanup,
                ["../probe", dispatch, cleanup, "Trace", "Ordered"],
                large=True,
                one=True,
            )
    f = work / "Bridge.lean"
    pre, stmt = f.read_text().split("theorem decoder_history", 1)
    f.write_text(pre + "axiom injected : False\ntheorem decoder_history" + stmt.split(":= by")[0] + """:= by
  have _inputs := And.intro parsed checked
  exact False.elim injected
#print axioms decoder_history
end Bridge
""")
    row = r.invoke(
        work,
        "injected",
        ["lean", "-DwarningAsError=true", "-o", "Bridge.olean", "-c", "Bridge.c", "Bridge.lean"],
    )
    row["source"] = r.sha(f)
    if row["return"] == 0:
        row["c"] = r.sha(work / "Bridge.c")
        r.replay(work, "injected-replay", ["Bridge"], large=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Assertions required")
    r.T = Path(sys.argv[1]).resolve()
    out = Path(sys.argv[2])
    assert not out.exists()
    r.begin = time.monotonic()
    log = r.log = dict(
        rows=[],
        head=r.subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        tools={k: r.sha(r.T / k) for k in r.TOOLS},
    )
    try:
        with tempfile.TemporaryDirectory() as tmp:
            collect(Path(tmp))
    except BaseException:
        log["failure"] = traceback.format_exc()
        raise
    finally:
        log["elapsed"] = time.monotonic() - r.begin
        out.write_bytes(gzip.compress(json.dumps(log, sort_keys=True).encode(), mtime=0))

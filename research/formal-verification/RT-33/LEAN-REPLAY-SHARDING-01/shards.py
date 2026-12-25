"""Fail-closed replay of the exact isolated targets and fresh Main import closure."""

import gzip, json, sys, tempfile, time, traceback
from pathlib import Path
import run as r
from audit import coverage, index, load, sha, REF


def replay(work, prior):
    expected = index(prior)
    targets = r.log["A"] = r.build(work)
    if targets != prior["A"]:
        raise ValueError("changed compiled objects")
    r.inventory(work)
    if r.log["imports"] != prior["imports"]:
        raise ValueError("changed imported library")
    rows = index(r.log)
    if rows["inventory"]["stdout"] != expected["inventory"]["stdout"]:
        raise ValueError("changed declaration closure")
    for m in r.ORDER:
        r.check(r.replay(work, "single-" + m, [m], large=True))
    coverage(r.log)
    result = r.check(r.replay(work, "fresh", ["Main"], fresh=True, large=True))
    if result["stdout"] != "replaying Main with --fresh\n" or result["stderr"]:
        raise ValueError("unexpected fresh replay output")
    if r.objects(work) != targets:
        raise ValueError("changed local objects")
    if any(r.sha(r.T / "lib/lean" / k) != v for k, v in r.log["imports"].items()):
        raise ValueError("changed library after checks")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("assertions required")
    r.T = Path(sys.argv[1]).resolve()
    prior = load(r.HERE / "raw.json.gz")
    out = Path(sys.argv[2])
    if out.exists():
        sys.exit("choose a fresh receipt path")
    r.begin = time.monotonic()
    r.log = dict(
        rows=[], inputs=prior["inputs"], previous=sha(REF), tools={f: r.sha(r.T / f) for f in r.TOOLS}
    )
    try:
        if r.log["tools"] != prior["tools"]:
            raise ValueError("changed release")
        with tempfile.TemporaryDirectory() as base:
            replay(Path(base) / "A", prior)
    except BaseException:
        r.log["failure"] = traceback.format_exc()
        raise
    finally:
        r.log["elapsed"] = time.monotonic() - r.begin
        out.write_bytes(gzip.compress(json.dumps(r.log, sort_keys=True).encode(), mtime=0))

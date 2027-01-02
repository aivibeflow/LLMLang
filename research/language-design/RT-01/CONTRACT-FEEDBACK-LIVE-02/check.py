"""Check archived scoring, reject altered evidence and optionally compare a clean replay."""
from copy import deepcopy
from pathlib import Path
import sys

from assess import F, P, assess, load


def normalized(records):
    # Local catalog identities, host and timings are not model observations.
    def strip(obj):
        if isinstance(obj,dict):
            return {k:strip(v) for k,v in obj.items() if k not in ("workspace","snapshot","ns","host","cpu")}
        if isinstance(obj,list):
            return list(map(strip,obj))
        return obj
    return strip(records)


def negative_checks(task,records):
    def omit(r):
        del r["A-first"]

    def duplicate(r):
        r["mutations"].append(r["mutations"][0])

    def stale(r):
        r["C-final"]["initial"]["primary"]["revision"] += 1

    def swap(r):
        r["D-final"]["initial"]["primary"] = r["E-final"]["initial"]["primary"]

    def flip(r):
        r["D-final"]["initial"]["primary"].update(status="REJECTED",verified=False)

    def wrong_source(r):
        r["F0-first"]["freeze"]["canonicalBody"] = "{ return 1; }"

    def leak(r):
        r["A-final"]["feedback"] = r["C-final"]["feedback"]

    for corrupt in (omit,duplicate,stale,swap,flip,wrong_source,leak):
        fake = deepcopy(records)
        corrupt(fake)
        try:
            assess(task,fake)
        except (KeyError,AssertionError):
            continue
        raise ValueError(corrupt.__name__)


root = Path(__file__).resolve().parent
for task in F["tasks"]:
    original = load(root/task)
    assess(task,original)
    negative_checks(task,original)
    if len(sys.argv)>1:
        fresh = load(Path(sys.argv[1])/task)
        assess(task,fresh)
        a,b = normalized(original),normalized(fresh)
        assert a == b, [k for k in a if a[k] != b[k]]
    print(task,"passed")

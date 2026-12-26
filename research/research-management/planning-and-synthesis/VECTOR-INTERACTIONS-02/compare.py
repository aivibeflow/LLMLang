"""Compare independently validated raw runs, separating byte identity from behavior."""
import gzip
import json
from pathlib import Path
import sys
from validate import validate, mutations


def compare(files):
    """Report recovery agreement and measured costs for exactly two complete runs."""
    first, second = [json.loads(gzip.decompress(Path(path).read_bytes())) for path in files]
    a,b = validate(first),validate(second)
    assert list(mutations(first))==list(mutations(second))
    assert first["hashes"]==second["hashes"]
    assert first["bpl"]==second["bpl"]
    for key in a.keys()-{"subjects","wall_ns","peak_child_KiB"}:
        assert a[key]==b[key]
    equal = {}
    for key,x in first["subjects"].items():
        y = second["subjects"][key]
        assert x["candidate"]==y["candidate"]
        matches = []
        for left,right in zip(x["artifacts"],y["artifacts"],strict=True):
            assert left["actions"][-1]["stdout"]==right["actions"][-1]["stdout"]
            matches.append(left["pins"]["artifact"]==right["pins"]["artifact"])
        equal[key]=matches
    return dict(same_library_bytes=equal,wall_ns=[a["wall_ns"],b["wall_ns"]],
                total_ns=a["wall_ns"]+b["wall_ns"]+764000000,
                peak_child_KiB=[a["peak_child_KiB"],b["peak_child_KiB"]])


if __name__=="__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    print(json.dumps(compare(sys.argv[1:]),indent=2))

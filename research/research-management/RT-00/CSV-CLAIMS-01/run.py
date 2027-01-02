"""Partition pinned tables by exact output disagreement, without producer execution."""
import gzip
import hashlib
import json
from pathlib import Path
import subprocess

if not __debug__:
    raise RuntimeError("checks required")
pins = json.loads(Path(__file__).with_name("pins.json").read_bytes())
sha = hashlib.sha256


def blob(oid):
    return subprocess.check_output(["git", "--no-lazy-fetch", "cat-file", "blob", oid])


def census(task, study):
    directory = study["folder"] + "/"
    receipt = json.loads(blob(study["inputs"][directory + "evidence.json"]))
    streams = {}
    digests = {}
    for path, oid in pins["tables"].items():
        if not path.startswith(directory):
            continue
        name = path.split("/")[-1][:-7]
        packed = blob(oid)
        raw = gzip.decompress(packed)
        h = sha(raw).hexdigest()
        if name in ("input", "inputs"):
            assert receipt["input_sha256"] == h
        elif task == "T07":
            for opt in ("False", "True"):
                assert receipt["runs"][name]["native"][opt]["sha256"] == h
        elif task == "T08":
            assert receipt["variants"][name]["row_sha256"] == h
        else:
            assert receipt["outcomes" if task == "T10" else "results"][name]["sha256"] == h
        assert raw.endswith(b"\n")
        digests[name] = [oid, sha(packed).hexdigest(), h]
        streams[name] = raw.splitlines()
    source = streams.pop("inputs" if task == "T08" else "input", None)
    reference = streams.pop("reference")
    assert (source is None) == (task == "T07")
    groups = {}
    for label, other in streams.items():
        buckets = {}
        for i, (x, y, z) in enumerate(zip(source or reference, reference, other, strict=True), 1):
            a, b, c = (s.split(b",") for s in (x, y, z))
            if source is None:
                assert a[:6] == c[:6]
                a, b, c = a[:6], b[6:], c[6:]
            shape, = (s for s in study["shapes"] if s[:2] == [len(a), len(b)])
            assert len(b) == len(c)
            key = str(len(a)) + "/" + ",".join(str(k) for k, (u, v) in
                                                 enumerate(zip(b, c), 1) if u != v)
            if key not in buckets:
                buckets[key] = [0, i, sha(), [list(map(int, row)) for row in (a, b, c)]]
            item = buckets[key]
            item[0] += 1
            item[2].update(i.to_bytes(8, "big"))
        groups[label] = {k: [n, first, h.hexdigest(), witness]
                         for k, (n, first, h, witness) in buckets.items()}
    return dict(number=study["number"], hashes=digests, rows=len(reference), claims=groups)


print(json.dumps({t: census(t, s) for t, s in pins["studies"].items()}, sort_keys=True))

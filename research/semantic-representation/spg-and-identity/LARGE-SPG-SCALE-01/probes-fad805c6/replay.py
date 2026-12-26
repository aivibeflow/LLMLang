"""Validate exact public projections against the prior checked workload and compare timings."""
import gzip
import json
from pathlib import Path
from statistics import median
import sys

PRIOR = Path(__file__).resolve().parent.parent/"reachable-1fdbc716"
sys.path.insert(0,str(PRIOR))
from check import check

LABELS = ("a1","b1","b2","a2")
VERSION = "backend-detail/Boogie version"
VALIDATE = "backend-detail/validate Boogie probe inputs"


def collect(root):
    return {name:[json.loads((root/f"{name}.{ext}").read_text()) for ext in ("json","extra")]
            for name in LABELS}


def project(row):
    return {k:v for k,v in row.items() if k not in ("before","after","wall_ns","events")}


def verify(runs):
    prior = json.loads(gzip.decompress((PRIOR/"raw.json.gz").read_bytes()))["b3"]
    reference = check(prior)
    assert runs["a1"][0]["binary"] != runs["b1"][0]["binary"]
    all_rows = {}
    for name in LABELS:
        ordinary, extra = runs[name]
        assert ordinary["binary"] == extra["binary"] == runs[name[0]+"1"][0]["binary"]
        assert ordinary["ids"] == prior["ids"]
        assert len(ordinary["records"]) == len(reference)
        for stage,row in zip(reference,ordinary["records"],strict=True):
            assert project(row) == reference[stage], (name,stage)
        assert len(extra["records"]) == 6
        assert [project(r) for r in extra["records"]] == [project(r) for r in runs["a1"][1]["records"]]
        cert = extra["records"][:3]
        assert len({r["certificate"] for r in cert}) == 1
        assert [r["cache"]["certificates"] for r in cert] == [
            {"generated":1,"replayed":0},{"generated":0,"replayed":1},{"generated":0,"replayed":1}]
        assert all(r["cache"]["verification_runs"]["certificates_rechecked"] == 1 for r in cert[1:])
        for i,r in enumerate(extra["records"][3:]):
            assert r["cache"]["verdicts"] == ({"hits":8,"misses":99} if not i else {"hits":107,"misses":0})
            if i<2:
                assert r["status"] == "VERIFIED" and len(set(r["closure"])) == 107
                assert len(r["selection"]) == 112 and len({e[0] for e in r["selection"]}) == 8
        rows = ordinary["records"]+extra["records"]
        all_rows[name] = {r["stage"]:r for r in rows}
        assert len(all_rows[name]) == len(rows)
        for r in rows:
            stage = r["stage"]
            if stage in ("generated","replayed","commit"):
                continue
            events = r["events"]
            counts = {k:n for k,(n,_) in events.items() if k not in (VERSION,VALIDATE)}
            base = all_rows["a1"][stage]["events"]
            assert counts == {k:n for k,(n,_) in base.items() if k not in (VERSION,VALIDATE)}, (name,stage)
            probes = counts.get("backend-detail/Z3 version",0)
            scoped = name.startswith("b") and r["op"] != "import_package"
            assert events.get(VERSION,[0])[0] == (1 if scoped else probes)
            assert events.get(VALIDATE,[0])[0] == (1+probes if scoped else 0)
            assert all(n>0 and elapsed>0 for n,elapsed in events.values())
    return all_rows


def compare(runs):
    records = verify(runs)
    def line(label, get):
        a,b = [[get(records[arm+str(i)]) for i in (1,2)] for arm in "ab"]
        print(f"| {label} | {median(a):.3f} | {median(b):.3f} | {b[0]-a[0]:+.3f} | {b[1]-a[1]:+.3f} |")
    print("# U135 request-scoped probe observations\n")
    print("| Request | A | B | B1 − A1 | B2 − A2 |\n|---|---:|---:|---:|---:|")
    for k in records["a1"]:
        line(k,lambda rs:rs[k]["wall_ns"]/1e6)
    for label, stages in [("Ordinary",list(records["a1"])[:25]),("Wide",list(records["a1"])[-3:]),
                          ("Certificate",["generated","replayed","commit"])]:
        line(label+" total",lambda rs:sum(rs[k]["wall_ns"] for k in stages)/1e6)
        line(label+" largest sampled RSS (KiB)",lambda rs:max(rs[k]["after"]["VmRSS"] for k in stages))
        if label!="Certificate":
            line(label+" Boogie version count",lambda rs:sum(rs[k]["events"].get(VERSION,[0])[0] for k in stages))
    print("\n| Nested interval | A | B | B1 − A1 | B2 − A2 |\n|---|---:|---:|---:|---:|")
    for k in ("providers.again","consumer.first","consumer.again","consumer.commit","repin.first",
              "wide.first","wide.again","wide.commit"):
        for event in (VERSION,VALIDATE,"backend-detail/Z3 version","backend-detail/fingerprint Boogie toolchain",
                      "backend-detail/derive Boogie keys and restore receipts","generator/workspace obligations",
                      "generator/Boogie function obligations","solver/Boogie and Z3"):
            if event in records["b1"][k]["events"]:
                line(k+" "+event.split("/",1)[1], lambda rs:rs[k]["events"].get(event,[0,0])[1]/1e6)


if __name__ == "__main__":
    path = Path(sys.argv[1])
    if path.is_dir():
        runs = collect(path)
        compare(runs)
        Path(sys.argv[2]).write_bytes(gzip.compress(json.dumps(runs).encode(),mtime=0))
    else:
        compare(json.loads(gzip.decompress(path.read_bytes())))

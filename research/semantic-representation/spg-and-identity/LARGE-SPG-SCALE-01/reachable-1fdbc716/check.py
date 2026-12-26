"""Replay identities and stage counts, then summarize matched pairs."""
from pathlib import Path
import gzip
import json
import sys
from statistics import median


def collect(directory):
    runs = {}
    for suffix in ("a1","b1","b2","a2","a3","b3"):
        data = json.loads((directory/f"{suffix}.json").read_text())
        for treatment in ("named","semantic"):
            data[treatment] = [json.loads(line) for line in (directory/f"{suffix}.{treatment}").read_text().splitlines()]
        runs[suffix] = data
    return runs


def check(data):
    ids = data["ids"]
    table = {r["stage"]: r for r in data["records"]}
    assert len(table) == len(data["records"]) == 25
    first = table["consumer.first"]
    closure = set(first["closure"])
    assert len(closure) == 101 and ids["main"] in closure
    assert set(ids["providers"]) == {e[0] for e in first["selection"]} <= closure
    assert len(first["selection"]) == len({e[3] for e in first["selection"]}) == 28
    assert len({e[2] for e in first["selection"]}) == 2
    changed = table["repin.first"]
    assert set(changed["closure"])-closure == {ids["replacement"]}
    assert len(closure-set(changed["closure"])) == 1
    assert {e[0] for e in changed["selection"]} == set(changed["closure"]) & set(ids["providers"]+[ids["replacement"]])
    assert {e[1] for e in first["selection"]} == {e[1] for e in changed["selection"]}
    assert len({e[2] for e in changed["selection"]}-{e[2] for e in first["selection"]}) == 1
    assert not {e[3] for e in first["selection"]} & {e[3] for e in changed["selection"]}
    for stage in ("consumer","repin","reopen","clean0","clean1"):
        expected = changed if stage == "repin" else first
        for suffix in ("first","again","commit"):
            row = table[stage+"."+suffix]
            assert row["cache"]["certificates"] == {"generated":0,"replayed":0}
            assert not row["cache"]["verification_runs"]["certificates_rechecked"]
            cold = suffix == "first" and stage in ("consumer","clean0","clean1")
            assert row["cache"]["verdicts"] == ({"hits":2,"misses":99} if cold else {"hits":101,"misses":0})
            assert ("solver/Boogie and Z3" in row["events"]) == cold
            if suffix != "first":
                assert row["cache"]["generation"]["misses"] == 0
                assert not any(k.startswith("generator/") for k in row["events"])
            if suffix == "commit":
                assert row["version"] == table["consumer.commit"]["version"]
            else:
                assert row["status"] == "VERIFIED" and row["checks"] == 99
                assert row["closure"] == expected["closure"] and row["selection"] == expected["selection"]
                assert row["source"] == first["source"] and row["tools"] == first["tools"]
                assert row["reused"] == (0 if cold else 198)
    assert table["changed.first"]["cache"]["verdicts"] == {"hits":2,"misses":1}
    assert table["changed.commit"]["version"] != table["providers.commit"]["version"]
    for treatment in ("semantic","named"):
        assert [row["window"] for row in data[treatment]] == list(range(6))
    return {name:{k:v for k,v in r.items() if k not in ("wall_ns","before","after","events")}
            for name,r in table.items()}


def summarize(runs):
    assert len(runs) == 6
    baseline = check(runs["a1"])
    for name, data in runs.items():
        assert data["binary"] == runs[name[0]+"1"]["binary"]
        assert data["ids"] == runs["a1"]["ids"]
        observed = check(data)
        for stage in baseline:
            assert observed[stage] == baseline[stage], (name, stage)
    def paired(label, get):
        a,b = [[get(runs[k+str(n)]) for n in range(1,4)] for k in "ab"]
        print(f"| {label} | {median(a):.3f} | {median(b):.3f} | {median(y-x for x,y in zip(a,b)):+.3f} |")
    print("# U135 reachable graph stage observations\n")
    print("| Stage | A | B | Paired B − A |\n|---|---:|---:|---:|")
    for i,stage in enumerate(baseline):
        paired(stage, lambda d:d["records"][i]["wall_ns"]/1e6)
    paired("All measured requests", lambda d:sum(r["wall_ns"] for r in d["records"])/1e6)
    paired("Largest sampled daemon RSS (KiB)",lambda d:max(r["after"]["VmRSS"] for r in d["records"]))
    for treatment in ("named","semantic"):
        paired(treatment+" 60 rebuilds",lambda d:sum(w["ns"] for w in d[treatment])/1e6)
        paired(treatment+" RSS growth (KiB)",lambda d:d[treatment][-1]["rss_kib"]-d[treatment][0]["initial_kib"])
    print("\n| Stage and nested event | A | B | Paired B − A |\n|---|---:|---:|---:|")
    for i in (3,4,5,12,17):
        stage = runs["a1"]["records"][i]
        for ev in stage["events"]:
            paired(stage["stage"]+" "+ev,lambda d:d["records"][i]["events"][ev][1]/1e6)


if __name__ == "__main__":
    source = Path(sys.argv[1])
    if source.is_dir():
        runs = collect(source)
        summarize(runs)
        Path(sys.argv[2]).write_bytes(gzip.compress(json.dumps(runs).encode(),mtime=0))
    else:
        summarize(json.loads(gzip.decompress(source.read_bytes())))

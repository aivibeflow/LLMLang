"""Independent roster, action encoding, delivery and policy oracle. Python 3.11."""
import copy, gzip, hashlib, json, sys, tomllib
from pathlib import Path

here = Path(__file__).resolve().parent
fixture = json.loads((here.parent/"STATIC-IMPORT-CONTRACT-01/fixture.json").read_bytes())
order = tomllib.loads((here.parents[3]/"language-components.toml").read_text())["components"]
cases = "prime contract header tool locale".split()


def sha(b):
    return hashlib.sha256(b).hexdigest()


def encode(v):
    # Separate recursive implementation for the ASCII fixture with primitive leaves.
    if isinstance(v, dict):
        return "{" + ",".join(encode(k)+":"+encode(v[k]) for k in sorted(v)) + "}"
    if isinstance(v, list):
        return "[" + ",".join(map(encode,v)) + "]"
    return json.dumps(v)


def check(d):
    rows = d["rows"]
    assert d["registry"] == order and len(rows) == 10
    files, keys = [], []
    for i,r in enumerate(rows):
        case = cases[i//2]
        version = "2" if case=="contract" else "1"
        assert (r["case"],r["coordinate"],r["role"]) == (case,version,["candidate","fresh"][i%2])
        s = d["subjects"][version]
        caller = next(f for f in s["consumer_tables"]["functions"] if f["implHash"]==s["caller"])
        body = fixture["consumerBody"]["canonicalBody"].replace("{implementation}",s["ids"]["supply"])
        assert caller["canonicalBody"]["source"] == body.replace("{requiredContract}",s["ids"]["required"])
        request = dict(fixture["build"],snapshot_id=s["consumer"]["snapshot_id"])
        resp = r["response"]
        assert request==r["request"] and request["snapshot_id"]==resp["snapshot_id"]
        assert resp["verification_status"]=="unchecked" and not r["proof"]
        assert list(resp["native_imports"].values()) == [dict(abi="linux-x86_64-sysv",
               library="rtprobe", linkage="static_archive", symbol="transform")]
        assert r["probe"]["exit"]==0 and int(r["probe"]["stdout"])==41
        assert int(r["second"]) == (16 if case=="header" else 8)
        cap = r["capture"]
        assert sha(cap["source"].encode()) == r["sources"][0]["sha256"]
        driver = (here/"driver.py").read_bytes() + (b"# alternate\n" if case=="tool" else b"")
        assert driver == r["driver"].encode()
        args = cap["args"]
        lib, = [n for n in cap["staged"] if n.startswith("lib")]
        assert cap["cwd"]+"/"+lib in r["opened"] and cap["cwd"]+"/package.rs" in r["opened"]
        assert any('execve("/usr/bin/ld"' in line and lib[3:-2] in line for line in r["execs"])
        assert "/usr/bin/ld" in r["external"] and args[0] in d["tools"]
        assert all(p in r["opened"] or any('"'+p+'"' in line for line in r["execs"]) for p in r["external"])
        argv = [args[0], "--edition=2021","--target","x86_64-unknown-linux-gnu","--crate-name",
                "llmlang_native","--crate-type","cdylib","-C","overflow-checks=yes","-C",
                "target-cpu=x86-64","-L","$STAGE","-l","static="+lib[3:-2],"-C","link-arg=-Wl,-z,defs",
                "-C","panic=abort","-C","relocation-model=pic","-C","opt-level=3","-o","$OUT","$STAGE/package.rs"]
        assert args==[a.replace("$STAGE",cap["cwd"]).replace("$OUT",args[-2]) for a in argv]
        c = r["c"]
        assert set(c)=={"$C/delta.h","$C/rtprobe.c","/usr/include/stdc-predef.h"}
        assert all(p.split("/")[-1] in r["deps"] for p in c)
        assert c["$C/delta.h"]==sha(b"#define DELTA 9\n" if case=="header" else b"#define DELTA 1\n")
        assert c["$C/rtprobe.c"]==sha(b'#include "delta.h"\nint transform(int x){return x+DELTA;}\n')
        env = dict(PATH="/usr/bin:/bin", LC_ALL="C.UTF-8" if case=="locale" else "C")
        assert cap["env"]==env
        expected = dict(registry=order, request=request, packages=d["packages"][version],
                        tools=d["tools"], host=d["host"], env=env, driver=sha(driver),
                        abi="linux-x86_64-sysv", argv=argv, external=r["external"], c=c,
                        archive=sha(bytes.fromhex(r["archive"])), source=sha(cap["source"].encode()),
                        staged={k:sha(bytes.fromhex(v)) for k,v in cap["staged"].items()})
        keys.append(sha(encode(expected).encode()))
        assert keys[-1]==r["key"] and sha(encode(request).encode())==r["weak"]
        files.append({k:v["sha256"] for k,v in r["files"].items()})
        assert files[-1]["header"] == sha(r["header_text"].encode())
        if "writes" in d:
            assert files[-1]==r["independent"]
        if i%2:
            assert keys[-1]==keys[-2] and files[-1]==files[-2]
        assert (files[-1]==files[0]) == (case!="header")
    assert len(set(keys))==5 and len({r["weak"] for r in rows})==2
    if "writes" in d:
        assert d["writes"]==[dict(subject=keys[i], inventory=files[j], writer=w, accepted=a)
                             for i,j,w,a in [(0,0,"local",True),(4,4,"revoked",False),(0,4,"revoked",False)]]
    names = cases+"reverse generation writer reader overwrite missing foreign corrupt subject after".split()
    for j,(n,x) in enumerate(zip(names,d["checks"],strict=True)):
        i = 2*j+1 if j<5 else 1
        assert x["name"]==n and x["index"]==i and x["requested"]==keys[i]
        assert x["received"]==(order[::-1] if n=="reverse" else order)
        assert x["subject"]==keys[2 if n=="subject" else 0]
        assert x["reader"]==("revoked" if n=="reader" else "local")
        assert x["writers"]==([] if n=="writer" else ["local"]) and x["epoch"]==1+(n=="generation")
        offered = files[0].copy()
        if n=="missing": del offered["header"]
        if n=="foreign": offered["artifact"]=files[4]["artifact"]
        if n=="corrupt": offered["header"]=sha(rows[0]["header_text"].encode()+b"!")
        assert offered==x["offered"]
        decision = ("hit" if j in (0,9,14) else "miss" if j<5 else "deny" if j<9 else "reject")
        assert decision==x["result"] and x["weak_equal"]==(files[0]==files[i])
        assert x["returned"]==(files[i] if decision=="hit" else None)
        assert x["exact"] is (True if decision=="hit" else None)


for path in sys.argv[1:]:
    d = json.load(gzip.open(path))
    check(d)
    for fault in range(5):
        bad = copy.deepcopy(d)
        if fault==0: bad["rows"].pop()
        if fault==1: bad["rows"][1]=bad["rows"][0]
        if fault==2: bad["checks"][0]["returned"]=bad["checks"][2]["offered"] | {"artifact":d["rows"][4]["files"]["artifact"]["sha256"]}
        if fault==3: bad["rows"][0]["request"]["snapshot_id"]="wrong"
        if fault==4: bad["checks"][0]["result"]="deny"
        try: check(bad)
        except AssertionError: continue
        raise ValueError(fault)
    print(Path(path).name, "elapsed ms",round(d["elapsed_ns"]/1e6,2))
    for c in cases:
        pair = [r for r in d["rows"] if r["case"]==c]
        print(c, *[round(sum(r[k] for r in pair)/1e6,2) for k in ("prep_ns","wall_ns","total_ns")])
    print("lookup us", *[round(x["ns"]/1000,2) for x in d["checks"]])
    assert len({len(r["external"]) for r in d["rows"]})==1
    print("external files per action",len(d["rows"][0]["external"]))
    print("RPC pair totals, one # per 100 ms (nearest)")
    for c in cases:
        print(f"{c:9}", "#" * round(sum(r["wall_ns"] for r in d["rows"] if r["case"]==c)/1e8))

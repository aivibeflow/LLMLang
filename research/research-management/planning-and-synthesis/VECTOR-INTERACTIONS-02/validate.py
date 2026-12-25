"""Reconstruct identities and observations independently from the finite domain."""
import csv
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import sys

D = Path(__file__).resolve().parent
P = D.parent/"VECTOR-COMPATIBILITY-01"
PIN = "0fb05c5fc6d7ea19c7468fd99c08040f949acaf9"
FIX = D/"fixtures.json"
F = json.loads(FIX.read_text())


def sha(path):
    """Bind exact archived input bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def roster():
    """Read only frozen previously unmeasured pairs and their incident edges."""
    assert FIX.read_bytes() == subprocess.check_output(["git","show",PIN+":./fixtures.json"],cwd=D)
    assert sha(P/"matrix.json") == F["matrix"] and sha(P/"pairs.csv") == F["pairs"]
    matrix = json.loads((P/"matrix.json").read_text())
    with (P/"pairs.csv").open() as source:
        old = {a+"/"+b:cells for a,b,*cells in csv.reader(source)}
    result = {}
    for pair,prediction in F["roster"].items():
        assert old[pair] == ["U"]*6
        endpoints = [matrix["families"][i] for i in pair.split("/")]
        edges = sorted(set().union(*(x["anchors"] for x in endpoints)))
        result[pair] = dict(families=[x["title"] for x in endpoints],prediction=prediction,
                            edges={e:matrix["edges"][e] for e in edges})
    assert len(result)==18
    return result


def field_table():
    """Specify constructors by source position without executing the producer's parser."""
    exact = [[0,0],[1,0],[2,0],[2,7],[2,255],"range","range","type","type","type","extra","syntax"]
    collapse = exact.copy()
    collapse[1] = [0,0]
    trunc = exact.copy()
    trunc[5:7] = [[2,255],[2,0]]
    extra = exact.copy()
    extra[10] = [2,0]
    return dict(strict=exact,collapse=collapse,truncate=trunc,permissive=extra)


def relation():
    """Build wire-to-observation maps by enumerating constructors instead of parsing bit fields."""
    domain = [(0,0),(1,0)]+[(2,x) for x in range(256)]
    packed = [int.from_bytes(bytes(v),"big") for v in domain]
    return domain,[dict(zip(packed,packed)),dict(enumerate(packed))]


def check_native(build,artifact,error):
    """Check every code and each constructor, dirty case and sourced JSON dispatch in order."""
    compile_step,linked,run = artifact["actions"]
    library = build["answer"]["artifact"]
    assert library in compile_step["argv"] and library in linked["stdout"]
    assert compile_step["argv"][-1] == linked["argv"][-1] == run["argv"][0]
    assert all(step["code"]==0 and 0 < step["ns"] < 30e9 for step in artifact["actions"])
    assert ("-O3" if build["args"]["optimize"] else "-O0") in compile_step["argv"]
    fields = [x for rows in field_table().values() for x in rows if isinstance(x,list)]
    domain,lanes = relation()
    assert run["stdin"] == "".join(f"{mode} {t} {p}\n" for mode in range(2) for t,p in fields)
    rows = iter(run["stdout"])
    answers = []
    for valid in lanes:
        full = []
        for code in range(65536):
            pair = next(rows)
            assert pair == [code,valid.get(code,error)], pair
            full.append(pair[1])
        for code,value in valid.items():
            assert next(rows)==[code,value]
        assert [next(rows) for _ in range(3)] == [[-1,-1]]*3
        answers.append(full)
    for valid in lanes:
        for x in fields:
            code = list(valid)[domain.index(tuple(x))]
            assert next(rows) == [code,valid[code]]
    assert next(rows,None) is None
    return answers


def check_subject(name,v,bpl):
    """Join live candidate, exact calls, publication, build and consumer."""
    log = v["log"]
    bad = name=="collapse"
    language,target,abi,symbol = F["profile"]
    assert [r["method"] for r in log] == ["create_package","apply_change_set","apply_change_set",
        "inspect_workspace","apply_change_set","verify_workspace","commit_workspace"]+["build_package"]*(0 if bad else 2)
    ws = log[0]["answer"]["workspace_id"]
    for i,rev in [(1,0),(2,1),(4,1),(5,2),(6,2)]:
        assert log[i]["args"]["workspace_id"]==ws and log[i]["args"]["expected_revision"]==rev
    assert log[2]["answer"]["code"]=="ValidationFailed" and log[3]["answer"]["revision"]==1
    assert "0"*64 in log[2]["args"]["operations"][0]["canonical_body"]
    ids = {**log[1]["answer"]["identities"],**log[4]["answer"]["identities"]}
    p,c,g = ids["provider"],ids["caller"],ids["goal"]
    assert log[0]["args"]==dict(name="presence"+name,language_version=language)
    t = v["candidate"]["tables"]
    assert set(t["functions"])=={p,c} and set(t["contracts"])=={g}
    assert {(x["kind"],x["predicate"]) for x in t["contract_rules"].values()}=={
        (k,F[k]) for k in ("requires","ensures")}
    body = F["body"].replace("ERR","2" if name=="alternate" else "1")
    if bad:
        body = body.replace("n == 256 { return 256","n == 256 { return 0")
    for pin,index,source in [(p,1,body),(c,4,f'{{ return call("{p}", "{g}", n); }}')]:
        fn = t["functions"][pin]
        assert fn["canonical_body"]==source and fn["provided_contract_hash"]==g
        assert t["function_signatures"][fn["function_signature_hash"]]["function_signature_content"]==F["signature"]
        op, = [r for r in log[index]["args"]["operations"] if r["op"]=="put_function"]
        assert op["canonical_body"]==source and op["signature"]==F["signature"]
    binding, = t["bindings"].values()
    export, = t["exports"].values()
    assert binding["impl_hash"]==c and binding["interface_hash"]==export["interface_hash"]==ids["api"]
    assert export["declaration"]==dict(abi=abi,symbol=symbol)
    report = log[5]["answer"]["report"]["report"]
    assert report["calls"]==[dict(caller_impl_hash=c,callee_impl_hash=p,required_contract_hash=g)]
    assert report["boogie_source_sha256"] in bpl
    assert report["status"]==("REJECTED" if bad else "VERIFIED")
    checks = {report["identities"][x["function"]]["implementation_hash"]:x for x in report["checks"]}
    assert set(checks)=={p,c} and all(x["refinement"]=="verified" for x in checks.values())
    assert checks[c]["body"]=="verified"
    result = dict(ids=ids,status=report["status"],bpl=report["boogie_source_sha256"])
    commit = log[6]["answer"]
    if bad:
        assert commit["code"]=="VerificationFailed" and v["before"]==v["after"] and not v["artifacts"]
        witness, = checks[p]["body_counterexamples"]
        assert witness["status"]=="confirmed-source" and witness["arguments"]=={"n":256}
        assert witness["observed_outcome"]==dict(error=None,value=0)
        return dict(result,witness=witness),None
    assert checks[p]["body"]=="verified"
    assert set(v["after"])-set(v["before"])=={commit["snapshot_id"]}
    for key,table in t.items():
        if key not in ("verification_runs","verification_obligations"):
            assert v["published"]["tables"][key]==table
    values = []
    for level,build,artifact in zip(F["levels"],log[7:],v["artifacts"],strict=True):
        assert build["args"]==dict(optimize=level,target=target,artifact_kind="c_shared",snapshot_id=commit["snapshot_id"])
        answer = build["answer"]
        assert answer["snapshot_id"]==commit["snapshot_id"] and answer["target"]==target
        assert answer["verification_status"]=="unchecked" and list(answer["exports"].values())==[symbol]
        assert "native_imports" not in answer
        values.append(check_native(build,artifact,-1 if name=="strict" else -2))
    assert values[0]==values[1]
    return dict(result,snapshot=commit["snapshot_id"],builds=[a["pins"] for a in v["artifacts"]]),values[0]


def validate(d):
    """Classify recorded calls with exact domain and projection controls."""
    assert d["base"]==F["base"] and list(d["subjects"])==F["providers"]
    assert d["hashes"]["bridge.c"]==F["bridge"]==sha(D.parents[2]/"language-design/RT-04/NESTED-OPTIONAL-BYTE-01/bridge.c")
    for file in ("client.c","types.c","fixtures.json","run.py"):
        assert d["hashes"][file]==sha(D/file)
    assert d["fields"]==field_table() and d["wall_ns"]<=300e9
    assert all(hashlib.sha256(text.encode()).hexdigest()==h for h,text in d["bpl"].items())
    controls = d["commands"]
    assert [x["code"] for x in controls]==[0,0,1,1,0]
    assert "future" in controls[2]["stderr"] and "incompatible type" in controls[3]["stderr"]
    subjects,outputs = {},{}
    for name,v in d["subjects"].items():
        subjects[name],outputs[name] = check_subject(name,v,d["bpl"])
    for role,n in [("goal",1),("provider",3),("caller",3)]:
        assert len({s["ids"][role] for s in subjects.values()})==n
    assert len({a["artifact"] for s in subjects.values() for a in s.get("builds",[])})==4
    tagged,dense = outputs["strict"]
    differences = [sum(a!=b for a,b in zip(x,y)) for x,y in zip(outputs["strict"],outputs["alternate"])]
    assert differences==[65278,65278]
    domain,lanes = relation()
    first = [divmod(tagged[i],256) for i in [0,256,512,519,767]]
    assert len(set(first[:3]))==3
    projections = [[payload if tag==2 else default for tag,payload in first] for default in (0,7)]
    missing_null = [v if v[0]!=1 else (0,0) for v in first]
    assert missing_null[1]!=first[1] and projections[0][:3]==[0]*3
    future = [a[i] for a,i in zip((tagged,dense),F["v2"].values())]
    wildcard = [0 if code<0 else code for code in future]
    assert future==[-1,-1] and wildcard==[tagged[0],dense[0]]
    counts = dict(wire_calls=2*2*2*65536,ordinal_calls=2*2*2*len(domain),
                  json_calls=8*sum(isinstance(x,list) for rows in field_table().values() for x in rows),
                  constructor_refusals=8*3)
    return dict(subjects=subjects,counts=counts,provider_differences=differences,
                branches=first,defaults=projections,missing_null=missing_null,future=future,wildcard=wildcard,
                swapped_valid_changes=[sum(a[k]!=b[k] for k in lane) for lane,a,b in
                                       zip(lanes,(tagged,dense),(dense,tagged))],
                truncated_valid_changes=[sum(a[k]!=a[k%256] for k in lane) for lane,a in zip(lanes,(tagged,dense))],
                wall_ns=d["wall_ns"],peak_child_KiB=d["peak_child_KiB"])


def mutations(d):
    """Ensure corrupted evidence cannot pass the same acceptance checks."""
    v = d["subjects"]["strict"]
    rows = v["artifacts"][0]["actions"][2]["stdout"]
    for key,obj,index,sub in [
        ("stale",d,"base","0"*40),("omission",v,"artifacts",v["artifacts"][:1]),
        ("duplicate",rows,1,rows[0]),("changed",rows,256,[256,0]),
        ("subject",v["log"][1]["answer"]["identities"],"provider","0"*64),
        ("swap",v["log"][7]["args"],"snapshot_id",d["subjects"]["alternate"]["log"][6]["answer"]["snapshot_id"]),
        ("status",v["log"][5]["answer"]["report"]["report"],"status","REJECTED")]:
        old,obj[index]=obj[index],sub
        try:
            validate(d)
        except (AssertionError,ValueError,KeyError,StopIteration):
            yield key
        else:
            raise AssertionError(key)
        finally:
            obj[index]=old


if __name__=="__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    d = json.loads(gzip.decompress(Path(sys.argv[1]).read_bytes()))
    print(json.dumps(dict(roster=roster(),results=validate(d),rejected=list(mutations(d))),indent=2))

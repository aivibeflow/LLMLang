"""Independent finite/archived RT-35 oracles. No model calls or persistent writes."""
import collections as c
import importlib.util
from hashlib import sha1
import itertools
import json
import math
import pathlib
import re
import sqlite3
import subprocess
import sys

repo=pathlib.Path(sys.argv[1]).resolve()
topic=repo/"research/semantic-representation/RT-35"
pin="696c0a627d794b880b86c4d693e190baf183d789"
def git(*a):
    return subprocess.check_output(["git","-C",str(repo),*a])
locked={
  "research/PROTOTYPES/DEPENDENCY-GRAPH-01/src/__init__.py": "a611c5c0ef8f5d435524387e328c928550f5cd9b",
  "research/PROTOTYPES/DEPENDENCY-GRAPH-01/src/semantic_graph.py": "0e86564830d3668ee888ee7f7f5994be953a2598",
  "research/semantic-representation/RT-35/ANN-FILTER-01/evidence.json": "79ac487a3132d999b902bf7528a07302c1f612c6",
  "research/semantic-representation/RT-35/BOUND-NATIVE-CALL-01/evidence.json": "ce9c5fbc5aa2cfa0e6f00bb3e439437d6db94b6f",
  "research/semantic-representation/RT-35/CHANNEL-COST-01/evidence.json": "e9107cc40fd5a45ba131f027df4410b7deb717e8",
  "research/semantic-representation/RT-35/COMPATIBILITY-EXPLANATION-01/evidence.json": "f6f658dbc9e7dfa4892bfe320bd80ec3c520cbc3",
  "research/semantic-representation/RT-35/CORPUS-LOCAL-RANKING-01/evidence.json": "c7215ff7783a337295f7a07a26631957fbff3cbe",
  "research/semantic-representation/RT-35/DESCRIPTION-QUERY-01/evidence.json": "ccc1ba2baa80e27347a1d9241e94e37eae10c3b6",
  "research/semantic-representation/RT-35/LOCAL-SCALE-01/evidence.json": "87b249ea44fbd0987d04b8decf3e70764fff3016",
  "research/semantic-representation/RT-35/MAINTAINED-SELECTION-BOUNDARY-01/evidence.json": "af0504ecca7dbb7570891b554eea03ef1f99390e",
  "research/semantic-representation/RT-35/PERSISTENT-INDEX-01/evidence.json": "7ba72058932adf2123e20fdcfd530582a0881703",
  "research/semantic-representation/RT-35/PROVIDER-AUTHORED-REBINDS-01/evidence.json": "c67665b124f114f7fc6d7a167a2da6800e31d82d",
  "research/semantic-representation/RT-35/PROVIDER-POLICY-ADAPTER-01/evidence.json": "30dc5327ae0a6dd5088790ddd4e85cca01889a54",
  "research/semantic-representation/RT-35/PROVIDER-REVISION-BINDING-01/evidence.json": "d9e39ffcfcec4b86c6f75bec0378ad301f0faa98",
  "research/semantic-representation/RT-35/PROVIDER-TARGET-ORDER-01/evidence.json": "66e5b6f4d8a1612daaf6ac060afa0f5316108b11",
  "research/semantic-representation/RT-35/RESPONSE-GATE-01/evidence.json": "7988a344e1e141d901cf0a4859cf8a55917dbb04",
  "research/semantic-representation/RT-35/SCOPED-RETRIEVAL-01/evidence.json": "812f28f5a523d0a7960494b9c2a45bbe557faafd",
  "research/semantic-representation/RT-35/CORPUS-LOCAL-RANKING-01/protocol.json": "7e5fff5b11d9ada1241fc41cce5aa5e581aa8b8f",
  "research/semantic-representation/RT-35/SCOPED-RETRIEVAL-01/run.py": "22e27e6178407fad7a44f7c41643931f02b0f8a2",
  "research/semantic-representation/RT-35/MVP-RELATIONAL-SCHEMA-DIAGRAM.md": "9ed261918e504e8469b83a1a373080894865013a",
  "research/semantic-representation/RT-35/RT-35-ANN-CONTRACT-FILTER-2026-11-25.md": "6f6666e84648f2ea9e036e2bd8b2ffbcb8f3a596",
  "research/semantic-representation/RT-35/RT-35-BOUND-NATIVE-CALL-2026-11-25.md": "35548182f91bc2b270655dd822091d43bd5bc848",
  "research/semantic-representation/RT-35/RT-35-CHANNEL-COST-AND-CORPUS-2026-11-25.md": "051339f18e3952fe5e474c8902b98039477f48cf",
  "research/semantic-representation/RT-35/RT-35-CORPUS-LOCAL-RANKING.md": "a4bdf8047f0b01781c5760c8fabe755387bb070e",
  "research/semantic-representation/RT-35/RT-35-HARD-COMPATIBILITY-AND-AMBIGUITY-2026-11-25.md": "8aad1c8185561afc3400478feed273d07efbd408",
  "research/semantic-representation/RT-35/RT-35-LOCAL-CATALOG-SCALE.md": "acfadc1d5c35d2a7c0f16f6925a5759a5cf30660",
  "research/semantic-representation/RT-35/RT-35-PERSISTENT-INDEX-GENERATIONS-2026-11-25.md": "200e750f973a349a4eaa866455a6a00471f85209",
  "research/semantic-representation/RT-35/RT-35-PROVIDER-AUTHORED-REBINDS.md": "cfea0e5a9e12d625b41637bb5c181de92638dcbb",
  "research/semantic-representation/RT-35/RT-35-PROVIDER-POLICY-ADAPTER.md": "cef402a5367943642738234dd6e753cb47b9d957",
  "research/semantic-representation/RT-35/RT-35-PROVIDER-REVISION-BINDING.md": "60e75750662e7a0055a8578ed59c109dea16cd73",
  "research/semantic-representation/RT-35/RT-35-PROVIDER-TARGET-ORDER.md": "77020699feddec932bca11ee72bc3f25567c4965",
  "research/semantic-representation/RT-35/RT-35-RESPONSE-AND-RESOLUTION-GATES-2026-11-25.md": "11e6a4f6005f1d08c03735681ee1b7742975a94d",
  "research/semantic-representation/RT-35/RT-35-RETRIEVAL-CUTOFF.md": "cd13be4389b031fc80d354ecb875331373b501aa",
  "research/semantic-representation/RT-35/RT-35-SCOPED-RETRIEVAL-2026-11-25.md": "100eb4b2191bed97b21be76216b43f72ea8125e1",
  "research/semantic-representation/RT-35/RT-35-SEMANTIC-DESCRIPTION-AND-QUERY-2026-11-25.md": "0325c38fa431a88c81355fa2bb74df8aebe33efc",
  "research/semantic-representation/RT-35/RT-35-SEMANTIC-FUNCTION-DISCOVERY-AND-RETRIEVAL.md": "adaacb6007a39ea7ac62a31c9a811209077fcee3"
}
def exact(path):
    raw=path.read_bytes()
    assert sha1(f"blob {len(raw)}\0".encode()+raw).hexdigest()==locked[str(path.relative_to(repo))], path
    return raw
def doc(n): return exact(topic/n).decode()
def load(d,n="evidence.json"): return json.loads(exact(topic/d/n))

def response_class(tenant, workspace, package, selected, generation, fields):
    ok = ((tenant,workspace,selected,generation)==("tenant-a","workspace-a",True,"exact")
          and package in ("core","review"))
    pairs={"name":"fixture","description":"fixture purpose"}
    return dict((field,pairs[field]) for field in fields) if ok else None

def decision_class(a,b,coverage,generation):
    if coverage!="all" or generation!="current" or "unknown" in (a,b):
        return "pending"
    return ("no-match","bound","ambiguous")[(a,b).count("compatible")]

def audit_response(saved):
    fields=((),("name",),("description",),("name","description"))
    expected_response=set(itertools.product(("tenant-a","tenant-b"),("workspace-a","workspace-b"),
          ("core","review","other"),(True,False),("exact","old-snapshot","old-policy","old-projection"),fields))
    responses={}
    for t,w,p,s,g,f,v in saved["responses"]:
        k=(t,w,p,s,g,tuple(f)); assert k not in responses and v==response_class(*k)
        responses[k]=v
    assert responses.keys()==expected_response
    states=("compatible","excluded","unknown")
    expected_decision=set(itertools.product(states,states,("all","first","second","empty","extra"),
         (("high","low"),("low","high")),("current","old")))
    decisions={}
    for x,y,r,order,g,c0 in saved["decisions"]:
        k=(x,y,r,tuple(order),g); assert k not in decisions and c0==decision_class(x,y,r,g)
        decisions[k]=c0
    assert decisions.keys()==expected_decision
    ro=c.Counter("refused" if v is None else "admitted" for v in responses.values())
    de=c.Counter(decisions.values())
    assert ro==saved["response_scopes"] and de==saved["decision_counts"]
    return dict(ro),dict(de)

def lookup_ranks():
    name="rt35_pinned_scoped_producer"
    src=topic/"SCOPED-RETRIEVAL-01"/"run.py"; exact(src)
    dep=repo/"research/PROTOTYPES/DEPENDENCY-GRAPH-01/src"
    for n in ("__init__.py","semantic_graph.py"): exact(dep/n)
    spec=importlib.util.spec_from_file_location(name,src)
    mod=importlib.util.module_from_spec(spec)
    sys.modules[name]=mod
    spec.loader.exec_module(mod)
    _,snap,cards,_=mod.catalog()
    archived=load("SCOPED-RETRIEVAL-01")
    assert snap.root_hash==archived["snapshot"] and len(cards)==72 and len({x.artifact for x in cards})==66
    results={}
    for row in archived["observations"]:
        scope=row["scope"]; family=row["family"]; phrase=row["phrase"]
        packages={"core"} | ({"alternative"} if scope=="extended" else {"review"} if scope=="review" else set())
        eligible=[x for x in cards if x.package in packages]
        valid={x.artifact for x in eligible if x.logical.split("/")[0]==family and
               x.fixture_variant in ("base","alias","alternative")}
        assert valid==set(row["compatible"])
        unknown=snap.mapping[family+"/uncertain"] if scope=="review" else None
        results[scope,family,phrase]={}
        assert len({x.artifact for x in eligible}) == (42 if scope=="core" else 48)
        for ch,ordered in mod.rank(eligible,phrase).items():
            ids=[x.artifact for x in ordered]
            assert len(ids)==len(set(ids)) and set(ids)=={x.artifact for x in eligible}
            assert ids[:3]==row["channels"][ch]["shortlist"]
            results[scope,family,phrase][ch]=([ids.index(x)+1 for x in valid],
                   None if unknown is None else ids.index(unknown)+1)
    return results

def sweep(results):
    steps={}
    assert len(results)==36
    for ch in next(iter(results.values())):
        table=[]
        for k in range(1,49):
            found,paired,false_unique,exact=0,0,0,0
            for channels in results.values():
                matches,unknown=channels[ch]
                count=sum(i<=k for i in matches)
                is_unknown=unknown is not None and unknown<=k
                # Within this fixture a scope never includes both a second confirmed and an unknown.
                bound=(count==1 and not is_unknown)
                found+=bool(count); paired+=count
                false_unique+=bound and (len(matches)>1 or unknown is not None)
                exact+=(count==len(matches) and (unknown is None or is_unknown))
            row=[found,paired,false_unique,exact]
            if not table or row!=table[-1][1:]: table.append([k,*row])
        steps[ch]=table
    report=doc("RT-35-RETRIEVAL-CUTOFF.md"); saved=json.loads(report.split("\x60\x60\x60json\n",1)[1].split("\n\x60\x60\x60",1)[0])
    assert steps==saved
    assert sorted(results["extended","successor","next counting value"]["hybrid"][0])==[5,8]
    assert results["review","successor","next counting value"]["lexical"][1]==47
    return steps

def fts_replay():
    proto=load("CORPUS-LOCAL-RANKING-01","protocol.json"); archive=load("CORPUS-LOCAL-RANKING-01")
    rows={(x["case"],x["route"],x["reverse"]):x["rows"] for x in archive["attempts"]}
    out=[]
    for case in proto["cases"]:
        for route in ("shared","dedicated"):
            for reverse in (False,True):
                active=proto["active"]; corpus=active+(case["archive"] if route=="shared" else [])
                con=sqlite3.connect(":memory:")
                con.execute("CREATE VIRTUAL TABLE population USING fts5(label UNINDEXED, text, active UNINDEXED)")
                con.executemany("INSERT INTO population VALUES(?,?,?)",
                    [(name,value,int([name,value] in active)) for name,value in (corpus[::-1] if reverse else corpus)])
                results=con.execute("SELECT label,bm25(population) FROM population WHERE population MATCH ? AND active=1 ORDER BY 2,1",
                      (" OR ".join(proto["query"]),)).fetchall()
                con.close()
                expected=rows[case["id"],route,reverse]
                # ASCII, single use of any query term, and equal document lengths in this fixture.
                n=len(corpus)
                for label,score in results:
                    tokens=dict(active)[label].split()
                    ids=[sum(t in text.split() for _,text in corpus) for t in proto["query"] if t in tokens]
                    assert len(ids)==1 and len(tokens)==2 and all(len(x.split())==2 for _,x in corpus)
                    df=ids[0]
                    idf=max(1e-6,math.log((n-df+.5)/(df+.5)))
                    assert abs(score+idf)<1e-12
                assert len(expected)==len(results)==2
                for item,(label,score) in zip(expected,results):
                    assert item[0]==label and abs(item[1]-score)<1e-12
                out.append([case["id"],route,reverse,results])
    assert len(out)==16
    return out

def saved_index_review():
    a=load("PERSISTENT-INDEX-01")
    groups={}
    for label,subset,agg in [("protocol",[x for x in a["scenarios"] if x["stage"]!="split_abort"],a["protocol_aggregate"]),("split",[x for x in a["scenarios"] if x["stage"]=="split_abort"],a["split_aggregate"])]:
        res={k:c.Counter() for k in agg}
        for row in subset:
            assert row["other_workspace_unchanged"]
            for gate,d in row["gates"].items():
                if d["verdict"]=="exact": assert d["items"]==row["oracle"]
                res[gate][d["verdict"]]+=1
        for gate,n in res.items(): assert dict(n)=={k:v for k,v in agg[gate].items() if v}, (label,gate,n,agg[gate])
        groups[label]=res
    return groups


def local_scale():
    a=load("LOCAL-SCALE-01")
    total={}
    for run in a["runs"]:
        cell=total.setdefault(str(run["size"]),{})
        ref={k.rsplit("/",2)[0]:v for k,v in run["queries"].items() if "/exact/" in k}
        assert len(ref)==10 and len(run["queries"])==100
        for k,v in run["queries"].items():
            if "/exact/" in k: continue
            case,channel,cut=k.rsplit("/",2)
            out=cell.setdefault(channel+"/"+cut,[0,0])
            out[0]+=len(v["compatible"])
            out[1]+=(v["status"]=="bound" and ref[case]["status"]!="bound")
            assert len(v["samples_ns"])==7 and set(v["compatible"])<=set(ref[case]["compatible"])
    assert [total[s]["union/8"] for s in ("64","512","4096")]==[[18,2],[18,4],[18,4]]
    assert [total[s]["text/8"] for s in ("64","512","4096")]==[[14,4],[14,6],[14,6]]
    assert all(x==[16,8] for s in total.values() for k,x in s.items() if k.startswith("structured/"))
    return total

def provider():
    old=load("PROVIDER-REVISION-BINDING-01")
    finite={}
    for phase in ("baseline_selection","after_contract_edit","provisional_exact","rebound"):
        obs=old[phase]
        rows=obs["ranked_table"]
        assert all(x["refines_public"]==(x["value"]>=obs["lower_bound"]) for x in rows)
        priority=max(sum(bool(z) for z in x["axes"]) for x in rows)
        assert all(x["specificity"]==sum(bool(z) for z in x["axes"]) for x in rows)
        assert set(obs["highest_priority"])=={x["impl"] for x in rows if x["specificity"]==priority}
        finite[phase]=[x["value"] for x in rows if x["specificity"]==priority]
    assert finite=={"baseline_selection":[42],"after_contract_edit":[43,42],"provisional_exact":[41],"rebound":[44]}
    assert old["incompatible_publication"]["code"]=="VerificationFailed" and old["provisional_exact"]["lower_bound"]==42
    assert [x["returned"] for x in old["native"]]==[42,44]
    matrix=load("PROVIDER-POLICY-ADAPTER-01")["cells"]
    outcomes=c.Counter((str(x["policy"]),bool(x.get("published"))) for x in matrix)
    assert len(matrix)==9 and sum(x.get("published") is not None for x in matrix)==6
    return {"finite_top_values":finite,"archived_adapter_outcomes":{"%s/%s"%k:v for k,v in outcomes.items()}}


def description_and_native():
    a=load("DESCRIPTION-QUERY-01")
    candidates=list(itertools.product(("intent","structured","hybrid"),(False,True),
                                 ("absent","soft","hard"),("signed","reviewed","prose"),("current","stale")))
    allowed_shape={("intent",True,False),("structured",False,True),("hybrid",True,True)}
    accepted=[1 for mode,text,strength,origin,scope in candidates
        if (mode,text,strength!="absent") in allowed_shape and
        (strength!="hard" or (origin!="prose" and scope=="current"))]
    assert (len(candidates),sum(accepted),len(candidates)-sum(accepted))==(a["checks"],a["accepted"],a["refused"])
    b=load("BOUND-NATIVE-CALL-01")
    offsets={"original_with_index":11,"original_after_index_removed":11,"current_after_index_removed":17,"authorized_retained_root":11}
    for field,z in offsets.items(): assert b[field]==[i+z for i in b["inputs"]]
    assert len(b["inputs"])*len(offsets)==b["calls"] and len(b["refusals"])==9
    return {"description_cases":len(candidates),"description_accepted":sum(accepted),
            "archive_native_offset_histories":offsets,"archive_native_calls":b["calls"]}


def audit_inventory(reg):
    assert reg["baseline"]==pin
    roster=reg["reports"]
    direct={str(x.relative_to(repo)) for x in topic.glob("*.md")}
    assert len(roster)==17 and direct=={x["path"] for x in roster}
    assert all(locked[x["path"]]==x["blob"] for x in roster)
    sources=[exact(repo/x["path"]).decode().splitlines() for x in roster]
    seen=set()
    categories=c.Counter()
    allowed={"proposal_and_existing_scope","archived_scope","archive_recalculation",
        "fresh_finite","fresh_sqlite","open_capability","prior_independent_review"}
    ids=set()
    for x in reg["claims"]:
        i,a,b=x["document"],x["start"],x["end"]
        assert (i,a,b) not in seen and x["claim_id"] not in ids
        seen.add((i,a,b));ids.add(x["claim_id"])
        assert 0<=i<len(sources) and 1<=a<=b<=len(sources[i])
        assert sources[i][a-1].strip()[:100]==x["anchor"]
        category=x["evidence_class"]
        assert category in allowed and x["claim"] and x["check"] and x["limits"] and x["affected"] and x["falsifier"]
        categories[category]+=1
        aff=x["support"]
        if aff: assert aff["blob"]==locked[aff["path"]]
    assert {x[0] for x in seen}==set(range(17)) and len(seen)==41
    return categories

def rejected(fn):
    try: fn()
    except AssertionError: return True
    raise AssertionError("altered receipt accepted")

def main():
    import copy
    reg=json.loads(pathlib.Path(sys.argv[2]).read_text()) if len(sys.argv)>2 else json.load(sys.stdin)
    categories=audit_inventory(reg)
    coordinate=copy.deepcopy(reg);coordinate["claims"][0]["start"]+=1
    promotion=copy.deepcopy(reg);promotion["claims"][0]["evidence_class"]="maintained_native_validated"
    response=load("RESPONSE-GATE-01")
    ro,de=audit_response(response)
    wrong=copy.deepcopy(response)
    bad=next(x for x in wrong["responses"] if x[0]=="tenant-b");bad[-1]={"name":"fixture"}
    stale=copy.deepcopy(response)
    bad=next(x for x in stale["decisions"] if x[2]=="all" and x[4]=="old"); bad[-1]="bound"
    dup=copy.deepcopy(response); dup["responses"][1]=dup["responses"][0]
    compatible=c.Counter("excluded" if 0 in x else "unknown" if 1 in x else "compatible"
                         for x in itertools.product(range(3),repeat=7))
    assert compatible==load("COMPATIBILITY-EXPLANATION-01")["outcomes"]
    ret={"runtime":{"python":sys.version.split()[0],"sqlite":sqlite3.sqlite_version},
      "claim_categories":categories,"compatibility":compatible,"description_and_native":description_and_native(),"response_counts":ro,"decision_counts":de,
      "cutoff_steps":sweep(lookup_ranks()),"fts_attempts":fts_replay(),"archive_index":saved_index_review(),"archive_local_scale":local_scale(),"archive_provider":provider(),
      "controls":{"wrong_coordinate":rejected(lambda:audit_inventory(coordinate)),
                  "unsupported_evidence_promotion":rejected(lambda:audit_inventory(promotion)),
                  "foreign_projection":rejected(lambda:audit_response(wrong)),
                  "stale_bind":rejected(lambda:audit_response(stale)),
                  "duplicate_attempt":rejected(lambda:audit_response(dup))}}
    print(json.dumps(ret,sort_keys=True,indent=2))
if __name__=="__main__":
    main()

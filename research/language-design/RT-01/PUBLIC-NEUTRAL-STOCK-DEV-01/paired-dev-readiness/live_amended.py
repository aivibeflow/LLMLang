"""Real local model on ordinary paired project edit contexts; two mutable units only."""
import argparse, codecs, hashlib, json, os, re, sys
from pathlib import Path
from time import perf_counter_ns
import gate

H=Path(__file__).resolve().parent
L=json.loads((H/"model-lock.json").read_text())
MARK="\nExact graph inventory (read-only):\n"
SYS=r"""Change the existing LLMLang project using two units: the source's single editable payload and the affected stdout literals in the public process contract.
Answer with one BODY line and one CASE line per changed case. Example only:
BODY example
CASE case-a some text\n
BODY takes only the replacement characters, no quotes or language code. CASE takes exact stdout after the case ID. Use ASCII and byte escapes \n, \t and \xHH for non-ASCII bytes. Keep other contracts, errors and behavior. Do not add explanations."""
RETRY="This edit was not accepted. You have one remaining reply. Use exactly BODY then CASE lines to supply both coordinated pieces."

def show(hx):
    return "".join({9:r"\t",10:r"\n",92:r"\\"}.get(b,chr(b) if 32<=b<=126 else rf"\x{b:02x}") for b in bytes.fromhex(hx))

def get_contract(s,p,name):
    same=[]
    ws=p["start"]
    rows=s.need("inspect_spg",{"workspace_id":ws["workspace_id"],"table":"contract_rules"})
    assert rows["name"]==gate.PROJECTS[name]["package"] and rows["revision"]==ws["revision"]
    for r in rows["tables"]["contract_rules"].values():
        if r.get("contractHash")!=p["public"] or r["kind"]!="process_case":continue
        z=r["predicate"]["process"]
        x={"id":z["id"],"requirements":z["requirements"],"args":z.get("args",[]),"stdin":z.get("stdin",""),
           "exit":z["exit"].get("code","nonzero"),"stdout_sink":z["stdoutSink"]}
        for k in ("stdout","stderr"):
            if k in z:x[k]=z[k]["hexBytes"]
        same.append(x)
    assert sorted(same,key=lambda x:x["id"])==gate.BASE[name]
    return rows["manifest"]

def prompt(p,name,arm,manifest,history):
    q=gate.PROJECTS[name]
    table=[]
    for r in gate.BASE[name]:
        if r["stdout_sink"]=="capture":
            table.append([r["id"],[show(x) for x in r["args"]],show(r["stdin"]),show(r["stdout"])])
        else:table.append([r["id"],"unchanged failing stdout sink "+r["stdout_sink"]])
    marker=q["body_old"]
    pivot,= [line.strip() for line in p["source"].splitlines() if marker in line]
    brief=q["brief"]+"\nExact existing source region:\n"+pivot+"\nEditable source payload: "+q["body_old"]
    brief+="\nExisting contract rows [case, arguments, stdin, stdout] in byte escapes:\n"+"\n".join(json.dumps(z,separators=(",",":")) for z in table)
    if arm=="expanded":
        brief+=MARK+json.dumps({"package":gate.PROJECTS[name]["package"],"version":p["start"]["version"],"revision":p["start"]["revision"],
          "language":manifest["language_version"],"dependencies":manifest["dependencies"],"function":p["impl"],
          "signature":p["signature"],"signature_hash":p["signature_hash"],"active_interface":p["interface"],
          "provided":p["provided"],"public":p["public"]},sort_keys=True,separators=(",",":"))
    text="<|im_start|>system\n"+SYS+"<|im_end|>\n<|im_start|>user\n"+brief+"<|im_end|>\n"
    for entry in history:
        text+="<|im_start|>assistant\n"+entry.replace("<|","< |")+"<|im_end|>\n<|im_start|>user\n"+RETRY+"<|im_end|>\n"
    return text+"<|im_start|>assistant\n"

def known(name):
    case=gate.PROJECTS[name]; token=case["body_new"]
    if token.startswith("b'"):token=token[2:-1]
    return ("BODY "+token+"\n"+"\n".join("CASE "+k+" "+show(v) for k,v in sorted(case["expected_after"].items()))).encode()

def parsed(name,p,raw_bytes):
    try:
        content=raw_bytes.decode().strip("\r\n")
        if content.startswith(("```\n","```text\n")) and content.endswith("\n```"):
            content=content.split("\n",1)[1].rsplit("\n",1)[0]
        first,*rows=content.splitlines()
        assert first.startswith("BODY ")
        body=first[5:]
        assert 1<=len(body)<=72 and all(32<=ord(x)<=126 for x in body) and not set(body)&{"'",'"',"\\"}
        if gate.PROJECTS[name]["package"]=="0002-echo":
            assert len(body)==1
            body="b'"+body+"'"
        wanted=gate.PROJECTS[name]["body_old"]
        assert p["source"].count(wanted)==1
        formal={}
        ids={w["id"] for w in gate.BASE[name] if "stdout" in w}
        for row in rows:
            m=re.fullmatch(r"CASE ([A-Za-z0-9-]+) (.*)",row)
            assert m and m[1] in ids and m[1] not in formal
            v=m[2]
            assert re.fullmatch(r"(?:[ -\[\]-~]|\\[nt\\]|\\x[0-9a-fA-F]{2})*",v)
            formal[m[1]]=codecs.escape_decode(v.encode("ascii"))[0].hex()
        return {"source":p["source"].replace(wanted,body),"contract_stdout":formal}
    except (AssertionError,ValueError,UnicodeError):
        return None

def enact(s,p,name,one,i):
    ok,proposed=s.call("apply_change_set",gate.changes(p,name,one["source"],one["contract_stdout"],"2",i))
    if not ok:return {"status":"apply-refused","diagnostic":proposed["code"]}
    target={**gate.scope(proposed),"run_process_cases":True}
    preview=s.need("verify_workspace",target)["report"]
    ok,result=s.call("commit_workspace",target)
    if not ok:return {"status":"verification-refused","diagnostic":result["code"],"preview_ok":preview["ok"]}
    assert preview["ok"] and preview["report"]["process_status"]=="PASSED"
    checked=s.judge(name,"changed",result["snapshot_id"])
    q=gate.PROJECTS[name]
    old={c["id"]:c["stdout"] for c in gate.BASE[name] if "stdout" in c}
    scope=(one["source"]==p["source"].replace(q["body_old"],q["body_new"])
           and {**old,**one["contract_stdout"]}=={**old,**q["expected_after"]})
    return {**checked,"scope_exact":scope,"status":"accepted" if scope and checked["accepted"] else "independent-refusal"}

def grammar_check(model):
    controls=json.loads((H/"grammar-controls.json").read_text())
    result={}
    for group,expected in (("grammar_admits",True),("grammar_refuses",False)):
        for name,text in controls[group].items():
            admitted=model.admits(text.encode())
            assert admitted==expected,(group,name,admitted)
            result[name]=admitted
    return result

def main():
    ap=argparse.ArgumentParser()
    for flag in ("source","server","scratch","output","model","sampler"):ap.add_argument("--"+flag,type=Path,required=True)
    ap.add_argument("--split",choices=["dev","held"],required=True)
    a=ap.parse_args(); assert not a.output.exists()
    gate.initialize(a.source,a.server)
    assert gate.sha(a.sampler.read_bytes())==L["native_py_sha256"]
    sys.path.insert(0,str(a.sampler.parent))
    from native import Native
    import llama_cpp, numpy
    assert llama_cpp.__version__==L["packages"]["llama-cpp-python"] and numpy.__version__==L["packages"]["numpy"]
    for f,h in L["native_libs"].items():
        assert gate.sha((Path(llama_cpp.__file__).parent/"lib"/f).read_bytes())==h
    with a.model.open("rb") as f:assert hashlib.file_digest(f,"sha256").hexdigest()==L["runtime"]["model_sha256"]
    from grammar_native import attach
    start=perf_counter_ns();model=attach(Native)(a.model,L["runtime"])
    controls=grammar_check(model)
    cohort=[k for k,c in gate.PROJECTS.items() if c["split"]==a.split]
    gate.write(a.output,{"kind":"setup","split":a.split,"elapsed_ns":perf_counter_ns()-start,
                         "affinity":sorted(os.sched_getaffinity(0)),"inventory":model.inv,"grammar_control":controls})
    for j,name in enumerate(cohort):
        order=("focused","expanded") if a.split=="dev" and j==0 else ("expanded","focused")
        run_pair(a,name,order,model)

def run_pair(a,name,order,model):
    for arm in order:
        history=[]
        for i in (1,2):
            frames=[]
            with gate.shell(a.source,a.server,a.scratch,frames) as s:
                p=gate.start(s,a.source,name)
                manifest=get_contract(s,p,name)
                reply=model.decode(prompt(p,name,arm,manifest,history),known(name))
                gate.write(a.output,{"kind":"generation","case":name,"context":arm,"attempt":i,"reply":reply})
                raw=bytes.fromhex(reply["raw_hex"])
                candidate=parsed(name,p,raw) if reply["complete_record"] else None
                outcome=enact(s,p,name,candidate,i) if candidate else {"status":"invalid-reply"}
                gate.write(a.output,{"kind":"attempt","case":name,"context":arm,"attempt":i,"outcome":outcome,
                          "candidate":candidate,"reply":reply,"frames":frames})
                if outcome["status"]=="accepted":break
                history.append(raw.decode(errors="replace"))

if __name__=="__main__":main()

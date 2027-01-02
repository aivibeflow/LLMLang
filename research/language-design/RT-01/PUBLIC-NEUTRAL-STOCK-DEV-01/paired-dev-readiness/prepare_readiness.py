"""No inference: verify runtime bytes, read existing dev requirements and freeze first prompts."""
import argparse
import hashlib
import importlib.metadata
import json
import os
from pathlib import Path
import sys

DEV=("balance-release-success-marker","balance-release-refusal-marker")
SWITCH="\nExact graph inventory (read-only):\n"
ASSISTANT="<|im_end|>\n<|im_start|>assistant\n"
def sha_file(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f,"sha256").hexdigest()
def sha_text(x):return hashlib.sha256(x.encode()).hexdigest()
def durable_json(path,val):
    assert not path.exists()
    with path.open("x",encoding="utf-8") as f:
        json.dump(val,f,sort_keys=True,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
def main():
    ap=argparse.ArgumentParser()
    for key in ("stage-runtime","source","server","scratch","public-model","sampler","packages-root","output"):
        ap.add_argument("--"+key,type=Path,required=True)
    a=ap.parse_args()
    sys.path.insert(0,str(a.stage_runtime.resolve()))
    import gate
    import live
    assert tuple(gate.PROJECTS)==DEV and all(q["split"]=="dev" for q in gate.PROJECTS.values())
    assert set(gate.BASE)==set(DEV)
    assert not (a.source/"draft/examples/0002-echo").exists()
    assert not a.output.exists()
    a.output.mkdir()
    gate.initialize(a.source,a.server)
    cfg=live.L["runtime"]
    assert cfg["context"]==6144 and cfg["cap"]==384 and cfg["seed"]==42 and cfg["threads"]==4
    assert live.MARK==SWITCH
    assert sha_file(a.public_model)==cfg["model_sha256"]
    assert sha_file(a.sampler)==live.L["native_py_sha256"]
    for n,v in live.L["packages"].items():
        assert importlib.metadata.version(n)==v,(n,importlib.metadata.version(n))
    for n,h in live.L["native_libs"].items():
        assert sha_file(a.packages_root/"llama_cpp/lib"/n)==h,n
    native_before=set(sys.modules).intersection({"llama_cpp","numpy","native","grammar_native"})
    assert not native_before
    runs=[]
    for i,name in enumerate(DEV):
        order=("focused","expanded") if i==0 else ("expanded","focused")
        frames=[]
        with gate.shell(a.source,a.server,a.scratch,frames) as s:
            p=gate.start(s,a.source,name)
            manifest=live.get_contract(s,p,name)
            expanded=live.prompt(p,name,"expanded",manifest,[])
            focused=live.prompt(p,name,"focused",manifest,[])
            stem,tail=expanded.split(SWITCH,1)
            snippet,sep,end=tail.partition(ASSISTANT)
            assert sep==ASSISTANT and focused==stem+sep+end
            extension=json.loads(snippet)
            assert extension["function"]==p["impl"] and extension["public"]==p["public"]
            assert extension["signature_hash"]==p["signature_hash"] and extension["active_interface"]==p["interface"]
            assert extension["revision"]==p["start"]["revision"]==0 and extension["dependencies"]==manifest["dependencies"]
            calls=[json.loads(f["request_utf8"]) for f in frames]
            assert [v["params"]["name"] for v in calls if v["method"]=="tools/call"]==[
               "import_package","import_package","import_package","import_package","import_package",
               "open_workspace","inspect_spg"]
            assert sum(v["method"]=="resources/read" for v in calls)==2
            exact={"focused":focused,"expanded":expanded}
            for ctx in order:
                text=exact[ctx]
                assert all(ord(ch)<128 for ch in text)
                assert len(text.encode("ascii"))<cfg["context"]-cfg["cap"]
                (a.output/f"{name}.{ctx}.prompt.txt").write_bytes(text.encode("ascii"))
            log=a.output/f"{name}.readback.jsonl"
            gate.write(log,{"kind":"readiness-read-only","release_id":name,"model_loaded":False,"model_forward_calls":0,"frames":frames})
        runs.append({"release_id":name,"order":order,"baseline_snapshot":p["start"]["base_snapshot"],
             "impl":p["impl"],"public_contract":p["public"],"workspace_revision":0,
             "expanded_label_package_value":extension["package"],"ordinary_package_value":gate.PROJECTS[name]["package"],
             "expanded_package_label_matches":extension["package"]==gate.PROJECTS[name]["package"],
             "only_expanded_graph_inventory_sha256":sha_text(snippet),
             "prompts":{ctx:{"sha256":sha_text(exact[ctx]),"ascii_bytes":len(exact[ctx].encode("ascii"))} for ctx in order},
             "model_loaded":False,"model_forward_calls":0})
    assert not set(sys.modules).intersection({"llama_cpp","numpy","native","grammar_native"})
    assert not (a.source/"draft/examples/0002-echo").exists()
    names=("live.py","audit_live.py","grammar_native.py","record.gbnf","grammar-controls.json","model-lock.json","gate.py","native_judge.py","projects.json","baseline-cases.json")
    durable_json(a.output/"prompt-readiness-summary.json",{
      "ordinary_server_sha256":sha_file(a.server),"public_model_sha256":cfg["model_sha256"],
      "sampler_sha256":live.L["native_py_sha256"],"release_order":DEV,
      "runtime":cfg,"model_loaded":False,"model_forward_calls":0,"heldout_operations":0,
      "retry_instruction_sha256":sha_text(live.RETRY),"maximum_replies_per_arm":2,
      "runtime_file_digests":{k:sha_file(a.stage_runtime/k) for k in names},"release_readbacks":runs})
if __name__=="__main__":main()

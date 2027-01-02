"""Actual DSPy COPRO with live local Qwen proposal and scored completion, never DummyLM."""
import argparse,contextlib,hashlib,importlib.metadata,json,platform,sys,time
from collections import defaultdict
from copy import deepcopy
from io import StringIO
from pathlib import Path
import dspy
from dspy.teleprompt import COPRO
from outlines_core import Index
from outlines_core.json_schema import build_regex_from_schema
from native import Native,native_call,walk
from judge import reference,verdict

HERE=Path(__file__).resolve().parent
PREFIX="Edit:"
FIELDS=("proposed_instruction","proposed_prefix_for_output_field")
def load(n):return json.loads((HERE/n).read_bytes())
def dumps(o):return json.dumps(o,ensure_ascii=True,separators=(",",":"))
def write(p,o):p.write_text(dumps(o)+"\n")
def dd(p):
    with p.open("rb") as src:return hashlib.file_digest(src,"sha256").hexdigest()
S={"type":"string"}
def obj(p):return {"type":"object","properties":p,"required":list(p),"additionalProperties":False}
SCHEMAS={"candidate":obj({"proposed_instruction":S,"proposed_prefix_for_output_field":{"enum":[PREFIX]}}),
          "edit":obj({"ticket":S,"select":obj({"rev":S,"pool":S}),
             "apply":obj({"pool":S,"quota":{"type":"integer"},
                  "effects":{"type":"array","items":S,"minItems":2,"maxItems":2}})})}
KNOWN_CANDIDATE=dumps(dict(zip(FIELDS,("Bind the current revision and preserve semantic order.",PREFIX),strict=True))).encode("ascii")
def identity():
    import llama_cpp, outlines_core
    def files(base,pattern):
        return {str(p.relative_to(base)):dd(p) for p in sorted(base.rglob(pattern))}
    dsp=Path(dspy.__file__).parent
    return {"python":platform.python_version(),"packages":{k:importlib.metadata.version(k) for k in
         ("dspy","outlines-core","numpy","pydantic","pydantic-core","llama-cpp-python")},
        "dspy":{n:dd(dsp/n) for n in ("teleprompt/copro_optimizer.py","predict/predict.py","evaluate/evaluate.py","adapters/base.py")},
        "outlines_core":files(Path(outlines_core.__file__).parent,"*.so"),
        "native":files(Path(llama_cpp.__file__).parent/"lib","*.so")}
def chat(system,user):
    return '<|im_start|>system\n'+system+'<|im_end|>\n<|im_start|>user\n'+user+'<|im_end|>\n<|im_start|>assistant\n'
def brief(c):
    state="; ".join('"'+k+'" = '+str(v) for k,v in c["before"].items())
    return f'Ticket "{c["ticket"]}". Current revision "{c["current"]}"; archived revision "{c["stale"]}". Current quotas: {state}. Request: '+c["request"]
def candidate_prompt(framework_instruction,original):
    system=framework_instruction+" The output is one valid JSON object."
    user=("Improve this instruction for a coder generating two-stage quota changes from task briefs. "
          "It must first choose the current revision and target pool, then compute and apply the final quota to that pool "
          "with the requested ordered effects. Write a distinct concise instruction that can generalize to every task; "
          "do not provide a candidate's sample answer, concrete pools, numeric default, prose outside JSON or hidden feedback. "
          'Output exact keys "proposed_instruction" and "proposed_prefix_for_output_field"; the latter value must be "Edit:". '
          "Initial instruction: "+dumps(original))
    return chat(system,user)
def edit_prompt(instruction,task,prev=None):
    format_text='{"ticket":ID,"select":{"rev":CURRENT,"pool":TARGET},"apply":{"pool":TARGET,"quota":FINAL,"effects":[FIRST,SECOND]}}'
    user=("Return one JSON object. Use the keys and nesting shown, replacing each placeholder "
          "with the appropriate exact string or integer from the task. Reserve no other pool. "
          +format_text+"\n"+task)
    if prev is not None:
        user+=("\nPrevious reply, quoted as data: "+dumps(prev.decode("utf-8",errors="replace"))
               +"\nRepair the previous proposal against the same task. Recheck the exact current revision, selected pool, final quota and ordered effects.")
    return chat(instruction,user)
def wire_count(r):return len(r["output_ids"])+(r["stop"] is not None)
def scored(r):return r["stop"] is not None and r["semantic"]["accepted"]
def controls(c,engine,index):
    ref=reference(c)
    def check(kind):
        k=deepcopy(ref)
        if kind=="binding":k["select"]["rev"]=c["stale"]
        elif kind=="scope":k["apply"]["pool"]=next(p for p in c["before"] if p!=c["goal"]["pool"])
        elif kind=="order":k["apply"]["effects"].reverse()
        elif kind=="quota":k["apply"]["quota"]+=1
        b=dumps(k).encode("ascii");ids=engine.tokenize(b);assert engine.byte_sequence(ids)==b
        v=verdict(b,c)
        assert walk(index,ids,engine.eos) and v["accepted"]==(kind=="reference")
        if kind=="order":assert v["after"]==verdict(dumps(ref).encode(),c)["after"]
        return {"payload":b.hex(),"ids":ids,"judge":v}
    return {k:check(k) for k in ("reference","binding","scope","order","quota")}

class LocalMarker(dspy.LM):
    # DSPy settings and Predict see a documented LM instance, but only the pinned adapter can run.
    def forward(self,*args,**kwargs):raise AssertionError("external generation is disabled")
    async def aforward(self,*args,**kwargs):raise AssertionError("external generation is disabled")

class Adapter(dspy.Adapter):
    def __init__(self,engine,indices,cfg,cases,ledger,callback):
        super().__init__()
        self.n,self.indices,self.cfg,self.cases,self.ledger,self.callback=engine,indices,cfg,{brief(c):c for c in cases},ledger,callback
    def __call__(self,lm,lm_kwargs,signature,demos,inputs):
        assert not demos and lm.model in ("local/proposal","local/task")
        assert lm_kwargs.get("n",1)==1
        if tuple(signature.output_fields)==FIELDS:
            assert lm.model=="local/proposal" and set(inputs)=={"basic_instruction"}
            p=candidate_prompt(signature.instructions,inputs["basic_instruction"])
            row=native_call(self.n,self.indices["candidate"],p,self.cfg["propose_cap"],KNOWN_CANDIDATE)
            row.update({"role":"proposal","framework_instruction":signature.instructions,"original":inputs["basic_instruction"]})
            self.ledger.append(row); self.callback()
            assert row["stop"] is not None
            o=json.loads(bytes.fromhex(row["raw_hex"]))
            assert set(o)==set(FIELDS) and type(o[FIELDS[0]]) is str and o[FIELDS[0]].strip() and o[FIELDS[1]]==PREFIX
            return [o]
        assert lm.model=="local/task" and tuple(signature.output_fields)==("edit",) and set(inputs)=={"task"} and inputs["task"] in self.cases
        c=self.cases[inputs["task"]]
        assert signature.fields["edit"].json_schema_extra["prefix"]==PREFIX
        row=edit(self.n,self.indices["edit"],self.cfg,c,signature.instructions)
        row.update({"role":"development"});self.ledger.append(row);self.callback()
        # Return exactly the observed JSON text plus a local ledger pointer used by the metric, not model-supplied usage.
        return [{"edit":bytes.fromhex(row["raw_hex"]).decode("utf-8",errors="replace"),"ledger_id":len(self.ledger)-1}]

def edit(n,index,cfg,c,text,prev=None):
    p=edit_prompt(text,brief(c),prev);known=dumps(reference(c)).encode("ascii")
    row=native_call(n,index,p,cfg["edit_cap"],known)
    row.update({"ticket":c["ticket"],"instruction":text,"semantic":verdict(bytes.fromhex(row["raw_hex"]),c)})
    return row
def metric_score(row,cap,n):
    big=1+n*cap
    return (int(scored(row))*big+cap-wire_count(row))/(big+cap)
def main():
    p=argparse.ArgumentParser();p.add_argument("phase",choices=["identity","development","evaluation"])
    p.add_argument("model",type=Path);p.add_argument("out",type=Path);p.add_argument("--native-site",required=True);a=p.parse_args()
    sys.path.append(a.native_site)
    identity_lock=identity()
    if a.phase=="identity":write(a.out,identity_lock);return
    protocol=load("protocol.json");cfg=protocol["runtime"];baseline=protocol["baseline_instruction"]
    assert identity_lock==load("runtime-lock.json") and dd(a.model)==cfg["model_sha256"]
    if a.phase=="evaluation":
        lock=load("heldout-lock.json")
        assert dd(HERE/"development-freeze.json")==lock["freeze_sha256"]
        frozen=load("development-freeze.json")
        assert frozen["qualified"] and frozen["selected"]!=baseline
    tick=time.monotonic_ns();n=Native(a.model,cfg);setup=time.monotonic_ns()-tick
    regex={k:build_regex_from_schema(dumps(s)) for k,s in SCHEMAS.items()}
    indices={};compile_times={}
    for k,r in regex.items():
        tick=time.monotonic_ns();indices[k]=Index(r,n.vocab);compile_times[k]=time.monotonic_ns()-tick
    cases=load(a.phase+".json")
    artifact={"phase":a.phase,"identity":identity_lock,"tokenizer":n.inv,"setup_ns":setup,"compile_ns":compile_times,
              "regex":regex,"controls":{c["ticket"]:controls(c,n,indices["edit"]) for c in cases},"attempts":[]}
    if a.phase=="development":
        proposal=LocalMarker("local/proposal",temperature=0,cache=False,max_tokens=cfg["propose_cap"])
        task=LocalMarker("local/task",temperature=0,cache=False,max_tokens=cfg["edit_cap"])
        adapter=Adapter(n,indices,cfg,cases,artifact["attempts"],lambda:write(a.out,artifact))
        signature=dspy.Signature("task -> edit",instructions=baseline).with_updated_fields("edit",prefix=PREFIX)
        t=[dspy.Example(task=brief(c),ticket=c["ticket"]).with_inputs("task") for c in cases]
        def metric(example,prediction):
            row=artifact["attempts"][prediction.ledger_id]
            assert row["role"]=="development" and row["ticket"]==example.ticket
            return metric_score(row,cfg["edit_cap"],len(cases))
        with dspy.context(lm=task,adapter=adapter),contextlib.redirect_stdout(StringIO()):
            program=COPRO(prompt_model=proposal,metric=metric,breadth=2,depth=1,init_temperature=0).compile(
                dspy.Predict(signature),trainset=t,eval_kwargs={"num_threads":1,"display_progress":False,"display_table":False})
        artifact["selected"]=program.signature.instructions
        artifact["scores"]=[{k:row[k] for k in ("instruction","prefix","score")} for row in program.candidate_programs]
        winner=[r for r in artifact["attempts"] if r["role"]=="development" and r["instruction"]==artifact["selected"]]
        artifact["winner_accepted"]=sum(map(scored,winner))
        artifact["qualified"]=artifact["selected"]!=baseline and len(winner)==len(cases) and artifact["winner_accepted"]>=2
    else:
        artifact["freeze_sha256"]=lock["freeze_sha256"]
        arms={"baseline":baseline,"selected":frozen["selected"]}
        for i,c in enumerate(cases):
            for arm in arms if i%2==0 else reversed(arms):
                row=edit(n,indices["edit"],cfg,c,arms[arm])
                row.update({"role":arm,"attempt":0});artifact["attempts"].append(row)
                if not scored(row):
                    retry=edit(n,indices["edit"],cfg,c,arms[arm],bytes.fromhex(row["raw_hex"]))
                    retry.update({"role":arm,"attempt":1});artifact["attempts"].append(retry)
                write(a.out,artifact)
    write(a.out,artifact)
if __name__=="__main__":main()

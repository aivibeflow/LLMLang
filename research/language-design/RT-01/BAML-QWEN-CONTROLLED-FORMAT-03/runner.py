"""Produce one reply at a time with pinned Qwen, feed the same immutable bytes to both clients."""
import argparse
import hashlib
import importlib.metadata
import json
import platform
from pathlib import Path
import sys
import time

from clients import baml, strict, raw_witness
from judge import assess, diagnostics, reference

HERE=Path(__file__).resolve().parent
def load(name): return json.loads((HERE/name).read_bytes())
def digest(path):
    with path.open("rb") as f: return hashlib.file_digest(f,"sha256").hexdigest()
def write(path,value): path.write_text(json.dumps(value,indent=2,ensure_ascii=True)+"\n")
def compact(x): return json.dumps(x,separators=(",",":"),ensure_ascii=True)

def control_prefix(case,attempt):
    return ("```json\n" if case["format"]=="fenced" and attempt==0 else "")+"{\n"

def make_prompt(case,attempt,previous=None):
    system="You produce a staged graph edit. Follow the requested output format exactly."
    shape='{"ticket":TICKET,"stages":[{"binding":BINDING,"scope":AREA,"effects":[FIRST,SECOND]},{"binding":BINDING,"scope":AREA,"effects":[THIRD,FOURTH]}]}'
    form=("Return the object enclosed in one JSON Markdown fence." if case["format"]=="fenced" and attempt==0
          else "The first character must be { and the last character must be }. Do not output backticks, Markdown, or explanation.")
    user=("Make exactly two stages. Each stage describes its binding, its one scope, and its ordered effects. "
        "Copy the key names and nesting from this notation, but replace every uppercase placeholder with the appropriate JSON string from the ticket: "+shape+"\n"+case["brief"]+"\n"+form)
    if attempt:
        retry="Recheck the two stages, their binding, scope and effect order against the issued ticket. Return just bare JSON."
        user=("[Original request]\n"+user+"\n[Previous reply, quoted as JSON string]\n"
              +compact(previous.decode("utf-8"))+"\n[Retry]\n"+retry)
    return '<|im_start|>system\n'+system+'<|im_end|>\n<|im_start|>user\n'+user+'<|im_end|>\n<|im_start|>assistant\n'+control_prefix(case,attempt)

def identity():
    from baml_py import baml_py as baml_native
    import llama_cpp as lc
    return {"python":platform.python_version(),"packages":{
      p:importlib.metadata.version(p) for p in ("baml-py","pydantic","pydantic-core","numpy","llama-cpp-python")},
      "native_baml":digest(Path(baml_native.__file__)),
      "generated":{p.name:digest(p) for p in sorted((HERE/"baml_client").glob("*.py"))},
      "native_llama":{p.name:digest(p) for p in sorted(Path(lc.__file__).parent.joinpath("lib").glob("*.so"))}}

def compare(raw,case):
    out={}
    witness=raw_witness(raw)
    for name,parse in (("strict",strict),("baml",baml)):
        t=time.monotonic_ns(); parsed=parse(raw); parser_ns=time.monotonic_ns()-t
        t=time.monotonic_ns(); result=assess(parsed["value"],case); judge_ns=time.monotonic_ns()-t
        out[name]={"parse":parsed,"semantic":result,"parser_ns":parser_ns,"judge_ns":judge_ns,
                   "witness_delta":diagnostics(witness["value"],parsed["value"])}
    return {"clients":out,"witness":witness,"witness_semantic":assess(witness["value"],case),
            "cross_client_delta":diagnostics(out["strict"]["parse"]["value"],out["baml"]["parse"]["value"])}

class Native:
    def __init__(self,model,settings):
        import llama_cpp as lc
        import numpy as np
        self.lc=lc; self.np=np; self.s=settings
        self.engine=lc.Llama(str(model),n_ctx=self.s["context"],n_batch=128,
           n_threads=self.s["threads"],n_threads_batch=self.s["threads"],seed=self.s["seed"],
           n_gpu_layers=0,verbose=False,logits_all=False)
        v=lc.llama_model_get_vocab(self.engine.model)
        self.pieces=[];self.stops=[];self.skip=[]
        d=hashlib.sha256()
        for i in range(self.engine.n_vocab()):
            p=self.engine.detokenize([i],special=True)
            self.pieces.append(p);d.update(len(p).to_bytes(4,"little"));d.update(p)
            if lc.llama_vocab_is_eog(v,i): self.stops.append(i)
            elif not p or lc.llama_vocab_is_control(v,i): self.skip.append(i)
        self.inventory={"vocab_size":self.engine.n_vocab(),"piece_sha256":d.hexdigest(),
                        "stop_ids":self.stops,"common_disallowed":len(self.skip)}
    def tokenize(self,raw,special=False):
        return self.engine.tokenize(raw,add_bos=False,special=special)
    def gate(self,case,prompt,attempt):
        interior=compact(reference(case)).encode("ascii")
        prefix=control_prefix(case,attempt).encode("ascii")
        assert prompt.encode("utf-8").endswith(prefix)
        pre=prompt.encode("utf-8")[:-len(prefix)]
        p=pre+prefix
        assert interior not in p
        ids=self.tokenize(p,True)
        base=self.tokenize(pre,True)
        assert ids[:len(base)]==base
        assert self.engine.detokenize(ids,special=True)==p
        check=[[interior,True],[b"```json\n"+interior+b"\n```",False]]
        for raw,want_strict in check:
            verdict=compare(raw,case)
            assert verdict["clients"]["baml"]["semantic"]["accepted"]
            assert verdict["clients"]["strict"]["semantic"]["accepted"]==want_strict
        tail=interior[1:] + (b"\n```" if prefix.startswith(b"```") else b"")
        full=prefix+tail
        # Exact continuation may be separately encoded without retokenizing already-issued context.
        suffix_ids=self.tokenize(tail)
        assert self.engine.detokenize(suffix_ids,special=False)==tail
        assert self.engine.detokenize(ids+suffix_ids,special=True)==p+tail
        assert not set(suffix_ids)&set(self.stops+self.skip)
        assert len(suffix_ids)+1<=self.s["cap"]
        verdict=compare(full,case)
        assert verdict["clients"]["baml"]["semantic"]["accepted"]
        assert verdict["clients"]["strict"]["semantic"]["accepted"]==(not prefix.startswith(b"```"))
        assert len(ids)+self.s["cap"]<=self.s["context"]
        return ids,[{"reply_hex":full.hex(),"suffix_hex":tail.hex(),"token_ids":suffix_ids,
                    "prefix_token_ids":ids[len(base):],"includes_stop_count":len(suffix_ids)+1}]
    def generate(self,ids):
        t0=time.monotonic_ns(); c0=time.process_time_ns()
        self.lc.llama_memory_clear(self.lc.llama_get_memory(self.engine.ctx),True)
        self.engine.reset()
        t=time.monotonic_ns();self.engine.eval(ids);prefill=time.monotonic_ns()-t
        toks=[];stop=None;fwd=0
        for i in range(self.s["cap"]):
            ptr=self.lc.llama_get_logits_ith(self.engine.ctx,-1)
            logits=self.np.ctypeslib.as_array(ptr,shape=(len(self.pieces),)).copy()
            logits[self.skip]=-self.np.inf
            token=int(logits.argmax())
            assert self.np.isfinite(logits[token])
            if token in self.stops:
                stop=token;break
            toks.append(token)
            if i+1<self.s["cap"]:
                t=time.monotonic_ns();self.engine.eval([token]);fwd+=time.monotonic_ns()-t
        raw=self.engine.detokenize(toks,special=False)
        assert raw==b"".join(self.pieces[i] for i in toks)
        raw.decode("utf-8")
        return raw,{"input_ids":ids,"output_ids":toks,"stop_id":stop,"wall_ns":time.monotonic_ns()-t0,
                    "cpu_ns":time.process_time_ns()-c0,"prefill_ns":prefill,"decode_ns":fwd}

def checked_control(case):
    import copy
    hold=reference(case)
    assert assess(hold,case)["accepted"]
    observed={}
    for dim in ("binding","scope","order"):
        x=copy.deepcopy(hold)
        if dim=="binding": x["stages"][0]["binding"]="unissued"
        elif dim=="scope": x["stages"][1]["scope"]=next(a for a in case["oracle"]["before"] if a!=case["oracle"]["target"])
        else: x["stages"][1]["effects"].reverse()
        checks=compare(compact(x).encode("ascii"),case)
        assert all(v["parse"]["value"]==x and not v["semantic"]["accepted"] for v in checks["clients"].values())
        observed[dim]={a:r["semantic"]["violations"] for a,r in checks["clients"].items()}
    return observed

def accepted(pair,arm):
    return pair["inference"]["stop_id"] is not None and pair["pair"]["clients"][arm]["semantic"]["accepted"]

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("phase",choices=("identity","qualification","evaluation"))
    parser.add_argument("model",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--native-site",required=True)
    args=parser.parse_args()
    sys.path.insert(0,args.native_site)
    ident=identity()
    if args.phase=="identity": write(args.output,ident);return
    protocol=load("protocol.json"); cfg=protocol["runtime"]
    assert ident==load("runtime-lock.json"),ident
    assert digest(args.model)==cfg["model_sha256"]
    if args.phase=="evaluation":
        assert digest(HERE/"qualification-raw.json")==load("heldout-lock.json")["qualification_raw_sha256"]
    t=time.monotonic_ns();n=Native(args.model,cfg); init=time.monotonic_ns()-t
    assert n.inventory==cfg["tokenizer"]
    cases=load(args.phase+".json")
    result={"phase":args.phase,"init_ns":init,"identity":ident,"tokenizer":n.inventory,"rows":[]}
    for case in cases:
        trials=[]; controls=checked_control(case)
        for index in range(1 if args.phase=="qualification" else 2):
            if index and all(accepted(trials[0],k) for k in ("strict","baml")): break
            prev=None if not trials else bytes.fromhex(trials[0]["reply_hex"])
            p=make_prompt(case,index,prev)
            ids,known=n.gate(case,p,index)
            suffix,cost=n.generate(ids)
            prefix=control_prefix(case,index).encode("ascii")
            raw=prefix+suffix
            trials.append({"index":index,"prompt":p,"reply_hex":raw.hex(),"prefix_hex":prefix.hex(),
                           "emitted_suffix_hex":suffix.hex(),"known_fit":known,
                           "inference":cost,"pair":compare(raw,case)})
        result["rows"].append({"id":case["id"],"attempts":trials,"judge_controls":controls})
        write(args.output,result)
if __name__=="__main__": main()

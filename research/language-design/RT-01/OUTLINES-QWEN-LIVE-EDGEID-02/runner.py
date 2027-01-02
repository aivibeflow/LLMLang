"""Use real Outlines Index allowed IDs to restrict native Qwen greedy selection."""
import argparse,hashlib,importlib.metadata,json,platform,sys,time
from collections import defaultdict
from pathlib import Path
from copy import deepcopy
from judge import verdict,reference
from schemas import sources,patterns
from outlines_core import Index,Vocabulary

HERE=Path(__file__).resolve().parent
ARMS=("typed","handwritten")
def load(name): return json.loads((HERE/name).read_bytes())
def digest(p):
    with p.open("rb") as data:return hashlib.file_digest(data,"sha256").hexdigest()
def samefmt(o):return json.dumps(o,separators=(",",":"),ensure_ascii=True)
def write(p,o):p.write_text(json.dumps(o,separators=(",",":"),sort_keys=True)+"\n")
def prompt(case):
    supply="; ".join(f"edge ID {samefmt(k)} currently points to {v}" for k,v in case["before"].items())
    system="Produce one staged graph rewire object as JSON. Keep all exact names and the requested event order."
    template='{"job":JOB,"selection":{"edge":EDGE,"current":OLD},"update":{"edge":EDGE,"endpoint":NEW,"events":[FIRST,SECOND]}}'
    user=("Stage 1 selects the one edited edge ID and its current endpoint. Copy that edge ID verbatim; do not add prefixes. Stage 2 names exactly the same edge ID, its new endpoint "
          "and the two ordered effects. Use this exact template with every uppercase placeholder replaced by an exact JSON string: "
          +template+"\nJob ID: "+case["job"]+". State: "+supply+". "+case["request"])
    return '<|im_start|>system\n'+system+'<|im_end|>\n<|im_start|>user\n'+user+'<|im_end|>\n<|im_start|>assistant\n'

def identity():
    import llama_cpp as lc
    import outlines_core as oc
    import outlines
    def hash_tree(root,pattern):
        return {str(p.relative_to(root)):digest(p) for p in sorted(root.rglob(pattern))}
    return {"python":platform.python_version(),"packages":{n:importlib.metadata.version(n) for n in
            ("outlines","outlines-core","pydantic","pydantic-core","numpy","llama-cpp-python")},
            "outlines_sources":hash_tree(Path(outlines.__file__).parent,"*.py"),
            "outlines_core":hash_tree(Path(oc.__file__).parent,"*.so"),
            "llama_native":hash_tree(Path(lc.__file__).parent/"lib","*.so")}

class Native:
    def __init__(self,model,cfg):
        import llama_cpp as lc,numpy as np
        self.lc=lc;self.np=np;self.cfg=cfg
        self.cpp=lc.Llama(str(model),n_ctx=cfg["context"],n_threads=cfg["threads"],n_threads_batch=cfg["threads"],
                          n_batch=128,n_gpu_layers=0,seed=cfg["seed"],verbose=False,logits_all=False)
        v=lc.llama_model_get_vocab(self.cpp.model)
        d=hashlib.sha256();native=defaultdict(list);self.pieces=[];self.stop=[];self.skip=[]
        for i in range(self.cpp.n_vocab()):
            p=self.cpp.detokenize([i],special=True);self.pieces.append(p);d.update(len(p).to_bytes(4,"little"));d.update(p)
            if lc.llama_vocab_is_eog(v,i):self.stop.append(i)
            elif not p or lc.llama_vocab_is_control(v,i):self.skip.append(i)
            else:native[p].append(i)
        self.eos=cfg["selected_eos"];assert self.eos in self.stop
        self.vocab=Vocabulary(self.eos,dict(native));self.tokens_in_index=sum(map(len,native.values()))
        self.inv={"vocab_size":len(self.pieces),"piece_sha256":d.hexdigest(),"stops":self.stop,"nonordinary":len(self.skip)}
        assert self.inv==cfg["tokenizer"]
        self.free_skip=self.skip+[x for x in self.stop if x!=self.eos]
    def reset(self):
        self.lc.llama_memory_clear(self.lc.llama_get_memory(self.cpp.ctx),True);self.cpp.reset()
    def tokenize(self,p,special=False):return self.cpp.tokenize(p,add_bos=False,special=special)
    def logits(self):
        ptr=self.lc.llama_get_logits_ith(self.cpp.ctx,-1);assert ptr
        return self.np.ctypeslib.as_array(ptr,shape=(len(self.pieces),)).copy()
    def byte_sequence(self,ids):return b"".join(self.pieces[i] for i in ids)

def walk(index,ids,eos):
    state=index.get_initial_state()
    for token in ids:
        nxt=index.get_next_state(state,token)
        if nxt is None:return False
        state=nxt
    return index.is_final_state(state) and eos in index.get_allowed_tokens(state)

def controls(case,n,indices):
    p=prompt(case).encode("utf-8");pids=n.tokenize(p,True)
    assert n.cpp.detokenize(pids,special=True)==p
    g=reference(case);raw=samefmt(g).encode("ascii")
    assert raw not in p and len(pids)+n.cfg["cap"]<=n.cfg["context"]
    ids=n.tokenize(raw)
    assert n.byte_sequence(ids)==raw and n.cpp.detokenize(pids+ids,special=True)==p+raw
    assert len(ids)+1<=n.cfg["cap"] and verdict(raw,case)["ok"]
    result={}
    for label in ("known","shape","binding","scope","order"):
        h=deepcopy(g)
        if label=="shape":h["extra"]=True
        if label=="binding":h["selection"]["current"]="nominated-but-wrong"
        if label=="scope":h["update"]["edge"]=next(e for e in case["before"] if e!=g["selection"]["edge"])
        if label=="order":h["update"]["events"].reverse()
        b=samefmt(h).encode("ascii"); ts=n.tokenize(b);assert n.byte_sequence(ts)==b
        v=verdict(b,case);a={k:walk(index,ts,n.eos) for k,index in indices.items()}
        assert v["ok"]==(label=="known")
        assert all(value==(label!="shape") for value in a.values())
        if label=="order":assert v["after"]==verdict(raw,case)["after"]
        result[label]={"raw_hex":b.hex(),"tokens":ts,"judge":v,"grammar":a}
    return p.decode("utf-8"),pids,result

def generate(n,index,case,arm,p,pids,g):
    wall0=time.monotonic_ns();cpu0=time.process_time_ns()
    n.reset();s=index.get_initial_state();t=time.monotonic_ns();n.cpp.eval(pids);prefill=time.monotonic_ns()-t
    decode=0;constraint=0;trace=[];ids=[];stop=None;failure=None
    for i in range(n.cfg["cap"]):
        logits=n.logits();logits[n.free_skip]=-n.np.inf
        unconstrained=int(logits.argmax())
        t=time.monotonic_ns();allow=index.get_allowed_tokens(s)
        if not allow:
            constraint+=time.monotonic_ns()-t;failure="empty-index-state";break
        allowed=n.np.asarray(sorted(allow),dtype=n.np.int32)
        token=int(allowed[logits[allowed].argmax()])
        assert n.np.isfinite(logits[token])
        nxt=index.get_next_state(s,token) if token!=n.eos else None
        terminal=index.is_final_state(s) if token==n.eos else False
        constraint+=time.monotonic_ns()-t
        trace.append([s,unconstrained,token,len(allow),nxt])
        if token==n.eos:assert terminal;stop=token;break
        assert nxt is not None
        ids.append(token);s=nxt
        if i+1<n.cfg["cap"]:
            t=time.monotonic_ns();n.cpp.eval([token]);decode+=time.monotonic_ns()-t
    raw=n.cpp.detokenize(ids,special=False)
    assert raw==n.byte_sequence(ids)
    wall=time.monotonic_ns()-wall0; cpu=time.process_time_ns()-cpu0
    t=time.monotonic_ns();v=verdict(raw,case); judge_ns=time.monotonic_ns()-t
    gram=stop is not None and walk(index,ids,n.eos)
    assert (stop is not None)==gram
    return {"arm":arm,"prompt":p,"input_ids":pids,"output_ids":ids,"stop":stop,"raw_hex":raw.hex(),
            "grammar":gram,"judge":v,"accepted":gram and v["ok"],"status":failure or ("completed" if stop else "cap"),
            "trace":trace,"wall_ns":wall,"cpu_ns":cpu,"prefill_ns":prefill,"decode_ns":decode,"constraint_ns":constraint,
            "judge_ns":judge_ns}

def main():
    a=argparse.ArgumentParser()
    a.add_argument("phase",choices=("identity","qualification","evaluation"));a.add_argument("model",type=Path)
    a.add_argument("output",type=Path);a.add_argument("--native-site",required=True);args=a.parse_args()
    sys.path.append(args.native_site)
    ident=identity()
    if args.phase=="identity":write(args.output,ident);return
    cfg=load("protocol.json")["runtime"]
    assert ident==load("runtime-lock.json") and digest(args.model)==cfg["model_sha256"]
    if args.phase=="evaluation":assert digest(HERE/"qualification-raw.json")==load("heldout-lock.json")["qualification_raw_sha256"]
    t=time.monotonic_ns();n=Native(args.model,cfg); setup=time.monotonic_ns()-t
    sc=sources(); rg=patterns(sc);cols={};compile_ns={}
    for k in ARMS:
        t=time.monotonic_ns();cols[k]=Index(rg[k],n.vocab);compile_ns[k]=time.monotonic_ns()-t
    o={"phase":args.phase,"identity":ident,"tokenizer":n.inv,"indexed_ordinary_ids":n.tokens_in_index,"eos":n.eos,
       "regex":rg,"schemas":{k:v.schema for k,v in sc.items()},
       "setup_ns":setup,"compile_ns":compile_ns,"cases":[]}
    for i,c in enumerate(load(args.phase+".json")):
        p,ids,g=controls(c,n,cols)
        order=ARMS if i%2==0 else ARMS[::-1]
        o["cases"].append({"job":c["job"],"family":c["family"],"controls":g,
              "runs":[generate(n,cols[k],c,k,p,ids,g) for k in order]})
        write(args.output,o)
if __name__=="__main__":main()

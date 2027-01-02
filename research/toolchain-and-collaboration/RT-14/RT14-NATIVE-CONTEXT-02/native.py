"""Native Qwen inference and actual installed Rust index, with no remote service."""
import hashlib,time
from collections import defaultdict
from outlines_core import Vocabulary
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


def native_call(n,index,p,cap,known):
    text=p.encode("utf-8")
    pids=n.tokenize(text,True);gids=n.tokenize(known)
    # The faithful label is one of the public options, not a supplied answer.
    assert n.cpp.detokenize(pids+gids,special=True)==text+known
    assert n.byte_sequence(gids)==known and walk(index,gids,n.eos)
    assert len(gids)+1<=cap and len(pids)+cap<=n.cfg["context"]
    wall0=time.monotonic_ns();cpu0=time.process_time_ns()
    n.reset();s=index.get_initial_state()
    t=time.monotonic_ns();n.cpp.eval(pids);prefill=time.monotonic_ns()-t
    generated=[];trace=[];stop=None;match_ns=decode=decode_positions=0
    for i in range(cap):
        logits=n.logits();logits[n.free_skip]=-n.np.inf
        unconstrained=int(logits.argmax())
        t=time.monotonic_ns();allow=index.get_allowed_tokens(s)
        if not allow:
            match_ns+=time.monotonic_ns()-t;break
        allowed=n.np.asarray(sorted(allow),dtype=n.np.int32)
        picked=int(allowed[logits[allowed].argmax()]);assert n.np.isfinite(logits[picked])
        final=index.is_final_state(s) if picked==n.eos else False
        nxt=index.get_next_state(s,picked) if picked!=n.eos else None
        match_ns+=time.monotonic_ns()-t
        trace.append([s,unconstrained,picked,len(allow)])
        if picked==n.eos:
            assert final;stop=picked;break
        assert nxt is not None
        generated.append(picked);s=nxt
        if i+1<cap:
            t=time.monotonic_ns();n.cpp.eval([picked]);decode+=time.monotonic_ns()-t;decode_positions+=1
    out=n.cpp.detokenize(generated,special=False)
    assert out==n.byte_sequence(generated)
    return {"prompt":p,"input_ids":pids,"known_ids":gids,"known_hex":known.hex(),"cap":cap,
        "output_ids":generated,"stop":stop,"raw_hex":out.hex(),"trace":trace,
        "wall_ns":time.monotonic_ns()-wall0,"cpu_ns":time.process_time_ns()-cpu0,
        "matcher_ns":match_ns,"prefill_ns":prefill,"decode_ns":decode,"native_forward_positions":len(pids)+decode_positions}

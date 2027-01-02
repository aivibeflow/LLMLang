"""Public pinned native greedy CPU model; no output grammar or answer prefix."""
import hashlib,time
class Native:
    def __init__(self,model,cfg):
        import llama_cpp as lc,numpy as np
        self.lc=lc;self.np=np;self.cfg=cfg
        self.cpp=lc.Llama(str(model),n_ctx=cfg["context"],n_threads=cfg["threads"],n_threads_batch=cfg["threads"],
                         n_batch=128,n_gpu_layers=0,seed=cfg["seed"],verbose=False,logits_all=False)
        v=lc.llama_model_get_vocab(self.cpp.model);d=hashlib.sha256()
        self.pieces=[];self.stop=[];self.skip=[]
        for i in range(self.cpp.n_vocab()):
            p=self.cpp.detokenize([i],special=True);self.pieces.append(p);d.update(len(p).to_bytes(4,"little"));d.update(p)
            if lc.llama_vocab_is_eog(v,i):self.stop.append(i)
            elif not p or lc.llama_vocab_is_control(v,i):self.skip.append(i)
        self.inv={"vocab_size":len(self.pieces),"piece_sha256":d.hexdigest(),"stops":self.stop,"nonordinary":len(self.skip)}
        assert self.inv==cfg["tokenizer"]
    def tokenize(self,b,special=False):return self.cpp.tokenize(b,add_bos=False,special=special)
    def raw(self,ids):return b"".join(self.pieces[i] for i in ids)
    def decode(self,p,known):
        src=p.encode("utf-8");pids=self.tokenize(src,True);ki=self.tokenize(known)
        assert self.raw(ki)==known and self.cpp.detokenize(pids+ki,special=True)==src+known
        cap=self.cfg["cap"]
        assert len(ki)+1<=cap and len(pids)+cap<=self.cfg["context"] and not (set(ki)&set(self.skip+self.stop))
        wall=time.monotonic_ns();cpu=time.process_time_ns()
        self.lc.llama_memory_clear(self.lc.llama_get_memory(self.cpp.ctx),True);self.cpp.reset()
        start=time.monotonic_ns();self.cpp.eval(pids);pre=time.monotonic_ns()-start
        trace=[];ids=[];eos=None;dec=0;forwards=len(pids)
        for i in range(cap):
            ptr=self.lc.llama_get_logits_ith(self.cpp.ctx,-1);assert ptr
            logits=self.np.ctypeslib.as_array(ptr,shape=(len(self.pieces),)).copy()
            unconstrained=int(logits.argmax())
            logits[self.skip]=-self.np.inf
            token=int(logits.argmax());assert self.np.isfinite(logits[token])
            trace.append([unconstrained,token])
            if token in self.stop:eos=token;break
            ids.append(token)
            if i+1<cap:
                start=time.monotonic_ns();self.cpp.eval([token]);dec+=time.monotonic_ns()-start;forwards+=1
        b=self.cpp.detokenize(ids,special=False);assert self.raw(ids)==b
        return {"prompt":p,"input_ids":pids,"known_ids":ki,"known_hex":known.hex(),"output_ids":ids,"stop":eos,
           "raw_hex":b.hex(),"trace":trace,"forward_positions":forwards,"wall_ns":time.monotonic_ns()-wall,
           "process_cpu_ns":time.process_time_ns()-cpu,"prefill_ns":pre,"decode_ns":dec}

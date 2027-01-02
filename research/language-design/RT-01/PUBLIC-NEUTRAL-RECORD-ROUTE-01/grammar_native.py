"""Native token grammar limits only record shape; candidate values remain authored."""
import ctypes as c
import time
from pathlib import Path

def attach(base):
    class NativeWithGrammar(base):
        def __init__(self,model,cfg):
            super().__init__(model,cfg)
            self.grammar=Path(__file__).with_name("record.gbnf").read_bytes()
            self.vocab=self.lc.llama_model_get_vocab(self.cpp.model)
            n=len(self.pieces)
            self.ar=self.np.zeros(n,dtype=[("id","i4"),("logit","f4"),("p","f4")])
            self.ar["id"]=self.np.arange(n,dtype="i4")
            assert self.ar.itemsize==c.sizeof(self.lc.llama_token_data)
            self.array_pointer=self.ar.ctypes.data_as(c.POINTER(self.lc.llama_token_data))
        def begin(self):
            ptr=self.lc.llama_sampler_init_grammar(self.vocab,self.grammar,b"root")
            assert ptr
            return ptr
        def filtered(self,g,scores):
            if scores is None:self.ar["logit"].fill(0)
            else:self.ar["logit"][:]=scores
            self.ar["logit"][self.skip]=-self.np.inf
            self.ar["p"].fill(0)
            # Grammar changes candidate scores only; it does not supply logits or answers.
            data=self.lc.llama_token_data_array(self.array_pointer,len(self.ar),-1,False)
            self.lc.llama_sampler_apply(g,c.byref(data))
            assert data.size==len(self.ar) and int(self.ar["id"][0])==0
            return self.ar["logit"]
        def admits(self,b):
            ids=self.tokenize(b)
            if self.raw(ids)!=b:return False
            g=self.begin()
            try:
                for token in ids:
                    if not self.np.isfinite(self.filtered(g,None)[token]):return False
                    self.lc.llama_sampler_accept(g,token)
                return bool(self.np.isfinite(self.filtered(g,None)[self.stop]).any())
            finally:self.lc.llama_sampler_free(g)
        def decode(self,p,known):
            raw=p.encode()
            pids=self.tokenize(raw,True)
            ki=self.tokenize(known)
            assert self.raw(ki)==known and self.admits(known)
            cap=self.cfg["cap"]
            assert len(ki)+1<=cap and len(pids)+cap<=self.cfg["context"]
            wall=time.monotonic_ns();cpu=time.process_time_ns()
            self.lc.llama_memory_clear(self.lc.llama_get_memory(self.cpp.ctx),True)
            self.cpp.reset()
            stamp=time.monotonic_ns();self.cpp.eval(pids);pre=time.monotonic_ns()-stamp
            offs=0;forwards=len(pids);result=[];trace=[];eos=None
            g=self.begin()
            try:
                for i in range(cap):
                    x=self.lc.llama_get_logits_ith(self.cpp.ctx,-1);assert x
                    raw_logits=self.np.ctypeslib.as_array(x,shape=(len(self.pieces),))
                    first=int(raw_logits.argmax())
                    permitted=self.filtered(g,raw_logits)
                    token=int(permitted.argmax())
                    assert self.np.isfinite(permitted[token])
                    trace.append([first,token])
                    if token in self.stop:
                        eos=token
                        break
                    result.append(token)
                    self.lc.llama_sampler_accept(g,token)
                    if i+1<cap:
                        stamp=time.monotonic_ns();self.cpp.eval([token]);offs+=time.monotonic_ns()-stamp
                        forwards+=1
            finally:self.lc.llama_sampler_free(g)
            r=self.cpp.detokenize(result,special=False)
            assert r==self.raw(result)
            return {"prompt":p,"input_ids":pids,"known_ids":ki,"known_hex":known.hex(),"output_ids":result,
                    "stop":eos,"raw_hex":r.hex(),"trace":trace,"forward_positions":forwards,"wall_ns":time.monotonic_ns()-wall,
                    "process_cpu_ns":time.process_time_ns()-cpu,"prefill_ns":pre,"decode_ns":offs,"complete_record":eos is not None}
    return NativeWithGrammar

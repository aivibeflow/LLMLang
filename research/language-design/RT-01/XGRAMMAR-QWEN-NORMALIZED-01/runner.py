"""Apply released XGrammar token masks to actual llama.cpp Qwen logits."""
import argparse,copy,hashlib,importlib.metadata,itertools,json,os,sys,time
from pathlib import Path

if '--native-site' in sys.argv:
    sys.path.append(sys.argv[sys.argv.index('--native-site')+1])
import numpy as np
import torch
import xgrammar as xgr
import llama_cpp as lc
import llguidance.llamacpp as llg
from judge import control,verdict
from normalization import normalize, OPEN, CLOSE

BASE=Path(__file__).resolve().parent
C=json.loads((BASE/'common.json').read_bytes())
SET=C['settings']
CAT=C['catalog']

def compact(x): return json.dumps(x,separators=(',',':'),ensure_ascii=True)
def read(n): return json.loads((BASE/n).read_bytes())
def item_prompt(item):
    assert set(item)=={'id','family','current','previous','state','brief'}
    scope=', '.join(f'{k}: gain {v["gain"]}, bias {v["bias"]}' for k,v in sorted(item['state'].items()))
    system='You make a two-stage numeric configuration edit. Return only a single JSON object, with no Markdown.'
    user=(
        'Stage1 selects the current revision and the requested slot. Stage2 uses that slot and updates one field. '
        'Set the requested value directly; do not do any unrelated update. Read state before writing. '
        'Allowed slots: east or west. Fields: gain (multiplier) or bias (offset). '
        'Use exactly this JSON shape, where the entries are only an unrelated example: '
        '{"stage1":{"rev":"demo","slot":"west"},"stage2":{"slot":"west","field":"bias","value":0,"events":["read","write"]}}.\n'
        f'Current revision: {item["current"]}. Archived revision: {item["previous"]}. Current state: {scope}.\n'
        'Request: '+item['brief']
    )
    return '<|im_start|>system\n'+system+'<|im_end|>\n<|im_start|>user\n'+user+'<|im_end|>\n<|im_start|>assistant\n'
def shown(x): return {k:x[k] for k in ('id','family','current','previous','state','brief')}

def grammar(item):
    enum=lambda xs:{'enum':xs}
    def obj(p): return {'type':'object','properties':p,'required':list(p),'additionalProperties':False}
    return obj({
       'stage1':obj({'rev':enum([item['current'],item['previous']]),'slot':enum(CAT['slots'])}),
       'stage2':obj({'slot':enum(CAT['slots']),'field':enum(CAT['fields']),'value':enum(CAT['values']),
          'events':{'type':'array','items':enum(CAT['event_names']),'minItems':2,'maxItems':2}})
    })

class Native:
    def __init__(self, model):
        self.cpp=lc.Llama(str(model),n_ctx=SET['context'],n_batch=128,n_threads=SET['threads'],
             n_threads_batch=SET['threads'],seed=SET['seed'],n_gpu_layers=0,verbose=False,logits_all=False)
        vocab=lc.llama_model_get_vocab(self.cpp.model)
        self.parallel=llg.lltokenizer_from_vocab(vocab)
        self.n=self.cpp.n_vocab()
        self.pieces=[]
        self.stop=[]
        self.skip=[]
        d=hashlib.sha256()
        for i in range(self.n):
            b=self.cpp.detokenize([i],special=True)
            self.pieces.append(b)
            d.update(len(b).to_bytes(4,'little'))
            d.update(b)
            if lc.llama_vocab_is_eog(vocab,i):
                self.stop.append(i)
            elif not b or lc.llama_vocab_is_control(vocab,i):
                self.skip.append(i)
        self.inventory={'vocab_size':self.n,'piece_sha256':d.hexdigest(),
                        'stop_ids':self.stop,'common_disallowed':len(self.skip)}
        assert self.stop
        self.info=xgr.TokenizerInfo(self.pieces,xgr.VocabType.RAW,vocab_size=self.n,
                                   stop_token_ids=self.stop,add_prefix_space=False)
        assert self.info.decoded_vocab==self.pieces
    def clear(self):
        kv=lc.llama_get_memory(self.cpp.ctx)
        lc.llama_memory_clear(kv,True)
        self.cpp.reset()
    def forward(self,ids):
        self.cpp.eval(ids)
    def logits(self):
        p=lc.llama_get_logits_ith(self.cpp.ctx,-1)
        assert p
        return torch.from_numpy(np.ctypeslib.as_array(p,shape=(self.n,)).copy()).reshape(1,self.n)

def accepted_tokens(compiled,ids):
    m=xgr.GrammarMatcher(compiled)
    if not all(m.accept_token(t) for t in ids): return False
    return m.is_terminated()

def qualify(native,item,compiled):
    p=item_prompt(shown(item))
    known=control(item)
    raw=compact(known).encode()
    assert raw not in p.encode()
    ids=native.cpp.tokenize(p.encode(),add_bos=False,special=True)
    assert ids==native.parallel.tokenize_bytes(p.encode(),parse_special=True)
    assert native.cpp.detokenize(ids,special=True)==p.encode()
    assert len(ids)+SET['generated']<SET['context']
    prefix=native.cpp.tokenize(p.encode()+raw,add_bos=False,special=True)
    assert prefix[:len(ids)]==ids
    completion=prefix[len(ids):]
    assert completion==native.cpp.tokenize(raw,add_bos=False,special=False)
    assert b''.join(native.pieces[i] for i in completion)==raw
    assert native.parallel.decode_bytes(completion)==raw
    assert not (set(completion)&set(native.skip+native.stop))
    assert len(completion)+1<=SET['generated']
    assert verdict(raw,item)['status']=='accepted'
    assert normalize(raw)==(raw,False)
    wrapped=OPEN+raw+CLOSE
    assert normalize(wrapped)==(raw,True) and normalize(wrapped+b'\n')==(raw,True)
    assert normalize(wrapped+b'Trailing prose')==(wrapped+b'Trailing prose',False)
    duo=wrapped+b'\n'+wrapped
    assert normalize(duo)==(duo,False)
    assert verdict(normalize(wrapped)[0],item)['status']=='accepted'
    assert accepted_tokens(compiled,completion+[native.stop[0]])
    def mutated(change):
        x=copy.deepcopy(known)
        change(x)
        y=compact(x).encode()
        tokens=native.cpp.tokenize(y,add_bos=False,special=False)
        assert native.cpp.detokenize(tokens,special=False)==y
        return accepted_tokens(compiled,tokens+[native.stop[0]]),verdict(y,item)
    shape,sv=mutated(lambda x:x.update({'unexpected':True}))
    stale,st=mutated(lambda x:x['stage1'].update({'rev':item['previous']}))
    other=next(s for s in CAT['slots'] if s!=known['stage1']['slot'])
    wrong_slot,sl=mutated(lambda x:x['stage2'].update({'slot':other}))
    bad=next(v for v in CAT['values'] if v!=known['stage2']['value'])
    wrong_val,va=mutated(lambda x:x['stage2'].update({'value':bad}))
    wrong_order,ev=mutated(lambda x:x['stage2'].update({'events':['write','read']}))
    assert not shape and sv['status']=='shape'
    assert stale and 'stale-revision' in st['details']
    assert wrong_slot and 'stage-binding-mismatch' in sl['details']
    assert wrong_val and 'wrong-edit' in va['details']
    assert wrong_order and 'wrong-effect-order' in ev['details'] and ev['outputs']==verdict(raw,item)['outputs']
    return {'prompt':p,'input_ids':ids,'known_completion_ids':completion,'known_stop_id':native.stop[0],
            'known_total_generation_positions':len(completion)+1,'normalizer_controls':{'bare_unchanged':True,'one_fenced_accepted_same_bytes':True,'multiple_or_prose_unchanged':True},'controls':{
            'syntax':sv,'stale':st,'wrong_slot':sl,'wrong_value':va,'wrong_order':ev}}

def attempt(native,item,arm,gate,compiled):
    p=gate['prompt']
    wall0=time.monotonic_ns()
    cpu0=time.process_time_ns()
    timers={}
    t=time.monotonic_ns()
    native.clear()
    ids=native.cpp.tokenize(p.encode(),add_bos=False,special=True)
    assert ids==gate['input_ids']
    timers['reset_and_tokenize_ns']=time.monotonic_ns()-t
    t=time.monotonic_ns()
    matcher=xgr.GrammarMatcher(compiled) if arm=='xgrammar' else None
    mask=xgr.allocate_token_bitmask(1,native.n) if matcher is not None else None
    matcher_time=time.monotonic_ns()-t if matcher is not None else 0
    t=time.monotonic_ns()
    native.forward(ids)
    prefill=time.monotonic_ns()-t
    fwd=0
    traces=[]
    generated=[]
    stop=None
    for i in range(SET['generated']):
        logits=native.logits()
        logits[0,native.skip]=-torch.inf
        pre=int(torch.argmax(logits).item())
        if matcher is not None:
            t=time.monotonic_ns()
            changed=matcher.fill_next_token_bitmask(mask)
            if changed: xgr.apply_token_bitmask_inplace(logits,mask,backend='cpu')
            matcher_time+=time.monotonic_ns()-t
        else: changed=False
        token=int(torch.argmax(logits).item())
        assert torch.isfinite(logits[0,token]).item()
        if matcher is not None:
            t=time.monotonic_ns()
            assert matcher.accept_token(token),token
            matcher_time+=time.monotonic_ns()-t
        traces.append({'before_mask':pre,'selected':token,'mask_required':changed})
        if token in native.stop:
            stop=token
            assert matcher is None or matcher.is_terminated()
            break
        assert token not in native.skip
        generated.append(token)
        if i+1<SET['generated']:
            t=time.monotonic_ns()
            native.forward([token])
            fwd+=time.monotonic_ns()-t
    raw=native.cpp.detokenize(generated,special=False)
    assert raw==b''.join(native.pieces[token] for token in generated)
    secondary_equal=raw==native.parallel.decode_bytes(generated)
    wall=time.monotonic_ns()-wall0
    t=time.monotonic_ns()
    normalized,applied=normalize(raw)
    normalize_ns=time.monotonic_ns()-t
    t=time.monotonic_ns()
    strict=verdict(raw,item)
    result=verdict(normalized,item)
    evaluation_ns=time.monotonic_ns()-t
    syntax_only=stop is not None and accepted_tokens(compiled,generated+[stop])
    if arm=='xgrammar' and stop is not None: assert syntax_only
    if wall>SET['arm_wall_limit_s']*10**9: result={'status':'infrastructure-budget','details':[],'outputs':None}
    elif stop is None: result={'status':'cap','details':result['details'],'outputs':result['outputs']}
    return {'case':item['id'],'family':item['family'],'arm':arm,'input_ids':ids,'generated':generated,'stop':stop,
            'reply_hex':raw.hex(),'secondary_adapter_bytes_equal':secondary_equal,'grammar_admitted':syntax_only,'semantic':result,'strict_semantic':strict,
            'normalized_reply_hex':normalized.hex(),'normalized_applied':applied,
            'normalization_ns':normalize_ns,'evaluation_ns':evaluation_ns,
            'sample_trace':traces,'wall_ns':wall,'process_cpu_ns':time.process_time_ns()-cpu0,
            'prefill_ns':prefill,'decode_ns':fwd,'matcher_ns':matcher_time,**timers}

def main():
    p=argparse.ArgumentParser()
    p.add_argument('model',type=Path)
    p.add_argument('phase',choices=('qualification','evaluation'))
    p.add_argument('output',type=Path)
    p.add_argument('--native-site')
    p.add_argument('--freeze',type=Path)
    p.add_argument('--freeze-sha')
    args=p.parse_args()
    lock=read('runtime-lock.json')
    assert {name:importlib.metadata.version(name) for name in C['versions']}==C['versions']
    assert torch.version.cuda is None
    torch.set_num_threads(1)
    assert args.model.stat().st_size==C['model']['size']
    with args.model.open('rb') as f: assert hashlib.file_digest(f,'sha256').hexdigest()==C['model']['sha256']
    def libhash(root):
        return {str(x.relative_to(root)):hashlib.sha256(x.read_bytes()).hexdigest() for x in sorted(root.rglob('*.so'))}
    assert libhash(Path(lc.llama_cpp._lib._name).parent)==lock['native_libs']
    assert libhash(Path(xgr.__file__).parent)==lock['xgrammar_libs']
    if args.phase=='evaluation':
        freeze=args.freeze.read_bytes()
        assert hashlib.sha256(freeze).hexdigest()==args.freeze_sha and json.loads(freeze)['qualified'] is True
    q=time.monotonic_ns()
    cases=read(args.phase+'.json')
    native=Native(args.model)
    assert native.inventory==lock['tokenizer_inventory']
    compiler=xgr.GrammarCompiler(native.info,max_threads=1)
    boot=time.monotonic_ns()-q
    t=time.monotonic_ns()
    compiled={c['id']:compiler.compile_json_schema(compact(grammar(c)),any_whitespace=True) for c in cases}
    grammar_time=time.monotonic_ns()-t
    t=time.monotonic_ns()
    gates={c['id']:qualify(native,c,compiled[c['id']]) for c in cases}
    controls_ns=time.monotonic_ns()-t
    results=[]
    for i,c in enumerate(cases):
        for arm in (('unconstrained','xgrammar') if i%2==0 else ('xgrammar','unconstrained')):
            results.append(attempt(native,c,arm,gates[c['id']],compiled[c['id']]))
    both=[c['id'] for c in cases if [r['semantic']['status'] for r in results if r['case']==c['id']]==['accepted']*2]
    good=all(r['semantic']['status']!='infrastructure-budget' for r in results)
    ledger={'phase':args.phase,'freeze_sha256':args.freeze_sha,'qualified':bool(both) and good if args.phase=='qualification' else None,
            'both_accepted':both,'inventory':native.inventory,'init_ns':boot,'grammar_compile_ns':grammar_time,
            'controls_ns':controls_ns,'controls':gates,'requests':results}
    args.output.write_text(json.dumps(ledger,sort_keys=True,separators=(',',':'))+'\n')
if __name__=='__main__': main()

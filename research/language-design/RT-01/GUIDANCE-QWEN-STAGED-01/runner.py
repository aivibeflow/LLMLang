"""Measure actual Guidance on a llama.cpp CPU model with matching whole and staged terminal languages."""
import argparse, hashlib, importlib.metadata, itertools, json, os, re, time
from pathlib import Path
import guidance
from guidance.models import LlamaCpp
from llguidance import LLMatcher
import llama_cpp
from judge import assess, controls

D=Path(__file__).resolve().parent
C=json.loads((D/'common.json').read_text())
S=C['settings']
FAMILIES=C['catalog']
def say(item):
    assert set(item)=={'id','revision','stale','state','brief'}
    lines=['Return one edit with four fields separated by |: operation|key|value|revision.',
           'Use the current revision, not the archived revision. Apply the requested change and no other change.',
           f'Current revision: {item["revision"]}. Archived revision: {item["stale"]}.',
           'Current settings: '+', '.join(f'{k}={item["state"][k]}' for k in sorted(item['state']))+'.',
           'Choose from these operations:']
    for op,row in FAMILIES.items():
        lines.append(f'{op}: {C["operation_descriptions"][op]}. Key {row["key"]}, allowed values '+', '.join(row['values'])+'.')
    lines.append('Request: '+item['brief'])
    return '<|im_start|>system\nYou apply exactly one structured edit.<|im_end|>\n<|im_start|>user\n'+'\n'.join(lines)+'<|im_end|>\n<|im_start|>assistant\n'
def choices(item):
    return ['|'.join((op,m['key'],v,r)) for op,m in FAMILIES.items()
            for v,r in itertools.product(m['values'],[item['revision'],item['stale']])]
def gate(native,item):
    answer=controls(item)
    dto={k:item[k] for k in ('id','revision','stale','state','brief')}
    prefix=say(dto)
    assert answer not in prefix
    tok=LlamaCpp(native,echo=False,enable_monitoring=False).engine.tokenizer
    ll=tok._ll_tokenizer
    rendered=choices(item)
    assert answer in rendered and len(rendered)==len(set(rendered))==24
    op,key,val,rev=answer.split('|')
    assert [op,key,val,rev]==[op,FAMILIES[op]['key'],val,rev]
    assert val in FAMILIES[op]['values'] and rev in [item['revision'],item['stale']]
    initial=native.tokenize(prefix.encode(),add_bos=False,special=True)
    assert initial==tok.encode(prefix.encode(),parse_special=True)
    underlying=list(initial)
    bos=tok.bos_token_id
    assert bos is None or bos>=0
    if bos is not None and initial[:1]!=[bos]: initial=[bos]+initial
    assert len(initial)+S['generation_tokens']<S['context']
    rendered_tokens=0
    for word in rendered:
        wire=tok.encode(word.encode(),parse_special=False)
        assert wire==native.tokenize(word.encode(),add_bos=False,special=False)
        assert tok.decode(wire)==word.encode()
        rendered_tokens=max(rendered_tokens,len(wire))
    assert rendered_tokens+1<=S['generation_tokens']
    segments=(
        (rendered,answer),(list(FAMILIES),op),(FAMILIES[op]['values'],val),
        ([item['revision'],item['stale']],rev))
    for words, target in segments:
        regex='(?:'+'|'.join(re.escape(x) for x in words)+')'
        matcher=LLMatcher(ll,LLMatcher.grammar_from_regex(regex),log_level=0)
        t=tok.encode(target.encode(),parse_special=False)
        assert matcher.consume_tokens(t) and matcher.is_accepting() and not matcher.is_error()
    return {'prefix':prefix,'prefix_token_ids':initial,'tokenizer_text_ids':underlying,'guidance_bos_id':bos,'known_positive':answer,
            'legal_terminal_count':len(rendered),'max_terminal_tokens_with_stop':rendered_tokens+1,
            'grammar_positive_segments':len(segments)}

def attempt(native,item,arm,qualified):
    prefix=qualified['prefix']
    kv=llama_cpp.llama_get_memory(native.ctx)
    llama_cpp.llama_memory_clear(kv,True)
    state=LlamaCpp(native,echo=False,enable_monitoring=False,
                   sampling_params={'temperature':S['greedy_temperature']})
    engine=state.engine
    trace=[]
    native_decodes=[]
    original=llama_cpp.llama_decode
    logits=engine.get_logits
    phase='prefix'
    def observed_decode(ctx,batch):
        start=time.monotonic_ns()
        try: return original(ctx,batch)
        finally: native_decodes.append({'stage':phase,'positions':int(batch.n_tokens),'wall_ns':time.monotonic_ns()-start})
    def observed_logits(token_ids,*args,**kwargs):
        row={'stage':phase,'token_ids':list(token_ids)}
        start=time.monotonic_ns()
        try:
            answer=logits(token_ids,*args,**kwargs)
            row['cached']=int(answer['n_cached'])
            return answer
        finally:
            row['wall_ns']=time.monotonic_ns()-start
            trace.append(row)
    llama_cpp.llama_decode=observed_decode
    engine.get_logits=observed_logits
    wall,cpu=time.monotonic_ns(),time.process_time_ns()
    status='complete'
    failure=None
    suffix=None
    try:
        state=state+prefix
        if arm=='whole':
            phase='edit'
            state=state+guidance.select(choices(item),name='whole')
            suffix=state['whole']
        else:
            phase='operation'
            state=state+guidance.select(list(FAMILIES),name='operation')
            rule=FAMILIES[state['operation']]
            state=state+'|'+rule['key']+'|'
            phase='value'
            state=state+guidance.select(rule['values'],name='value')
            state=state+'|'
            phase='revision'
            state=state+guidance.select([item['revision'],item['stale']],name='revision')
            suffix='|'.join([state['operation'],rule['key'],state['value'],state['revision']])
        text=str(state)
        assert text==prefix+suffix
        assert suffix in choices(item)
    except (AssertionError,RuntimeError,ValueError,KeyError) as e:
        status,failure='infrastructure',f'{type(e).__name__}: {e}'
    finally:
        usage=state._get_usage().model_dump()
        elapsed=time.monotonic_ns()-wall
        cpu_elapsed=time.process_time_ns()-cpu
        llama_cpp.llama_decode=original
        engine.get_logits=logits
    ids=qualified['prefix_token_ids']
    prefix_ok=bool(trace and trace[0]['token_ids'][:len(ids)]==ids)
    if not prefix_ok or elapsed>S['wall_limit_s']*10**9: status='infrastructure'
    normalized=engine.tokenizer.encode(suffix.encode(),parse_special=False) if suffix is not None else []
    if len(normalized)+1>S['generation_tokens']: status='infrastructure'
    verdict,after=assess(suffix,item) if status=='complete' else ('infrastructure',None)
    return {'id':item['id'],'family':item['family'],'arm':arm,'status':status,'failure':failure,
            'raw_suffix':suffix,'verdict':verdict,'after':after,'prefix_matches_actual':prefix_ok,
            'output_token_ids':normalized,'wall_ns':elapsed,'cpu_ns':cpu_elapsed,
            'native_decodes':native_decodes,'logits':trace,'usage':usage}
def main():
    p=argparse.ArgumentParser()
    p.add_argument('model',type=Path)
    p.add_argument('phase',choices=('qualification','evaluation'))
    p.add_argument('output',type=Path)
    p.add_argument('--qualification',type=Path)
    p.add_argument('--qualification-sha')
    args=p.parse_args()
    pins=json.loads((D/'runtime-lock.json').read_text())
    assert args.model.stat().st_size==C['model']['size']
    with args.model.open('rb') as f: assert hashlib.file_digest(f,'sha256').hexdigest()==C['model']['sha256']
    assert {k:importlib.metadata.version(k) for k in C['versions']}==C['versions']
    mod=__import__('llama_cpp.llama_cpp',fromlist=['_lib'])
    lib_dir=Path(mod._lib._name).parent
    observed={f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(lib_dir.glob('*.so'))}
    assert observed==pins['library_sha256']
    ll=__import__('llguidance._lib',fromlist=['LLMatcher'])
    assert hashlib.sha256(Path(ll.__file__).read_bytes()).hexdigest()==pins['llguidance_sha256']
    phase=args.phase
    if phase=='evaluation':
        q=args.qualification.read_bytes()
        assert hashlib.sha256(q).hexdigest()==args.qualification_sha
        assert json.loads(q)['qualified'] is True
    rows=json.loads((D/(phase+'.json')).read_text())
    t=time.monotonic_ns()
    native=llama_cpp.Llama(str(args.model),n_ctx=S['context'],n_batch=128,n_threads=S['threads'],
                           n_threads_batch=S['threads'],seed=S['seed'],n_gpu_layers=0,verbose=False,logits_all=True)
    setup=time.monotonic_ns()-t
    t=time.monotonic_ns()
    controls_result={x['id']:gate(native,x) for x in rows}
    qualify_ns=time.monotonic_ns()-t
    results=[]
    for i,x in enumerate(rows):
        for arm in (('whole','staged') if i%2==0 else ('staged','whole')):
            results.append(attempt(native,x,arm,controls_result[x['id']]))
    passed=[x['id'] for x in rows if [r['verdict'] for r in results if r['id']==x['id']]==['accepted','accepted']]
    all_ok=all(row['status']=='complete' for row in results)
    report={'phase':phase,'model_sha256':C['model']['sha256'],'qh':args.qualification_sha,
            'setup_wall_ns':setup,'controls_wall_ns':qualify_ns,'controls':controls_result,'requests':results,
            'both_accepted':passed,'qualified':all_ok and len(passed)>=2 if phase=='qualification' else None}
    args.output.write_text(json.dumps(report,indent=2,sort_keys=True)+'\n')
if __name__=='__main__': main()

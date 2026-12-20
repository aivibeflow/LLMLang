"""Replay exact costs/receipts and rendition checks, not substitute for semantic review."""
import hashlib,json,re,sys
from pathlib import Path
p=Path(sys.argv[1]);a=json.loads(p.read_bytes())
qa=json.loads((Path(__file__).parent/'qualification.json').read_bytes())
runtime=json.loads((Path(__file__).parent/'runtime.json').read_bytes())
received=[]
tot={'complete_calls':0,'host_timeouts':0,'input':0,'ordinary_emitted':0,'stop':0,'forwarded':0,'inference_wall_ns':0,'inference_cpu_ns':0,'wall_ns':0}
for r in a['completed']:
    assert r['task'] in a['planned'] and r['task'] not in received
    received.append(r['task']);tot['wall_ns']+=r['worker_wall_ns']
    if r['state']=='host_timeout':
        assert 'native' not in r;tot['host_timeouts']+=1;continue
    q=r['native'];d=bytes.fromhex(q['raw_hex']);assert d.decode().encode()==d
    ni=len(q['input_ids']);ny=len(q['output_ids']);ns=int(q['stop'] is not None)
    assert ni+runtime['cap']<=runtime['context']
    assert q['tokenizer']==runtime['tokenizer'] and all(0<=i<q['tokenizer']['vocab_size'] for i in q['input_ids']+q['output_ids'])
    assert r['state']==('eog' if ns else 'budget_exhausted')
    if ns: assert q['stop'] in runtime['tokenizer']['stops']
    assert len(q['trace'])==ny+ns and [z[-1] for z in q['trace']]==q['output_ids']+([q['stop']] if ns else [])
    assert ny+ns<=runtime['cap'] and q['forward_positions']==ni+ny-(1-ns)
    assert 0<q['prefill_ns']+q['decode_ns']<=q['wall_ns']<r['worker_wall_ns']
    tot['complete_calls']+=1;tot['input']+=ni;tot['ordinary_emitted']+=ny;tot['stop']+=ns;tot['forwarded']+=q['forward_positions'];tot['inference_wall_ns']+=q['wall_ns'];tot['inference_cpu_ns']+=q['process_cpu_ns']
    if a['phase']=='qualify':assert r['source_sha256']==hashlib.sha256(qa['body'].encode()).hexdigest() and r['admission'] is None
    if a['phase']=='evaluate' and r['admission'] is not None:
        old={'brief.md':r['brief_sha256'],r['source']:r['source_sha256']}
        def key(obj):return hashlib.sha256(json.dumps(obj,sort_keys=True,separators=(',',':')).encode()).hexdigest()
        assert r['base']==r['admission']['baseline_sha256']==key(old)
        assert r['admission']['candidate_sha256']==key(old|{r['output']:hashlib.sha256(d).hexdigest()})
assert received==a['planned'][:len(received)]
print(json.dumps(tot,sort_keys=True))

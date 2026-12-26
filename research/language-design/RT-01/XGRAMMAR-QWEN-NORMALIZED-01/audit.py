"""Recompute proposed staged edits and paired costs from observed token ledgers, separately from the producer."""
import argparse,copy,hashlib,itertools,json,math,re,statistics
from collections import Counter
from pathlib import Path

D=Path(__file__).resolve().parent
def load(n): return json.loads((D/n).read_bytes())
def unique(ls):
    assert len(dict(ls))==len(ls)
    return dict(ls)

def check_output(raw,c):
    try:
        q=json.loads(bytes.fromhex(raw),object_pairs_hook=unique)
        assert sorted(q)==['stage1','stage2']
        x,y=q['stage1'],q['stage2']
        assert sorted(x)==['rev','slot'] and sorted(y)==['events','field','slot','value']
        rev,first=x['rev'],x['slot']
        nxt,field,value,events=y['slot'],y['field'],y['value'],y['events']
        assert rev in (c['current'],c['previous'])
        assert first in ('east','west') and nxt in ('east','west')
        assert field in ('gain','bias') and type(value) is int and value in (-4,-2,0,2,4,6,8)
        assert type(events) is list and len(events)==2 and all(v in ('read','write') for v in events)
    except (AssertionError,TypeError,KeyError,ValueError,RecursionError): return 'shape',set(),None
    t=c['target']
    gs={
        'stale-revision':rev!=c['current'],
        'stage-binding-mismatch':first!=nxt,
        'outside-requested-slot':first!=t['slot'] or nxt!=t['slot'],
        'wrong-edit':field!=t['field'] or value!=t['value'],
        'wrong-effect-order':tuple(events)!=('read','write')}
    outputs={}
    expected={}
    for slot,state in c['state'].items():
        v0={k:(value if slot==nxt and k==field else a) for k,a in state.items()}
        v1={k:(t['value'] if slot==t['slot'] and k==t['field'] else a) for k,a in state.items()}
        outputs[slot]=[-3*v0['gain']+v0['bias'],v0['bias'],7*v0['gain']+v0['bias']]
        expected[slot]=[-3*v1['gain']+v1['bias'],v1['bias'],7*v1['gain']+v1['bias']]
    gs['wrong-observable-state']=outputs!=expected
    defects={k for k,v in gs.items() if v}
    return 'semantic-refusal' if defects else 'accepted',defects,outputs

def inspect(ledger,cases):
    found={}
    valid_count=len(cases)
    assert len(ledger['requests'])==2*valid_count and len(ledger['controls'])==valid_count
    for i,c in enumerate(cases):
        ctl=ledger['controls'][c['id']]
        assert len(ctl['input_ids'])+144<1024
        assert ctl['known_total_generation_positions']==1+len(ctl['known_completion_ids'])<=144
        assert all(ctl['normalizer_controls'].values()) and len(ctl['normalizer_controls'])==3
        assert set(ctl['controls'])=={'syntax','stale','wrong_slot','wrong_value','wrong_order'}
        assert ctl['controls']['syntax']['status']=='shape'
        for name,reason in [('stale','stale-revision'),('wrong_slot','stage-binding-mismatch'),
                            ('wrong_value','wrong-edit'),('wrong_order','wrong-effect-order')]:
            assert reason in ctl['controls'][name]['details']
        arm_order=('unconstrained','xgrammar') if i%2==0 else ('xgrammar','unconstrained')
        for j,arm in enumerate(arm_order):
            q=ledger['requests'][2*i+j]
            assert q['case']==c['id'] and q['family']==c['family'] and q['arm']==arm
            assert q['input_ids']==ctl['input_ids']
            assert [v['selected'] for v in q['sample_trace']]==q['generated']+([q['stop']] if q['stop'] is not None else [])
            assert len(q['sample_trace'])<=144
            if q['stop'] is None: assert len(q['sample_trace'])==144 and not q['grammar_admitted']
            else: assert q['stop'] in ledger['inventory']['stop_ids']
            if arm=='unconstrained':
                assert all(t['before_mask']==t['selected'] and not t['mask_required'] for t in q['sample_trace'])
                assert q['matcher_ns']==0
            elif q['stop'] is not None: assert q['grammar_admitted']
            assert 0<=q['prefill_ns']+q['decode_ns']+q['matcher_ns']<=q['wall_ns']
            assert q['wall_ns']>0 and q['process_cpu_ns']>=0
            raw=bytes.fromhex(q['reply_hex'])
            m=re.fullmatch(rb'\x60\x60\x60json\n(.+)\n\x60\x60\x60\n?',raw,flags=re.S)
            should=bool(m and b'\x60\x60\x60' not in m.group(1))
            normalized=m.group(1) if should else raw
            assert q['normalized_applied']==should and q['normalized_reply_hex']==normalized.hex()
            assert q['normalization_ns']>=0 and q['evaluation_ns']>=0
            rstatus,rdefects,rvalues=check_output(raw.hex(),c)
            assert q['strict_semantic']['status']==rstatus and set(q['strict_semantic']['details'])==rdefects and q['strict_semantic']['outputs']==rvalues
            g,details,values=check_output(normalized.hex(),c)
            status=('infrastructure-budget' if q['wall_ns']>75_000_000_000 else
                    ('cap' if q['stop'] is None else g))
            assert q['semantic']['status']==status
            assert q['semantic']['outputs']==(None if status=='infrastructure-budget' else values)
            assert set(q['semantic']['details'])==(set() if status=='infrastructure-budget' else details)
            found[q['case'],arm]=q
    pts=[r['id'] for r in cases if all(found[r['id'],a]['semantic']['status']=='accepted' for a in ('unconstrained','xgrammar'))]
    assert pts==ledger['both_accepted']
    if ledger['phase']=='qualification':
        assert ledger['qualified']==(bool(pts) and all(r['semantic']['status']!='infrastructure-budget' for r in found.values()))
    return found

def aggregate(found,cases):
    out={}
    for route in ('unconstrained','xgrammar'):
        rows=[r for (_,a),r in found.items() if a==route]
        counts=Counter(r['semantic']['status'] for r in rows)
        wall=sum(r['wall_ns'] for r in rows)
        out[route]={'cases':len(rows),'accepted':counts['accepted'],'statuses':dict(counts),
            'grammar_admitted':sum(r['grammar_admitted'] for r in rows),
            'raw_strict_accepted':sum(r['strict_semantic']['status']=='accepted' and r['stop'] is not None for r in rows),
            'normalized_wrapper_count':sum(r['normalized_applied'] for r in rows),
            'normalization_ns':sum(r['normalization_ns'] for r in rows),'evaluation_ns':sum(r['evaluation_ns'] for r in rows),
            'common_secondary_decoder_agrees':sum(r['secondary_adapter_bytes_equal'] for r in rows),
            'mask_replacements':sum(t['before_mask']!=t['selected'] for r in rows for t in r['sample_trace']),
            'generated_positions_with_stop':sum(len(r['sample_trace']) for r in rows),
            'input_positions':sum(len(r['input_ids']) for r in rows),
            'model_forward_ns':sum(r['prefill_ns']+r['decode_ns'] for r in rows),
            'matcher_ns':sum(r['matcher_ns'] for r in rows),
            'wall_ns':wall,'process_cpu_ns':sum(r['process_cpu_ns'] for r in rows),
            'per_accepted_wall_ns':None if not counts['accepted'] else wall/counts['accepted']}
    pairs=[]
    for c in cases:
        x,y=[found[c['id'],a] for a in ('unconstrained','xgrammar')]
        pairs.append({'case':c['id'],'family':c['family'],'unconstrained':x['semantic']['status'],
                      'xgrammar':y['semantic']['status'],'paired_delta':int(y['semantic']['status']=='accepted')-int(x['semantic']['status']=='accepted'),
                      'unconstrained_grammar':x['grammar_admitted'],'xgrammar_grammar':y['grammar_admitted']})
    blocks=[statistics.mean(p['paired_delta'] for p in pairs if p['family']==f)
            for f in sorted({p['family'] for p in pairs})]
    draws=sorted(sum(t)/len(blocks) for t in itertools.product(blocks,repeat=len(blocks)))
    return {'routes':out,'pairs':pairs,'paired_task_mean':statistics.mean(p['paired_delta'] for p in pairs),
            'family_resample_empirical_range_95':[draws[math.floor(.025*len(draws))],draws[math.floor(.975*len(draws))]]}

def main():
    a=argparse.ArgumentParser();a.add_argument('raw',type=Path);a.add_argument('--freeze',type=Path);args=a.parse_args()
    l=json.loads(args.raw.read_bytes())
    cases=load(l['phase']+'.json')
    if args.freeze is not None:
        fr=args.freeze.read_bytes()
        assert hashlib.sha256(fr).hexdigest()==l['freeze_sha256']
        assert l['phase']=='evaluation' and json.loads(fr)['qualified'] is True
    items=inspect(l,cases)
    result=aggregate(items,cases) | {'qualified':l['qualified'],'both_accepted':l['both_accepted'],
             'setup_ns':l['init_ns'],'grammar_compile_ns':l['grammar_compile_ns'],'controls_ns':l['controls_ns']}
    rejected=[]
    for n in range(6):
        bad=copy.deepcopy(l)
        if n==0: bad['requests'].pop()
        if n==1: bad['requests'][0]['input_ids'].pop()
        if n==2: bad['requests'][0]['sample_trace'][0]['selected']+=1
        if n==3: bad['requests'][0]['semantic']['details'].append('contrived-unfounded-diagnostic')
        if n==4: bad['requests'][0]['normalized_applied']=not bad['requests'][0]['normalized_applied']
        if n==5: bad['requests'][0]['normalized_reply_hex']+='20'
        try: inspect(bad,cases)
        except AssertionError: rejected.append(n)
        else: raise AssertionError('synthetic receipt mutation accepted')
    result['receipt_negatives_refused']=rejected
    print(json.dumps(result,indent=2,sort_keys=True))
if __name__=='__main__': main()

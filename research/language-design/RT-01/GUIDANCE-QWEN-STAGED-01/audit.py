"""Independent recheck of the recorded conversations, states and measured decode populations."""
import argparse,itertools,json,math,statistics
from pathlib import Path
from judge import assess,known

D=Path(__file__).resolve().parent
def load(p): return json.loads(p.read_bytes())
def take_args():
    ap=argparse.ArgumentParser()
    ap.add_argument('receipt',type=Path)
    return ap.parse_args()

def check(ledger,cases):
    by_id={p['id']:p for p in cases}
    assert len(by_id)==len(cases)
    assert set(ledger['controls'])==set(by_id)
    arm_names=('whole','staged')
    assert len(ledger['requests'])==2*len(cases)
    order=[(p['id'],a) for i,p in enumerate(cases) for a in (arm_names if i%2==0 else tuple(reversed(arm_names)))]
    assert [(r['id'],r['arm']) for r in ledger['requests']]==order
    assert set(order)==set(itertools.product(by_id,arm_names))
    for id, control in ledger['controls'].items():
        assert control['known_positive']==known(by_id[id])
        assert control['max_terminal_tokens_with_stop'] <=32
        assert control['grammar_positive_segments']==4
        assert control['legal_terminal_count']==24
        assert control['prefix_token_ids']
    out={}
    for row in ledger['requests']:
        item=by_id[row['id']]
        assert row['family']==item['family']
        arm=row['arm']
        initial=ledger['controls'][row['id']]['prefix_token_ids']
        prefix=bool(row['logits'] and row['logits'][0]['token_ids'][:len(initial)]==initial)
        assert row['prefix_matches_actual']==prefix
        assert row['wall_ns']>0 and row['cpu_ns']>=0
        assert all(d['positions']>0 and d['wall_ns']>=0 for d in row['native_decodes'])
        if row['status']=='complete':
            verdict,after=assess(row['raw_suffix'],item)
            assert row['verdict']==verdict and row['after']==after and prefix
            assert len(row['output_token_ids'])+1<=32 and row['wall_ns']<=45000000000
            assert row['native_decodes']
        else:
            assert row['verdict']=='infrastructure'
        out[row['id'],arm]=row
    passed=[c['id'] for c in cases if all(out[c['id'],a]['verdict']=='accepted' for a in arm_names)]
    assert ledger['both_accepted']==passed
    if ledger['phase']=='qualification':
        assert ledger['qualified']==(len(passed)>=2 and all(r['status']=='complete' for r in out.values()))
    def total(a):
        rows=[r for (i,k),r in out.items() if k==a]
        counts={k:sum(r['verdict']==k for r in rows) for k in ['accepted','shape','stale','dependent','edit-refused','infrastructure']}
        decode=[d for r in rows for d in r['native_decodes']]
        millis=sum(r['wall_ns'] for r in rows)/1e6
        return {'cases':len(rows),'verdicts':counts,'wall_ns':sum(r['wall_ns'] for r in rows),
                'process_cpu_ns':sum(r['cpu_ns'] for r in rows),
                'native_wall_ns':sum(d['wall_ns'] for d in decode),'native_positions':sum(d['positions'] for d in decode),
                'native_calls':len(decode),'logit_requests':sum(len(r['logits']) for r in rows),
                'guidance_round_trips':sum(r['usage']['round_trips'] for r in rows),
                'visible_output_tokens':sum(len(r['output_token_ids']) for r in rows),
                'elapsed_ms_per_accepted':None if not counts['accepted'] else millis/counts['accepted']}
    pairs=[(c['id'],c['family'],int(out[c['id'],'staged']['verdict']=='accepted')-
        int(out[c['id'],'whole']['verdict']=='accepted')) for c in cases]
    families=sorted({f for _,f,_ in pairs})
    blocks=[statistics.mean(d for _,k,d in pairs if k==f) for f in families]
    resamples=sorted(sum(sample)/len(blocks) for sample in itertools.product(blocks,repeat=len(blocks)))
    return {'phase':ledger['phase'],'qualified':ledger['qualified'],'pairs':pairs,'both_accepted':passed,
            'arms':{a:total(a) for a in arm_names},'pair_mean_task_delta':statistics.mean(d for _,_,d in pairs),
            'paired_family_resample_range_95':[resamples[math.floor(.025*len(resamples))],resamples[math.floor(.975*len(resamples))]],
            'controls_case_count':len(ledger['controls']), 'qualification_wall_ns':ledger['controls_wall_ns'],
            'common_setup_wall_ns':ledger['setup_wall_ns']}

if __name__=='__main__':
    args=take_args()
    ledger=load(args.receipt)
    cases=load(D/(ledger['phase']+'.json'))
    print(json.dumps(check(ledger,cases),indent=2,sort_keys=True))

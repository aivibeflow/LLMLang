"""Reconstruct held-out dispositions and native totals without importing the generator or judge."""
import argparse
from collections import Counter
from copy import deepcopy
import hashlib,json
from pathlib import Path

BASE=Path(__file__).resolve().parent
OPER={'rename_output':'name','set_limit':'limit','set_format':'format','set_window':'window'}
DOM={'name':{'gamma','delta','kappa'},'limit':{'3','7','11'},'format':{'csv','text','json'},'window':{'2','5','9'}}
def content(name): return json.loads((BASE/name).read_bytes())
def predict(output,case):
    if not isinstance(output,str) or len(fields:=output.split('|'))!=4: return ('shape',None)
    op,key,val,rev=fields
    if OPER.get(op)!=key or key not in DOM or val not in DOM[key]: return ('dependent',None)
    if rev!=case['revision']: return ('stale',None)
    before=case['state']
    after={k:v if k!=key else val for k,v in before.items()}
    neg=key!=case['key'] or val!=case['value'] or any(k!=key and after[k]!=v for k,v in before.items())
    return ('edit-refused' if neg else 'accepted',after)

def validate(ledger, freeze, cases):
    assert ledger['qh']==hashlib.sha256(freeze).hexdigest()
    q=json.loads(freeze)
    assert q['qualified'] is True and q['both_accepted']==['dev_a','dev_b']
    assert set(x['id'] for x in cases).isdisjoint(x['id'] for x in q['requests'])
    assert len(cases)==8 and sorted(Counter(r['family'] for r in cases).values())==[2,2,2,2]
    entries={}
    for n,case in enumerate(cases):
        cid=case['id']
        ctl=ledger['controls'][cid]
        full=ctl['prefix']+ctl['known_positive']
        assert ctl['max_terminal_tokens_with_stop']<=32 and ctl['legal_terminal_count']==24
        assert ctl['known_positive'] not in ctl['prefix'] and case['brief'] in ctl['prefix']
        assert predict(ctl['known_positive'],case)[0]=='accepted'
        assert predict(ctl['known_positive'].rsplit('|',1)[0]+'|'+case['stale'],case)[0]=='stale'
        op,key,val,rev=ctl['known_positive'].split('|')
        wrong_key=next(k for k in DOM if k!=key)
        assert predict('|'.join([op,wrong_key,val,rev]),case)[0]=='dependent'
        wrong_val=sorted(DOM[key]-{val})[0]
        assert predict('|'.join([op,key,wrong_val,rev]),case)[0]=='edit-refused'
        route_order=['whole','staged'] if n%2==0 else ['staged','whole']
        pair=ledger['requests'][2*n:2*n+2]
        assert len(pair)==2
        for arm,row in zip(route_order,pair):
            assert row['id']==cid and row['arm']==arm and 'infrastructure'!=row['status']
            assert row['logits'][0]['token_ids'][:len(ctl['prefix_token_ids'])]==ctl['prefix_token_ids']
            assert row['native_decodes'] and all(x['positions']>0 for x in row['native_decodes'])
            assert 0<row['wall_ns']<=45_000_000_000 and row['cpu_ns']>=0 and len(row['output_token_ids'])+1<=32
            verdict,state=predict(row['raw_suffix'],case)
            assert verdict==row['verdict'] and state==row['after']
            entries[cid,arm]=row
    assert len(ledger['requests'])==len(entries)==2*len(cases)
    aggregate={}
    for arm in ('whole','staged'):
        rows=[r for (_,a),r in entries.items() if a==arm]
        aggregate[arm]={'counts':dict(Counter(r['verdict'] for r in rows)),
                        'native_positions':sum(d['positions'] for r in rows for d in r['native_decodes']),
                        'native_calls':sum(len(r['native_decodes']) for r in rows),
                        'elapsed_ns':sum(r['wall_ns'] for r in rows)}
    return aggregate

if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('observed',type=Path)
    ap.add_argument('freeze',type=Path)
    options=ap.parse_args()
    ledger=json.loads(options.observed.read_bytes())
    freeze=options.freeze.read_bytes()
    cases=content('evaluation.json')
    result=validate(ledger,freeze,cases)
    refused=[]
    for defect in ('omit','duplicate','stale_as_success','mismatched_prefix'):
        tampered=deepcopy(ledger)
        if defect=='omit': tampered['requests'].pop()
        elif defect=='duplicate': tampered['requests'].append(deepcopy(tampered['requests'][0]))
        elif defect=='mismatched_prefix': tampered['requests'][0]['logits'][0]['token_ids'][0]=-1
        else:
            r=tampered['requests'][0]
            r['raw_suffix']=tampered['controls'][r['id']]['known_positive'].rsplit('|',1)[0]+'|'+cases[0]['stale']
            r['verdict']='accepted'
        try: validate(tampered,freeze,cases)
        except (AssertionError,KeyError,IndexError): refused.append(defect)
        else: raise AssertionError(f'mutation was accepted: {defect}')
    print(json.dumps({'arms':result,'mutations_refused':refused},indent=2,sort_keys=True))

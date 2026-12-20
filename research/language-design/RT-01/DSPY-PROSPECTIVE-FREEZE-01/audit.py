"""Independent recount from published transcript bytes and declared case records."""
import argparse, hashlib, itertools, json, re
from pathlib import Path
from judge import grade, positive
from copy import deepcopy

HERE=Path(__file__).resolve().parent
FIXED_DIAGNOSTICS={'shape':'Return only the requested JSON.', 'stale':'Use the current revision.',
 'unsupported':'Use only supported arithmetic in x.', 'value':'Correct the expression result.',
 'scope':'Keep the unrequested expression structure.'}

def expected_request(case, arm, diagnostic):
    instruction=read(HERE/'protocol.json')['selection'][arm]
    prologue='Return only JSON with string fields revision and body. Body is an arithmetic expression in x.\n'
    fields=f'Current {case["rev"]}; previous {case["previous"]}; source {case["source"]}.'
    suffix=(' '+FIXED_DIAGNOSTICS[diagnostic]) if diagnostic else ''
    return prologue+instruction+' '+fields+'\n'+case['request']+suffix+'\nReply:'
def read(p): return json.loads(p.read_bytes())
def native(row):
    text=row['native']['stdout']
    if row['native']['code'] or row['native']['stderr_hex']: return None, None, None
    records=text.splitlines()
    first=re.fullmatch(r'prompt ((?:[0-9]+ ?)+)',records[0])
    assert first
    ids=tuple(map(int,first.group(1).split()))
    assert 1<=len(ids)<=192 and ids[0]==1 and all(0<=i<32000 for i in ids)
    pieces=[]
    stop=False
    for record in records[1:]:
        assert not stop
        if record=='stop 1': stop=True; continue
        m=re.fullmatch(r'token ([0-9]+) ((?:[0-9a-f][0-9a-f])*)',record)
        assert m and 0<=int(m.group(1))<32000 and int(m.group(1))!=1
        pieces.append(bytes.fromhex(m.group(2)))
    assert len(pieces)+int(stop)<=64 and (stop or len(pieces)==64)
    return b''.join(pieces),len(pieces)+int(stop),len(ids)

def totals(items):
    return {'calls':len(items),'sampled_positions':sum(row['sampled'] or 0 for row in items),
      'unavailable_token_counts':sum(row['sampled'] is None for row in items),
      'prompt_tokens':sum(native(row)[2] or 0 for row in items),
      'cpu_ns':sum(row['native']['cpu_ns'] for row in items),
      'wall_ns':sum(row['native']['wall_ns'] for row in items)}

def collect(doc,cases):
    ids={item['id']:item for item in cases}
    assert len(ids)==len(cases)
    groups={}
    for row in doc['attempts']:
        case=ids[row['case']]
        assert row['lane'] in doc['arms']
        key=(row['case'],row['lane'])
        rows=groups.setdefault(key,[])
        assert row['attempt']==len(rows)+1
        raw,sampled,_=native(row)
        decision=grade(raw,case) if raw is not None else 'infrastructure'
        assert row['sampled']==sampled and row['verdict']==decision
        assert row['native']['wall_ns']>0 and row['native']['cpu_ns']>=0
        if rows: assert row['diagnostic']==rows[0]['verdict'] and row['prompt']!=rows[0]['prompt']
        else: assert row['diagnostic'] is None
        assert row['prompt']==expected_request(case,doc['arms'][row['lane']],row['diagnostic'])
        assert positive(case) not in row['prompt']
        rows.append(row)
    assert set(groups)==set(itertools.product(ids,doc['arms']))
    for rows in groups.values():
        if doc['phase']=='development' or rows[0]['verdict'] in ('accepted','infrastructure'):
            assert len(rows)==1
        else: assert len(rows)==2
    return groups

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('development',type=Path)
    ap.add_argument('evaluation',type=Path,nargs='?')
    args=ap.parse_args()
    dev=read(args.development)
    cases=read(HERE/'development.json')
    groups=collect(dev,cases)
    scores={}
    for arm in dev['arms']:
        rows=[row for (_,lane),rs in groups.items() if lane==arm for row in rs]
        scores[arm]=[sum(row['verdict']=='accepted' for row in rows),
                     -sum(64 if row['sampled'] is None else row['sampled'] for row in rows),
                     int(arm=='original')]
    assert scores==dev['scores'] and max(scores,key=scores.get)==dev['winner']
    result={'scores':scores,'winner':dev['winner'],'development':totals(dev['attempts'])}
    if args.evaluation:
        ev=read(args.evaluation)
        assert ev['development_sha256']==hashlib.sha256(args.development.read_bytes()).hexdigest()
        assert ev['arms']=={'baseline':'original','selected':dev['winner']}
        held=read(HERE/'evaluation.json')
        assert not set(x['id'] for x in cases)&set(x['id'] for x in held)
        g=collect(ev,held)
        controls=0
        for alter in range(4):
            bad=deepcopy(ev)
            if alter==0: bad['attempts'].pop()
            elif alter==1: bad['attempts'].append(deepcopy(bad['attempts'][0]))
            elif alter==2: bad['attempts'][0]['prompt']+=' unregistered extra text'
            else: bad['attempts'][0]['sampled']=65
            try: collect(bad,held)
            except (AssertionError,ValueError,KeyError): controls+=1
            else: raise AssertionError('altered ledger accepted')
        result['altered_ledger_controls_rejected']=controls
        if ev['arms']['baseline']==ev['arms']['selected']:
            fields=('prompt','verdict','sampled')
            match=0
            for item in held:
                pair=[g[item['id'],a] for a in ('baseline','selected')]
                assert len(pair[0])==len(pair[1])
                for x,y in zip(*pair):
                    assert all(x[k]==y[k] for k in fields)
                    assert x['native']['stdout']==y['native']['stdout']
                    match+=1
            result['identical_arm_reply_pairs']=match
        verdict=lambda c,a,first:any(row['verdict']=='accepted' for row in g[c,a][:1 if first else 2])
        def summary(first):
            delta=[(item['family'],item['id'],int(verdict(item['id'],'selected',first))-
                     int(verdict(item['id'],'baseline',first))) for item in held]
            family=sorted(set(f for f,_,_ in delta))
            blocks=[sum(d for f,_,d in delta if f==k)/sum(f==k for f,_,_ in delta) for k in family]
            samples=sorted(sum(t)/len(blocks) for t in itertools.product(blocks,repeat=len(blocks)))
            return {'per_lane':{a:sum(verdict(h['id'],a,first) for h in held) for a in ev['arms']},
                    'discordances':[r for r in delta if r[2]],
                    'per_family_delta':dict(zip(family,blocks)),
                    'family_bootstrap_empirical_range_95':[samples[int(0.025*len(samples))],samples[min(len(samples)-1,int(.975*len(samples)))]]}
        result['first']=summary(True)
        result['after_repair']=summary(False)
        b=[r for r in ev['attempts'] if r['lane']=='baseline']
        s=[r for r in ev['attempts'] if r['lane']=='selected']
        result['costs']={'baseline':totals(b),'selected_evaluation_only':totals(s),
                         'selected_full_workflow':totals(dev['attempts']+s)}
        for lane,total in [('baseline',b),('selected',dev['attempts']+s)]:
            n=result['after_repair']['per_lane'][lane]
            bits=totals(total)
            result['costs'][lane+'_per_accept']={k:v/n for k,v in bits.items()} if n else None
    print(json.dumps(result, indent=2, sort_keys=True))

if __name__=='__main__': main()

"""Finite independent staged edit interpreter: shape is necessary, not sufficient."""
import json, itertools
from pathlib import Path
D=Path(__file__).resolve().parent
CONFIG=json.loads((D/'common.json').read_text())
CAT=CONFIG['catalog']

def pairs(fields):
    vals=dict(fields)
    if len(fields)!=len(vals): raise ValueError("duplicate key")
    return vals

def control(item):
    t=item['target']
    return {"stage1":{"rev":item['current'],"slot":t['slot']},
            "stage2":{"slot":t['slot'],"field":t['field'],"value":t['value'],"events":CAT['required_events']}}

def verdict(raw,item):
    try:
        x=json.loads(raw,object_pairs_hook=pairs)
        assert type(x) is dict and set(x)=={'stage1','stage2'}
        a,b=x['stage1'],x['stage2']
        assert type(a) is dict and set(a)=={'rev','slot'}
        assert type(b) is dict and set(b)=={'slot','field','value','events'}
        assert a['rev'] in [item['current'],item['previous']] and a['slot'] in CAT['slots']
        assert b['slot'] in CAT['slots'] and b['field'] in CAT['fields']
        assert type(b['value']) is int and b['value'] in CAT['values']
        assert type(b['events']) is list and len(b['events'])==2 and all(v in CAT['event_names'] for v in b['events'])
    except (AssertionError,ValueError,TypeError,RecursionError): return {'status':'shape','details':[],'outputs':None}
    defects=[]
    if a['rev']!=item['current']: defects.append('stale-revision')
    if a['slot']!=b['slot']: defects.append('stage-binding-mismatch')
    if a['slot']!=item['target']['slot'] or b['slot']!=item['target']['slot']: defects.append('outside-requested-slot')
    if b['field']!=item['target']['field'] or b['value']!=item['target']['value']: defects.append('wrong-edit')
    if b['events']!=CAT['required_events']: defects.append('wrong-effect-order')
    actual={k:dict(v) for k,v in item['state'].items()}
    actual[b['slot']][b['field']]=b['value']
    points=(-3,0,7)
    outputs={slot:[actual[slot]['gain']*i+actual[slot]['bias'] for i in points] for slot in CAT['slots']}
    tgt=item['target']
    expected={}
    for slot,value in item['state'].items():
        gain=tgt['value'] if slot==tgt['slot'] and tgt['field']=='gain' else value['gain']
        bias=tgt['value'] if slot==tgt['slot'] and tgt['field']=='bias' else value['bias']
        expected[slot]=[gain*i+bias for i in points]
    if outputs!=expected: defects.append('wrong-observable-state')
    return {'status':'semantic-refusal' if defects else 'accepted','details':defects,'outputs':outputs}

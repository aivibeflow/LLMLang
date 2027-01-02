"""Separate replay of intentional counterexamples, independent of the fault driver."""
from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
import json
import sys
from audit import ROOT, normal, transaction, truth
from fixtures import sessions

SLOTS={'temporary':[1,6,14],'popped':[1,15,17,28,29],'discharge':[1,11,14],'ignored':[0,2]}


def reply(t):
    return t.get('reply',t['first'])


def validate(data):
    rows=iter(data)
    header=next(rows)
    assert header['protocol']=='c67bb8a354adc58d8de0d9e7a3d5820d2ee756db'
    for key,file in [('source','worker.cpp'),('driver','faults.py')]:
        assert sha256((ROOT/file).read_bytes()).hexdigest()==header[key]
    builds=[next(rows) for _ in range(5)]
    assert [b['build'] for b in builds]==['original',*SLOTS]
    assert builds[0]['source']==header['source']
    for label in ('binary','source'):
        assert len({b[label] for b in builds})==5
    totals=Counter()
    for case,n,base,ops in sessions():
        for name,slots in SLOTS.items():
            r=next(rows)
            assert (case,name)==(r['case'],r['fault'])
            commands=[['push',base,'none','RUN']]+[ops[i] for i in slots]
            state=[]
            good,bad=r['clean'],r['mutant']
            a,b=[tx[0]['first']['pid'] for tx in (good,bad)]
            for i,(cmd,t,u) in enumerate(zip(commands,good,bad,strict=True)):
                prior=state
                state,ref,_=transaction(t,a,state,cmd,Counter())
                if i<len(commands)-2:
                    assert normal(t)==normal(u)
                    transaction(u,b,prior,cmd,Counter())
                elif i==len(commands)-2:
                    try:
                        transaction(u,b,prior,cmd,Counter())
                    except AssertionError:
                        pass
                    else:
                        raise AssertionError('fault passed')
                    fault=reply(u)
                    assert fault['pid']==b and t['wire']==u['wire']
                    assert fault['signal']==ref['signal']
                    if 'sent' in t:
                        expected=normal(t)['first']
                        if name=='temporary':
                            expected['private']=deepcopy(prior)
                            expected['private'][-1][1].extend(e[1:] for e in expected['prefix'] if e[0]==5)
                        if name=='popped':
                            expected['private']=fault['state']
                        assert expected==normal(u)['first'] and t['sent']==u['sent']
                    if name=='ignored':
                        assert ref['status']=='CANCELLED' and fault['status']=='SAT'
                        assert fault['signal']==10 and fault['state']!=state
                        assert frozenset(fault['model']) in truth(base)
                    else:
                        assert fault['status']==ref['status'] and fault['events']==ref['events']
                        assert len(fault['state'])==len(state)==1
                        raw,learned=fault['state'][0]
                        assert raw==base and [4] in learned and [4] not in state[0][1]
                        if name=='discharge':
                            assert fault['status']=='CANCELLED' and fault['signal']==10
                    # Check the final solve separately relative to the corrupted DB.
                    broken=[[raw+learned,[]] for raw,learned in fault['state']]
                else:
                    # Flatten only for proof checking, keeping exact reason order.
                    assert u['first']['pid']==b and u['wire']==t['wire']
                    from audit import replay
                    last=reply(u)
                    added,_=replay(broken,[[v] for v in cmd[1]],last,False,Counter())
                    assert ref['status']=='SAT'
                    if name=='ignored':
                        assert last['status']=='SAT'
                    else:
                        assert last['status']=='UNSAT' and added[-1:]==[[]]
                        assert -4 in ref['model'] and not truth(base+[[v] for v in cmd[1]]+[[4]])
                    totals[name]+=1
            push,fresh=r['fresh']
            p=push['first']['pid']
            flat=base+[[v] for v in commands[-1][1]]
            lone,_,_=transaction(push,p,[],['push',flat,'none','RUN'],Counter())
            _,answer,_=transaction(fresh,p,lone,['solve',[],'none','RUN'],Counter())
            assert answer['status']=='SAT'
    assert 0<next(rows)['seconds']<=300 and next(rows,None) is None
    return totals


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    print(dict(validate(map(json.loads,gzip.open(sys.argv[1])))))

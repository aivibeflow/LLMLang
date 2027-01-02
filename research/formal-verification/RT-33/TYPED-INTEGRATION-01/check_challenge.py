"""Rebuild the single-edit cache intervention and live cancellation timeline."""
from copy import deepcopy
import gzip
from itertools import product
import json
import sys

from audit_integration import HEADER, pin, render, transcript, hash_obj
import roster

SUP='0dd0d58e26ab5c02b936c5fab7b0ebf16c50feb1'


def subject(job,rev,kind,engine,route):
    cmds=[[op,list(xs)] for op,xs in roster.commands(kind)]
    wire='\n'.join(HEADER+[render(*c) for c in cmds]+['(exit)',''])
    return dict(job=job,revision=rev,kind=kind,route=route,source=roster.source(kind),
                profile='bool7-v1',solver=engine,binary=roster.BINS[engine],wire=wire,commands=cmds,
                policy='model+rup' if engine=='session' else 'model+status',budget=[len(wire),0],
                cancel='',algorithm=pin('execute.py'),checker=pin('admission.py'),
                adapter=pin('interface.py'),cache=pin('store.py'),base=roster.PIN)


def isolated(item,engine,scope,expect):
    fresh,=item
    assert fresh['ns']>0
    sol,_=transcript(fresh['log'],[['assert',row] for row in scope]+[['check',[]]],engine)
    assert sol[0][0]==expect


def client(rows):
    assert rows[0]==dict(protocol=SUP,driver=pin('live.py'),binary=roster.BINS['session'])
    for x,(route,match) in zip(rows[1:-1],product(('typed','text'),(True,False)),strict=True):
        job='client-'+route
        assert x['route']==route and x['match']==match
        assert x['subject']==subject(job,1,'cut','session',route)
        pid=x['log']['pid']
        events=[[ 'cancel',job,False],['dispatch',job,pid],['ready',job,pid],
                ['cancel',job if match else 'unrelated',match],
                ['signal',pid,10 if match else 12],['return','CANCELLED' if match else 'SAT']]
        if match:
            events.append(['retry','SAT'])
        events.append(['cancel',job,False])
        assert events==[e[1:] for e in x['events']]
        times=[e[0] for e in x['events']]
        assert times==sorted(set(times))
        ans,scope=transcript(x['log'],x['subject']['commands'],'session','low' if match else 'recover')
        assert ans==x['answers'] and x['published']==[['retry' if match else 'initial',ans[-1]]]
        assert ans[-1][0]=='SAT'
        isolated(x['isolated'],'session',scope[0],'SAT')
    print('4 live calls, 2 target cancellations, 2 wrong IDs, 8 inactive requests refused')


def challenge(rows,strong):
    assert rows[0]==dict(protocol=SUP,checker=pin('admission.py'),driver=pin('challenge.py'))
    for x,(engine,route) in zip(rows[1:-1],product(('z3','cvc5'),('typed','text')),strict=True):
        job=f'{engine}-{route}-alter'
        assert x['job']==job
        o,a,h,p,n=[x[k] for k in ('original','altered_cache_fixture','restored','pending','new')]
        for i,r in enumerate((o,n)):
            s=subject(job,i+1,('edit','base')[i],engine,route)
            assert r['value']['subject']==s and r['key']==hash_obj(s)
            assert not r['hit'] and r['result']=='stored'
            ans,scope=transcript(r['value']['log'],s['commands'],engine)
            assert ans==r['value']['answers'] and ans[0][0]==('SAT','UNSAT')[i]
            isolated(x['isolated'][i],engine,scope[0],ans[0][0])
        bad=deepcopy(o['value'])
        io=bad['log']['io']
        assert io[-4]==['out','sat'] and io[-3][1].startswith('(get-value')
        io[-4:-1]=[['out','unsat']]
        bad.update(hash=hash_obj(bad['log']),answers=[['UNSAT',[]]])
        assert bad==a['value'] and a['result']==('invalid' if strong else 'hit')
        assert all(r['hit'] and r['key']==o['key'] for r in (a,h,p))
        assert h['value']==p['value']==o['value'] and h['result']=='hit' and p['result']=='stale'
        assert p['times'][2]<n['times'][0]<n['times'][3]<p['times'][3]
        old,new=o['key'],n['key']
        ledger=[[1,old,'stored']]+([] if strong else [[1,old,'hit']])
        assert x['after_injection']==dict(live=[1,old],keys=[old],ledger=ledger)
        assert x['final']==dict(live=[2,new],keys=sorted([old,new]),
                               ledger=ledger+[[1,old,'hit'],[2,new,'stored']])
    print('4 altered statuses,',0 if strong else 4,'false hits, 4 valid restores, 4 stale refusals')


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    rows=list(map(json.loads,gzip.open(sys.argv[1])))
    assert 0<rows[-1]['seconds']<=300
    if sys.argv[2]=='client':
        client(rows)
    else:
        challenge(rows,sys.argv[2]=='strong')

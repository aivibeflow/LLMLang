"""Offline acceptance. No interface, storage, controller or admission imports."""
from collections import Counter, defaultdict
from copy import deepcopy
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys
import roster

ROOT=Path(__file__).resolve().parent
SAT=ROOT.parent/'SAT-INCREMENTAL-01'
sys.path.insert(0,str(SAT))
from audit import transaction
P='b9d531b6f88bd662a4a143e74a6ac180bb6762b7'
NAMES=['x'+str(i) for i in range(1,8)]
HEADER=['(set-logic QF_UF)']+['(declare-const '+n+' Bool)' for n in NAMES]


def hash_obj(x):
    return sha256(json.dumps(x,sort_keys=True,separators=(',',':')).encode()).hexdigest()


def pin(name):
    return sha256((ROOT/name).read_bytes()).hexdigest()


def render(op,args):
    terms=[NAMES[x-1] if x>0 else '(not '+NAMES[-x-1]+')' for x in args]
    if op=='check':
        return '(check-sat-assuming (%s))'%' '.join(terms) if terms else '(check-sat)'
    if op=='assert':
        expr=terms[0] if len(terms)==1 else '(or %s)'%' '.join(terms)
        return '(assert %s)'%expr
    assert op in ('push','pop') and not args
    return f'({op} 1)'


def models(rows):
    return {bits for bits in range(128) if all(any(bool(bits & (1<<(abs(x)-1)))==(x>0)
            for x in clause) for clause in rows)}


def verify_answer(result,clauses):
    status,model=result
    allowed=models(clauses)
    if status=='SAT':
        assert [abs(x) for x in model]==list(range(1,8))
        assert sum(1<<(x-1) for x in model if x>0) in allowed
    else:
        assert status=='UNSAT' and not allowed and not model


def transcript(log,commands,engine,mode='normal'):
    stream=iter(log['io'])
    assert log['pid']>0 and log['exit']==0 and not log['stderr']
    def read(tag):
        t,v=next(stream)
        assert t==tag
        return v
    native=engine=='session'
    state=[]
    def one(op,arg,action='RUN'):
        nonlocal state
        t=dict(wire=read('in'),first=json.loads(read('out')))
        if action!='RUN':
            t.update(sent=read('signal'),reply=json.loads(read('out')))
        state,reply,_=transaction(t,log['pid'],state,[op,arg,
                'none' if action=='RUN' else 'analysis',action],Counter())
        return [reply['status'],reply['model']]
    if native:
        assert not log['argv']
    else:
        limit=mode=='low'
        argv=(['-in','-smt2']+(['rlimit=1'] if limit else []) if engine=='z3' else
              ['--lang=smt2','--incremental','--produce-models']+(['--rlimit-per=1'] if limit else []))
        assert log['argv']==argv and [read('in') for _ in HEADER]==HEADER
    frames=[[]]
    answers=[]
    scopes=[]
    for op,args in commands:
        if not native:
            assert read('in')==render(op,args)
        if op=='push':
            if native and len(frames)>len(state):
                one("push",frames[-1])
            frames.append([])
        elif op=='pop':
            frames.pop()
            if native:
                one('pop',[])
        elif op=='assert':
            frames[-1].append(args)
        else:
            clauses=sum(frames,[])+[[x] for x in args]
            scopes.append(clauses)
            if native:
                if len(frames)>len(state):
                    one('push',frames[-1])
                assert [f[0] for f in state]==frames
                action={'low':'CANCEL','recover':'CONTINUE'}.get(mode,'RUN')
                result=one('solve',args,action)
                if action=='CANCEL':
                    assert result==['CANCELLED',[]]
                    answers.append(result)
                    result=one('solve',args)
            else:
                status=read('out')
                m=[]
                if status=='sat':
                    assert read('in')=='(get-value ('+' '.join(NAMES)+'))'
                    text=read('out')
                    tokens=re.sub(r'[()]',' ',text).split()
                    assert tokens[::2]==NAMES and len(tokens)==14
                    assert set(tokens[1::2])<={'true','false'}
                    m=[i if b=='true' else -i for i,b in enumerate(tokens[1::2],1)]
                if mode=='low':
                    assert status=='unknown' and read('in')=='(get-info :reason-unknown)'
                    assert read('out')==('(:reason-unknown resourceout)' if engine=='cvc5' else
                                         '(:reason-unknown "max. resource limit exceeded")')
                result=[status.upper(),m]
            if mode!='low' or native:
                verify_answer(result,clauses)
            answers.append(result)
    if not native:
        assert read('in')=='(exit)'
    assert next(stream,None) is None
    return answers,scopes


def check(rows):
    stream=iter(rows)
    header=next(stream)
    assert header['protocol']==P and header['binaries']==roster.BINS
    for f in ['protocol.md','roster.py']:
        checkout=subprocess.check_output(['git','show',P+':research/formal-verification/RT-33/TYPED-INTEGRATION-01/'+f])
        assert (ROOT/f).read_bytes()==checkout
    assert set(header['inputs'])==set('worker.cpp protocol.md roster.py collect.py interface.py execute.py admission.py store.py'.split())
    for f,h in header['inputs'].items():
        assert h==sha256(((SAT if f=='worker.cpp' else ROOT)/f).read_bytes()).hexdigest()
    count=Counter()
    cost=defaultdict(list)
    def row(test,job):
        x=next(stream)
        assert (x['test'],x['job'])==(test,job)
        count[test]+=1
        return x
    def attempt(r,job,kind,revision,outcome,hit=False,fresh=None,mode='normal'):
        engine,route=job.split('-')[:2]
        cmd=[[op,list(xs)] for op,xs in roster.commands(kind)]
        wire='\n'.join(HEADER+[render(*p) for p in cmd]+['(exit)',''])
        s=r['value']['subject']
        assert s==dict(job=job,revision=revision,kind=kind,route=route,solver=engine,
             source=roster.source(kind),binary=roster.BINS[engine],profile='bool7-v1',
             wire=wire,commands=cmd,policy='model+rup' if engine=='session' else 'model+status',
             budget=[len(wire),int(mode=='low' and engine!='session')],
             cancel=(job if mode=='low' else 'unrelated') if engine=='session' and mode!='normal' else '',
             algorithm=pin('execute.py'),adapter=pin('interface.py'),cache=pin('store.py'),
             checker=pin('admission.py'),base=roster.PIN)
        assert r['key']==hash_obj(s) and r['hit'] is hit and r['result']==outcome
        assert sorted(r['times'])==r['times']
        v=r['value']
        assert v['hash']==hash_obj(v['log'])
        answers,scopes=transcript(v['log'],cmd,engine,mode)
        assert answers==v['answers']
        count['lookup' if hit else 'dispatch']+=1
        count[outcome]+=1
        if fresh is not None:
            for ref,expected,cnf in zip(fresh,answers[-len(scopes):],scopes,strict=True):
                assert ref['ns']>0 and ref['log']['pid']!=v['log']['pid']
                a,_=transcript(ref['log'],[['assert',c] for c in cnf]+[['check',[]]],engine)
                assert a[0][0]==expected[0]
                count['isolated_'+a[0][0]]+=1
                count['different_valid_models']+=a[0][1]!=expected[1]
        return answers
    def db(x,current,ledger):
        assert x['live']==[current['value']['subject']['revision'],current['key']]
        assert x['ledger']==[[r['value']['subject']['revision'],r['key'],r['result']] for r in ledger]
        assert x['keys']==sorted({r['key'] for r in ledger})
    def attacks(x,kind,engine):
        controls=x['controls']
        last='model' if kind=='edit' else ('proof' if engine=='session' else 'promotion')
        assert set(controls)==set('origin polarity dependency algorithm binary checker scope revision'.split())|{last}
        for key,r in controls.items():
            assert r['result']=='invalid' and r['hit'] and r['key']==x['cold']['key']
            changed=r['value']
            good=x['cold']['value']
            if key in ('proof','model'):
                assert changed['hash']==hash_obj(changed['log'])
                try:
                    transcript(changed['log'],good['subject']['commands'],engine)
                except (AssertionError,StopIteration,ValueError,IndexError):
                    pass
                else:
                    raise AssertionError('corruption survived oracle')
            else:
                altered=deepcopy(good)
                s=altered['subject']
                if key in ('origin','polarity','dependency'):
                    s['source'][key]='other'
                elif key=='scope':
                    s['commands'][-1][1].append(7)
                elif key=='promotion':
                    s['policy']='model+rup'
                else:
                    s[key]='bad'
                assert changed==altered and hash_obj(s)!=r['key']
            count['invalid']+=1
    engines=('session','z3','cvc5')
    routes=('typed','text')
    for kind in ('base','edit','alias','positive','dependency','assumption','scope','session'):
        cold=[]
        warm=[]
        for engine,route in product(engines,routes):
            job=f'{engine}-{route}-{kind}'
            x=row('matrix',job)
            c,h=x['cold'],x['warm']
            ans=attempt(c,job,kind,1,'stored',fresh=x['fresh'])
            attempt(h,job,kind,1,'hit',True)
            assert c['value']==h['value']
            cold.append(c['times'])
            warm.append(h['times'])
            for suffix,r in [('cold',c),('warm',h)]:
                cost[engine+'_'+suffix].append(r['times'][-1]-r['times'][0])
            cost[engine+'_isolated'].append(sum(f['ns'] for f in x['fresh']))
            count.update(engine+'_'+a[0] for a in ans)
            if kind in ('base','edit'):
                attacks(x,kind,engine)
            db(x['db'],h,[c,h])
        for wave in (cold,warm):
            assert max(t[0] for t in wave)<min(t[-1] for t in wave)
    for engine,route in product(engines,routes):
        job=f'{engine}-{route}-cut'
        x=row('capability',job)
        a,b=x['low'],x['recovery']
        attempt(a,job,'cut',1,'unresolved',mode='low')
        attempt(b,job,'cut',2,'stored',mode='recover',fresh=x['isolated'])
        db(x['low_db'],a,[])
        db(x['db'],b,[b])
        refused=dict(profile='profile',proof='evidence',origin='subject',short='bytes',pop='underflow',option='command')
        refused.update({'limit':'resource'} if engine=='session' else {'cancel':'cancel'})
        refused.update(dict(symbol='literal',sort='literal') if route=='typed' else
                       dict(symbol='canonical',sort='header',noncanonical='header'))
        assert x['refused']==refused
        count['refusals']+=len(refused)
        for kind,prime,order in product(('edit','alias'),(False,True),('old','new')):
            job=f'{engine}-{route}-{kind}-{prime}-{order}'
            x=row('race',job)
            p,o,n,h=[x[k] for k in ('prime','old','new','hit')]
            if prime:
                attempt(p,job,'base',1,'stored')
                assert p['value']==o['value']
            else:
                assert p is None
            old=attempt(o,job,'base',1,'stale',prime,x['isolated'][0])
            new=attempt(n,job,kind,2,'stored',fresh=x['isolated'][1])
            assert old[0][0]=='UNSAT' and new[0][0]==('SAT' if kind=='edit' else 'UNSAT')
            assert (o['value']['subject']['wire']==n['value']['subject']['wire'])==(kind=='alias')
            assert o['times'][2]<n['times'][0]<n['times'][2]<o['times'][3]
            assert (o['times'][3]<n['times'][3])==(order=='old')
            attempt(h,job,kind,2,'hit',True)
            assert n['value']==h['value']
            db(x['db'],n,([p] if prime else [])+[n,h])
        job=f'{engine}-{route}-duplicate'
        x=row('writers',job)
        both=sorted(x['both'],key=lambda r:r['times'][3])
        assert len(both)==2 and max(t['times'][2] for t in both)<min(t['times'][3] for t in both)
        assert {t['result'] for t in both}=={'stored','duplicate'}
        first,second=sorted(both,key=lambda r:r['result'],reverse=True)
        attempt(first,job,'edit',1,'stored',fresh=x['isolated'])
        attempt(second,job,'edit',1,'duplicate')
        attempt(x['hit'],job,'edit',1,'hit',True)
        assert x['hit']['value']==first['value']
        db(x['db'],first,[first,second,x['hit']])
    assert 0<next(stream)['seconds']<=300 and next(stream,None) is None
    return dict(counts=count,median_ms={k:round(statistics.median(v)/1e6,3) for k,v in cost.items()})


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('assertions required')
    print(json.dumps(check(list(map(json.loads,gzip.open(sys.argv[1])))),sort_keys=True))

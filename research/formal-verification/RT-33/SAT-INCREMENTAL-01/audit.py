"""Offline oracle. No producer import. The command roster is shared."""
from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess
import sys
from fixtures import sessions

ROOT = Path(__file__).resolve().parent
PIN = '08f268cd10b1018dcfe8881eaf1aeb0c36a36a4b'
DOMAIN = [frozenset(s*i for i,s in enumerate(bits,1)) for bits in product([-1,1],repeat=7)]


def truth(cnf):
    return [m for m in DOMAIN if all(m.intersection(c) for c in cnf)]


def rup(db, row):
    # Unit closure on the negation of the candidate. No reason hints.
    facts = {-v for v in row}
    while True:
        units = set()
        for c in db:
            if facts.intersection(c):
                continue
            rest = set(c)-{-v for v in facts}
            if not rest:
                return True
            if len(rest)==1:
                units.update(rest)
        if units.intersection(-x for x in units):
            return True
        if not units-facts:
            return False
        facts |= units


def replay(state, assumptions, reply, partial, stats):
    original,db,saved = [],[],set()
    for raw,learned in state:
        original.extend(raw)
        db.extend(raw)
        for c in learned:
            assert rup(db,c) and all(m.intersection(c) for m in truth(original))
            saved.add(len(db))
            db.append(c)
    db.extend(assumptions)
    models = truth(original+assumptions)
    assert models==truth(db)
    trail = {}
    current = None
    additions = []
    result = reply['status']
    for event in reply['events']:
        kind,*args = event
        facts = set(trail)
        if kind in (1,2):
            lit,ref = args
            assert current is None and 1<=abs(lit)<=7 and lit not in facts and -lit not in facts
            if kind==1:
                assert ref==-1 and lit==-min(set(range(1,8))-{abs(x) for x in facts})
                assert all(facts.intersection(c) or len(set(c)-{-v for v in facts})>=2 for c in db)
            else:
                assert 0<=ref<len(db) and lit in db[ref]
                assert all(x==lit or -x in facts for x in db[ref])
                if ref in saved:
                    stats['warm_units']+=1
            trail[lit]=ref
        elif kind==3:
            ref, = args
            assert current is None and 0<=ref<len(db)
            current = set(db[ref])
            assert all(-v in facts for v in current)
        elif kind==4:
            pivot,ref,*res = args
            assert current is not None and -pivot in current
            assert trail[pivot]==ref and 0<=ref<len(db) and pivot in db[ref]
            assert pivot==next(x for x in reversed(trail) if trail[x]>=0 and -x in current)
            current = (current-{-pivot}) | (set(db[ref])-{pivot})
            assert current==set(res) and len(current)==len(res)
        else:
            assert kind==5 and current==set(args) and len(args)==len(current)
            assert all(trail[-x]==-1 for x in args)
            assert rup(db,args) and all(m.intersection(args) for m in models)
            additions.append(args)
            db.append(args)
            current = None
            trail.clear()
    if partial:
        assert reply['events'][-1][0]==4 and additions and current
        assert any(trail[-x]>=0 for x in current)
    elif result!='CANCELLED':
        assert current is None
        if models:
            assert result=='SAT' and frozenset(reply['model']) in models
            assert [abs(x) for x in reply['model']]==list(range(1,8))
            assert set(trail)==set(reply['model'])
        else:
            assert result=='UNSAT' and not reply['model'] and additions[-1:]==[[]]
    return additions,db


def transaction(tx, pid, state, command, stats):
    op,arg,cut,action = command
    rows = [[x] for x in arg] if op=='solve' else arg
    tokens = tx['wire'].split()
    assert tokens[:2]==[op,cut]
    assert list(map(int,tokens[2:]))==[len(rows)]+sum([c+[0] for c in rows],[])
    first = tx['first']
    assert first['pid']==pid
    reply = tx.get('reply',first)
    assert reply['pid']==pid
    cancel = action=='CANCEL'
    if action=='RUN':
        assert set(tx)=={'first','wire'} and reply['signal']==0
    else:
        assert set(tx)=={'wire','first','sent','reply'}
        assert first['pause']==cut and tx['sent']==reply['signal']==(10 if cancel else 12)
        prefix = first['prefix']
        assert prefix==reply['events'][:len(prefix)]
        if cancel:
            assert prefix==reply['events']
        if cut=='analysis':
            adds,work = replay(state,rows,dict(status='CANCELLED',events=prefix),True,Counter())
            scratch=deepcopy(state)
            if not rows:
                scratch[-1][1].extend(adds)
            assert first['work']==work and first['private']==scratch
        elif cut=='discharge':
            assert rows and first['private']==state and not first['work']
            assert prefix==reply['events'] and any(x[0]==5 for x in prefix)
        else:
            assert cut=='pop' and first['private']==state[:-1] and not first['work']
    next_state=deepcopy(state)
    additions=[]
    if op=='solve':
        additions,_=replay(state,rows,reply,cancel and cut=='analysis',stats)
        if not rows:
            next_state[-1][1].extend(additions)
    else:
        assert not reply['events'] and not reply['model']
        if op=='push':
            next_state.append([rows,[]])
        else:
            assert op=='pop' and len(state)>1
            next_state.pop()
        assert cancel or reply['status']=='OK'
    if cancel:
        assert reply['status']=='CANCELLED' and not reply['model']
        next_state=state
    else:
        assert reply['status']!='CANCELLED'
    assert reply['state']==next_state
    return next_state,reply,additions


def normal(tx):
    return {k:({x:y for x,y in v.items() if x!='pid'} if isinstance(v,dict) else v)
            for k,v in tx.items()}


def audit(data):
    records=iter(data)
    totals=Counter()
    for case,n,base,ops in sessions():
        assert n==7
        clean={}
        interrupted={}
        for arm in ('interrupt','clean'):
            pid=None
            state=[]
            for index,cmd in enumerate([['push',base,'none','RUN']]+ops,-1):
                op,arg,cut,action=cmd
                if arm=='clean' and action=='CANCEL':
                    continue
                row=next(records)
                assert (row['case'],row['arm'],row['index'])==(case,arm,index)
                assert set(row)==({'case','arm','index','tx','fresh'} if op=='solve'
                                  else {'case','arm','index','tx'})
                tx=row['tx']
                pid=pid or tx['first']['pid']
                old=state
                state,reply,adds=transaction(tx,pid,state,cmd,totals)
                if action=='CANCEL':
                    totals['cancel_'+cut]+=1
                    interrupted[index]=tx['first']
                elif arm=='interrupt':
                    clean[index]=normal(tx)
                    if action=='CONTINUE':
                        original=interrupted[index-(2 if cut=='pop' else 1)]
                        assert original==tx['first']
                else:
                    assert clean[index]==normal(tx)
                    totals['identical_transactions']+=1
                if op!='solve':
                    if index==28:
                        assert [4] in old[-1][1] and all([4] not in f[1] for f in state)
                    continue
                clauses=sum((f[0] for f in old),[])+[[x] for x in arg]
                push,fresh=row['fresh']
                child=push['first']['pid']
                assert child!=pid
                lone,_,_=transaction(push,child,[],['push',clauses,'none','RUN'],Counter())
                _,ref,proof=transaction(fresh,child,lone,['solve',[],'none','RUN'],Counter())
                totals['fresh_'+ref['status']]+=1
                if action=='CANCEL':
                    totals['cancel_target_'+ref['status']]+=1
                    continue
                assert reply['status']==ref['status']
                totals[ref['status']]+=1
                if ref['status']=='SAT':
                    totals['same_model']+=reply['model']==ref['model']
                else:
                    totals['same_new_refutation_rows']+=adds==proof
                if index in (6,12):
                    assert [4] in adds and state==old
                if index in (14,29,31):
                    assert not truth(clauses+[[4]]) and -4 in reply['model']
                    totals['scope_witnesses']+=1
                if index in (2,18):
                    assert not adds and proof
                    assert any(e[0]==2 and e[1]==(1 if index==2 else 4)
                               for e in reply['events'])
            assert len(state)==1 and [1] in state[0][1]
    assert next(records,None) is None and totals['warm_units']>0
    return totals


def controls(data):
    tested=[]
    def reject(name,change):
        copy=deepcopy(data[:35])
        change(copy)
        try:
            # Append untouched suffix so failure cannot follow from an incomplete roster.
            audit(copy+data[35:])
        except (AssertionError,KeyError,StopIteration,IndexError):
            tested.append(name)
        else:
            raise ValueError(name)
    def result(rows,i):
        tx=rows[i+1]['tx']
        return tx.get('reply',tx['first'])
    reject('omit',lambda d:d.pop(4))
    reject('duplicate',lambda d:d.insert(1,d[0]))
    reject('reorder',lambda d:d.reverse())
    reject('missing signal',lambda d:d[1]['tx'].pop('sent'))
    reject('false SAT',lambda d:result(d,0).update(status='SAT'))
    reject('wrong model',lambda d:result(d,2)['model'].__setitem__(0,-1))
    reject('lost assumption',lambda d:d[4]['tx'].update(wire='solve none 0'))
    reject('bad resolution',lambda d:next(e for e in result(d,1)['events'] if e[0]==4).append(7))
    reject('missing empty row',lambda d:result(d,3)['events'].pop())
    reject('partial commit',lambda d:result(d,0)['state'][0][1].append([1,2]))
    reject('leak temporary',lambda d:result(d,6)['state'][0][1].append([4]))
    reject('leak popped',lambda d:result(d,28)['state'][0][1].append([4]))
    reject('cancelled pop',lambda d:result(d,26)['state'].pop())
    reject('new PID',lambda d:result(d,2).update(pid=-1))
    reject('false fresh verdict',lambda d:d[4]['fresh'][1]['first'].update(status='SAT'))
    return tested


def main(path):
    first,*rows,last=map(json.loads,gzip.open(path))
    assert first['protocol']==PIN and 0<last['seconds']<=300
    for name,h in first['inputs'].items():
        assert sha256((ROOT/name).read_bytes()).hexdigest()==h
    for name in ['fixtures.py','protocol.md']:
        pinned=subprocess.check_output(['git','show',PIN+':research/formal-verification/RT-33/SAT-INCREMENTAL-01/'+name])
        assert pinned==(ROOT/name).read_bytes()
    print(json.dumps(dict(counts=audit(rows),rejections=controls(rows)),sort_keys=True))


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    main(sys.argv[1])

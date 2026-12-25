"""Live paired process runs. Each schedule uses a unique logical job."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from dataclasses import replace
import gzip
from itertools import product
import json
import os
from pathlib import Path
import platform
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from threading import Barrier, Event
import time

from interface import Command, HERE, SESSION, Refusal, digest, request, sha
from execute import run
from roster import KINDS, ENGINES, ROUTES, BINS
from store import activate, execute, init, prepare

PIN='b9d531b6f88bd662a4a143e74a6ac180bb6762b7'


def snapshots(path,job):
    with sqlite3.connect(path) as db:
        live=db.execute('select revision,subject from active where job=?',(job,)).fetchone()
        rows=db.execute('select revision,subject,disposition from ledger where job=? order by id',(job,)).fetchall()
        keys=[key for key,payload in db.execute('select subject,payload from receipts')
              if json.loads(payload)['subject']['job']==job]
        return dict(live=live,ledger=rows,keys=sorted(keys))


def fresh(bins,req):
    # Each isolated check sees the full current formula, with assumptions as units.
    frames=[[]]
    logs=[]
    from interface import negotiate
    for c in negotiate(req)[0]:
        if c.op=='assert':
            frames[-1].append(c)
        elif c.op=='push':
            frames.append([])
        elif c.op=='pop':
            frames.pop()
        else:
            flat=sum(frames,[])+[Command('assert',(i,)) for i in c.args]+[Command('check')]
            t=time.perf_counter_ns()
            log=run(bins[req.engine],replace(req,resource=0,cancel=''),flat)
            logs.append(dict(log=log,ns=time.perf_counter_ns()-t))
    return logs


def refusals(req):
    proposals={'short':replace(req,limit=req.limit-1),'profile':replace(req,profile='generic'),
               'proof':replace(req,evidence='certified'),
               'origin':replace(req,source=dict(req.source,origin='swapped'))}
    if req.engine=='session':
        proposals['limit']=replace(req,resource=1)
    else:
        proposals['cancel']=replace(req,cancel=req.job)
    if req.route=='text':
        for k,wire in [('sort',req.program.replace('Bool','Int',1)),
                       ('symbol',req.program.replace('(not x1)','(not x8)')),
                       ('pop',req.program.replace('(exit)','(pop 1)\n(exit)')),
                       ('option',req.program.replace('(exit)','(reset)\n(exit)')),
                       ('noncanonical',req.program.replace('(exit)','(exit) '))]:
            proposals[k]=replace(req,program=wire,limit=len(wire))
    else:
        for name,cmd in [('symbol',Command('check',(8,))),('pop',Command('pop')),
                         ('option',Command('reset')),('sort',Command('assert',(True,)))]:
            proposals[name]=replace(req,program=req.program+(cmd,),limit=4096)
    outcomes={}
    for name,test in proposals.items():
        try:
            prepare(test)
        except Refusal as e:
            outcomes[name]=str(e)
        else:
            raise AssertionError(name)
    return outcomes


def challenge(db,bins,req,out):
    value=out['value']
    def insert(payload):
        with sqlite3.connect(db) as conn:
            conn.execute('update receipts set payload=? where subject=?',(json.dumps(payload),out['key']))
    checks={}
    for defect in ['origin','polarity','dependency','algorithm','binary','checker','scope','revision',
                   'model' if req.kind=='edit' else ('proof' if req.engine=='session' else 'promotion')]:
        changed=deepcopy(value)
        s=changed['subject']
        if defect in ('origin','polarity','dependency'):
            s['source'][defect]='other'
        elif defect=='scope':
            s['commands'][-1][1].append(7)
        elif defect=='promotion':
            s['policy']='model+rup'
        elif defect in ('model','proof'):
            events=changed['log']['io']
            if req.engine=='session':
                msg=json.loads(events[-1][1])
                if defect=='proof':
                    assert msg['events'].pop()==[5]
                else:
                    msg['model'][0]=1
                events[-1][1]=json.dumps(msg)
            else:
                events[-2][1]=events[-2][1].replace('(x1 false)','(x1 true)')
            if defect=='model':
                changed['answers'][0][1][0]=1
            changed['hash']=digest(changed['log'])
        else:
            s[defect]='bad'
        insert(changed)
        try:
            checks[defect]=execute(db,bins,req)
            assert checks[defect]['result']=='invalid'
        finally:
            insert(value)
    return checks


def races(db,bins,pool,engine,route,save):
    for kind,warm,order in product(('edit','alias'),(False,True),('old','new')):
        job=f'{engine}-{route}-{kind}-{warm}-{order}'
        old=request(job,1,'base',route,engine)
        new=request(job,2,kind,route,engine)
        activate(db,old)
        prime=execute(db,bins,old) if warm else None
        ready={k:Event() for k in ('old','new')}
        release={k:Event() for k in ready}
        fs={}
        for k,req in [('old',old),('new',new)]:
            if k=='new':
                activate(db,new)
            def pause(label=k):
                ready[label].set()
                assert release[label].wait(15)
            fs[k]=pool.submit(execute,db,bins,req,pause)
            assert ready[k].wait(10)
        receipts={}
        for k in (order,'new' if order=='old' else 'old'):
            release[k].set()
            receipts[k]=fs[k].result()
        hit=execute(db,bins,new)
        save(dict(test='race',job=job,prime=prime,**receipts,hit=hit,db=snapshots(db,job),
                  isolated=[fresh(bins,old),fresh(bins,new)]))
    job=f'{engine}-{route}-duplicate'
    req=request(job,1,'edit',route,engine)
    activate(db,req)
    gate=Barrier(2)
    fs=[pool.submit(execute,db,bins,req,lambda:gate.wait(10),gate) for _ in range(2)]
    both=[f.result() for f in fs]
    save(dict(test='writers',job=job,both=both,hit=execute(db,bins,req),
              db=snapshots(db,job),isolated=fresh(bins,req)))


def study(tmp,save):
    t=time.monotonic()
    exe=tmp/'worker'
    subprocess.run(['g++','-std=c++20','-O2','-Wall','-Wextra','-Werror','worker.cpp','-o',exe],
                   cwd=SESSION,check=True,timeout=60)
    bins=dict(session=exe,z3=shutil.which('z3'),cvc5=os.environ.get('CVC5',shutil.which('cvc5')))
    for k,v in bins.items():
        assert v and sha(v)==BINS[k],(k,v)
    save(dict(protocol=PIN,platform=platform.platform(),python=platform.python_version(),
              versions=[subprocess.check_output(cmd,text=True).splitlines()[0] for cmd in
                        [['g++','--version'],[bins['z3'],'-version'],[bins['cvc5'],'--version']]],
              binaries=BINS,inputs={p.name:sha(p) for p in [SESSION/'worker.cpp',HERE/'protocol.md']+
                      [HERE/(x+'.py') for x in ('roster','collect','interface','execute','admission','store')]}))
    db=tmp/'cache.db'
    init(db)
    with ThreadPoolExecutor(max_workers=6) as pool:
        for kind in KINDS:
            batch=[request(f'{engine}-{route}-{kind}',1,kind,route,engine)
                   for engine,route in product(ENGINES,ROUTES)]
            for req in batch:
                activate(db,req)
            def wave():
                gate=Barrier(6)
                return list(pool.map(lambda r:execute(db,bins,r,start=gate),batch))
            cold=wave()
            warm=wave()
            isolated=list(pool.map(lambda r:fresh(bins,r),batch))
            for req,c,h,f in zip(batch,cold,warm,isolated,strict=True):
                controls=challenge(db,bins,req,c) if kind in ('base','edit') else {}
                save(dict(test='matrix',job=req.job,cold=c,warm=h,fresh=f,controls=controls,
                          db=snapshots(db,req.job)))
        for engine,route in product(ENGINES,ROUTES):
            checks=refusals(request('probe',1,'base',route,engine))
            job=f'{engine}-{route}-cut'
            base=request(job,1,'cut',route,engine)
            probe=replace(base,cancel=job) if engine=='session' else replace(base,resource=1)
            activate(db,probe)
            low=execute(db,bins,probe)
            snap=snapshots(db,job)
            recovery=replace(base,rev=2,cancel='unrelated' if engine=='session' else '')
            activate(db,recovery)
            good=execute(db,bins,recovery)
            save(dict(test='capability',job=job,refused=checks,low=low,low_db=snap,
                      recovery=good,isolated=fresh(bins,base),db=snapshots(db,job)))
            races(db,bins,pool,engine,route,save)
    save(dict(seconds=time.monotonic()-t))


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('assertions required')
    with tempfile.TemporaryDirectory() as tmp,open(sys.argv[1],'xb') as file,gzip.GzipFile(
            filename='',fileobj=file,mode='wb',mtime=0) as log:
        def save(item):
            log.write((json.dumps(item,separators=(',',':'))+'\n').encode())
        try:
            study(Path(tmp),save)
        except BaseException as e:
            save(dict(error=repr(e)))
            raise

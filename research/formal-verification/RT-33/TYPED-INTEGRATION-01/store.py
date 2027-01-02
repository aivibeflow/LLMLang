"""Short transactions separate checking and live revision admission."""
import json
import sqlite3
import time
from interface import negotiate, identity, digest, require, Refusal
from execute import run
from admission import validate


def init(path):
    with sqlite3.connect(path) as db:
        db.executescript('''
            pragma journal_mode=wal;
            create table active(job primary key, revision, subject);
            create table receipts(subject primary key, payload);
            create table ledger(id integer primary key, job, revision, subject, disposition);
        ''')


def prepare(req):
    cmds,text=negotiate(req)
    return identity(req,cmds,text)


def activate(path,req):
    key=digest(prepare(req))
    with sqlite3.connect(path) as db:
        db.execute('begin immediate')
        previous=db.execute('select revision from active where job=?',(req.job,)).fetchone()
        require(not previous or previous[0]<req.rev,'revision')
        db.execute('insert or replace into active values(?,?,?)',(req.job,req.rev,key))


def verify(subject,value):
    require(value['subject']==subject and value['hash']==digest(value['log']),'identity')
    checked=validate(subject,value['log'])
    require(checked==value['answers'],'answers')
    return checked


def execute(path,bins,req,hold=None,start=None):
    begin=time.perf_counter_ns()
    cmds,wire=negotiate(req)
    subject=identity(req,cmds,wire)
    key=digest(subject)
    with sqlite3.connect(path) as db:
        row=db.execute('select payload from receipts where subject=?',(key,)).fetchone()
        if start:
            start.wait(5)
        start_ns=time.perf_counter_ns()
        if row:
            value=json.loads(row[0])
            try:
                checked=verify(subject,value)
            except (ValueError,Refusal,KeyError,TypeError,IndexError,StopIteration):
                return dict(key=key,result='invalid',value=value,hit=True)
        else:
            log=run(bins[req.engine],req,cmds)
            checked=validate(subject,log)
            value=dict(subject=subject,log=log,answers=checked,hash=digest(log))
        ready=time.perf_counter_ns()
        if hold:
            hold()
        db.execute('begin immediate')
        live=db.execute('select revision,subject from active where job=?',(req.job,)).fetchone()
        if live!=(req.rev,key):
            result='stale'
        elif any(v[0] in ('CANCELLED','UNKNOWN') for v in checked):
            result='unresolved'
        else:
            if row:
                current=db.execute('select payload from receipts where subject=?',(key,)).fetchone()
                require(current==row,'replaced')
                result='hit'
            else:
                inserted=db.execute('insert or ignore into receipts values(?,?)',
                                    (key,json.dumps(value))).rowcount
                result='stored' if inserted else 'duplicate'
                if not inserted:
                    prior=db.execute('select payload from receipts where subject=?',(key,)).fetchone()
                    require(verify(subject,json.loads(prior[0]))==checked,'race')
            db.execute('insert into ledger(job,revision,subject,disposition) values(?,?,?,?)',
                       (req.job,req.rev,key,result))
        db.commit()
        return dict(key=key,result=result,value=value,hit=bool(row),
                    times=[begin,start_ns,ready,time.perf_counter_ns()])

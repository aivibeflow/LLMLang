"""Incremental worker and interactive solver transports."""
import json
import os
import select
import signal
import subprocess
import time
from interface import HEADER, VALUES, require


def external_args(exe,engine,limit):
    if engine=='z3':
        return [exe,'-in','-smt2']+(['rlimit=1'] if limit else [])
    return [exe,'--lang=smt2','--incremental','--produce-models']+(['--rlimit-per=1'] if limit else [])


def run(exe,req,cmds):
    native=req.engine=='session'
    args=[str(exe)] if native else external_args(str(exe),req.engine,req.resource)
    proc=subprocess.Popen(args,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE,bufsize=0)
    io=[]
    def send(line):
        io.append(['in',line])
        proc.stdin.write((line+'\n').encode())
    def receive():
        lines=[]
        end=time.monotonic()+5
        while True:
            if not select.select([proc.stdout],[],[],max(0,end-time.monotonic()))[0]:
                raise TimeoutError('solver')
            line=proc.stdout.readline()
            if not line:
                raise RuntimeError(proc.stderr.read().decode())
            lines.append(line.decode().strip())
            msg=' '.join(lines)
            if native or msg.count('(')<=msg.count(')'):
                io.append(['out',msg])
                return msg
    def tx(op,rows,gate=False):
        cut='analysis' if gate else 'none'
        send(' '.join([op,cut,str(len(rows))]+[str(x) for r in rows for x in r+[0]]))
        row=json.loads(receive())
        if gate:
            require(row['pause']=='analysis' and row['pid']==proc.pid,'gate')
            sig=signal.SIGUSR1 if req.cancel==req.job else signal.SIGUSR2
            os.kill(proc.pid,sig)
            io.append(['signal',int(sig)])
            row=json.loads(receive())
        require(row['pid']==proc.pid,'pid')
        return row
    try:
        if not native:
            for line in HEADER:
                send(line)
        pending=[]
        for c in cmds:
            if native:
                if c.op=='assert':
                    pending.append(list(c.args))
                    continue
                if pending:
                    tx('push',pending)
                    pending=[]
                if c.op=='pop':
                    tx('pop',[])
                elif c.op=='check':
                    rows=[[i] for i in c.args]
                    out=tx('solve',rows,bool(req.cancel))
                    if out['status']=='CANCELLED':
                        tx('solve',rows)
            else:
                send(c.text())
                if c.op=='check':
                    result=receive()
                    require(result in ('sat','unsat','unknown'),result)
                    if result=='sat':
                        send(VALUES)
                        receive()
                    elif result=='unknown':
                        send('(get-info :reason-unknown)')
                        receive()
        if not native:
            send('(exit)')
        proc.stdin.close()
        rc=proc.wait(timeout=5)
        err=proc.stderr.read().decode()
        require(rc==0 and not proc.stdout.read(),f'failed {rc} {err}')
        return dict(pid=proc.pid,argv=args[1:],io=io,stderr=err,exit=rc)
    except Exception:
        print(args,io,flush=True)
        raise
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        for f in [proc.stdin,proc.stdout,proc.stderr]:
            f.close()

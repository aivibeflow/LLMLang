"""Client issues a separate cancel call after the worker reports a real conflict."""
from concurrent.futures import ThreadPoolExecutor
import gzip
from itertools import product
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
from threading import Event, Lock
from time import perf_counter_ns as clock

from collect import fresh
from interface import HERE, SESSION, negotiate, identity, request, sha
from admission import validate
from roster import BINS, ROUTES

from select import select


class Client:
    def __init__(self):
        self.ready=Event()
        self.done=Event()
        self.lock=Lock()
        self.active=None
        self.timeline=[]
        self.io=[]

    def event(self,*args):
        self.timeline.append([clock(),*args])

    def cancel(self,job):
        with self.lock:
            accepted=self.active==job
            self.event('cancel',job,accepted)
            if accepted:
                self.release(signal.SIGUSR1)
            return accepted

    def resume(self):
        with self.lock:
            assert self.active is not None
            self.release(signal.SIGUSR2)

    def release(self,sig):
        self.event('signal',self.pid,int(sig))
        self.io.append(['signal',int(sig)])
        os.kill(self.pid,sig)
        self.active=None
        self.done.set()

    def solve(self,req,exe):
        cmds,text=negotiate(req)
        assert not req.cancel and req.kind=='cut' and req.engine=='session'
        rows=[c.args for c in cmds[:-1]]
        assert cmds[-1].op=='check' and not cmds[-1].args
        with subprocess.Popen([exe],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE,bufsize=0) as p:
            self.pid=p.pid
            def send(line):
                self.io.append(['in',line])
                p.stdin.write((line+'\n').encode())
            def read():
                assert select([p.stdout],[],[],5)[0]
                line=p.stdout.readline().decode().strip()
                self.io.append(['out',line])
                x=json.loads(line)
                assert x['pid']==p.pid
                return x
            try:
                self.event('dispatch',req.job,p.pid)
                send('push none '+str(len(rows))+' '+' '.join(str(v) for c in rows for v in (*c,0)))
                assert read()['status']=='OK'
                send('solve analysis 0')
                assert read()['pause']=='analysis'
                with self.lock:
                    self.active=req.job
                    self.event('ready',req.job,p.pid)
                    self.ready.set()
                assert self.done.wait(5)
                response=read()
                self.event('return',response['status'])
                cancelled=response['status']=='CANCELLED'
                if cancelled:
                    send('solve none 0')
                    self.event('retry',read()['status'])
                p.stdin.close()
                assert p.wait(timeout=5)==0 and not p.stdout.read()
                log=dict(pid=p.pid,argv=[],io=self.io,exit=p.returncode,stderr=p.stderr.read().decode())
            finally:
                if p.poll() is None:
                    p.kill()
        subject=identity(req,cmds,text)
        attempted=[e[2] for e in self.timeline if e[1]=='cancel'][-1]
        answers=validate(dict(subject,cancel=attempted),log)
        assert answers[-1][0]=='SAT'
        return dict(subject=subject,log=log,answers=answers,
                    published=[['retry' if cancelled else 'initial',answers[-1]]])


def main(out):
    begin=clock()
    with tempfile.TemporaryDirectory() as tmp,gzip.open(out,'xt') as f:
        exe=Path(tmp)/'worker'
        subprocess.run(['g++','-std=c++20','-O2','-Wall','-Wextra','-Werror','worker.cpp','-o',exe],
                       cwd=SESSION,timeout=60,check=True)
        assert sha(exe)==BINS['session']
        print(json.dumps(dict(protocol='0dd0d58e26ab5c02b936c5fab7b0ebf16c50feb1',
                              driver=sha(HERE/'live.py'),binary=sha(exe))),file=f)
        for route,hit in product(ROUTES,(True,False)):
            req=request('client-'+route,1,'cut',route,'session')
            client=Client()
            assert not client.cancel(req.job)
            with ThreadPoolExecutor(max_workers=1) as pool:
                pending=pool.submit(client.solve,req,exe)
                assert client.ready.wait(5) and not pending.done()
                assert client.cancel(req.job if hit else 'unrelated')==hit
                if not hit:
                    client.resume()
                result=pending.result()
            assert not client.cancel(req.job)
            print(json.dumps(dict(route=route,match=hit,events=client.timeline,**result,
                                  isolated=fresh({'session':exe},req))),file=f)
        print(json.dumps(dict(seconds=(clock()-begin)/1e9)),file=f)


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    main(sys.argv[1])

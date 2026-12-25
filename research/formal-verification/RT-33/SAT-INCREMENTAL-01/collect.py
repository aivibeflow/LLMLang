"""Compile one local worker. Keep actual process replies, including cancellations."""
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import select
import signal
import subprocess
import sys
import tempfile
import time
from fixtures import sessions

HERE = Path(__file__).resolve().parent
PROTO = '08f268cd10b1018dcfe8881eaf1aeb0c36a36a4b'


def sha(p):
    return sha256(p.read_bytes()).hexdigest()


def receive(p):
    if not select.select([p.stdout], [], [], 5)[0]:
        raise TimeoutError('response')
    data = p.stdout.readline()
    if not data:
        raise RuntimeError(f'worker failed {p.poll()}')
    reply = json.loads(data)
    assert reply['pid'] == p.pid
    return reply


def transact(p, op, rows, cut, action):
    wire = ' '.join([op,cut,str(len(rows))]+[str(x) for r in rows for x in r+[0]])
    p.stdin.write((wire+'\n').encode())
    p.stdin.flush()
    first = receive(p)
    result = dict(wire=wire,first=first)
    if action!='RUN':
        assert first.get('pause')==cut
        signo = signal.SIGUSR1 if action=='CANCEL' else signal.SIGUSR2
        os.kill(p.pid,signo)
        result.update(sent=int(signo),reply=receive(p))
    return result


def launch(exe):
    return subprocess.Popen([exe],stdin=subprocess.PIPE,stdout=subprocess.PIPE,bufsize=0)


def close(p):
    p.stdin.close()
    assert p.wait(timeout=5)==0 and not p.stdout.read()
    p.stdout.close()


def collect(exe,save):
    for case,n,base,ops in sessions():
        assert n==7
        for arm in ('interrupt','clean'):
            worker = launch(exe)
            frames = [base]
            try:
                save(dict(case=case,arm=arm,index=-1,
                          tx=transact(worker,'push',base,'none','RUN')))
                for i,(op,arg,cut,action) in enumerate(ops):
                    if action=='CANCEL' and arm=='clean':
                        continue
                    rows = [[x] for x in arg] if op=='solve' else arg
                    item = dict(case=case,arm=arm,index=i)
                    item['tx']=transact(worker,op,rows,cut,action)
                    if op=='solve':
                        child=launch(exe)
                        try:
                            item['fresh']=[transact(child,'push',sum(frames,[])+rows,'none','RUN'),
                                           transact(child,'solve',[],'none','RUN')]
                        finally:
                            close(child)
                    elif action!='CANCEL':
                        if op=='push':
                            frames.append(rows)
                        else:
                            frames.pop()
                    save(item)
            finally:
                if worker.poll() is None:
                    close(worker)


def main(out):
    start = time.monotonic()
    with tempfile.TemporaryDirectory() as tmp, open(out,'xb') as raw, gzip.GzipFile(
            filename='',fileobj=raw,mode='wb',mtime=0) as log:
        def save(item):
            log.write((json.dumps(item,separators=(',',':'))+'\n').encode())
        exe=Path(tmp)/'session'
        cmd=['g++','-std=c++20','-O2','-Wall','-Wextra','-Werror','worker.cpp','-o',str(exe)]
        subprocess.run(cmd,cwd=HERE,check=True,timeout=60)
        save(dict(protocol=PROTO,command=cmd[:-1],worker=sha(exe),python=platform.python_version(),
                  compiler=subprocess.check_output(['g++','--version'],text=True).splitlines()[0],
                  platform=platform.platform(),dependencies=subprocess.check_output(['ldd',exe],text=True),
                  inputs={f:sha(HERE/f) for f in ['worker.cpp','fixtures.py','protocol.md','collect.py']}))
        try:
            collect(exe,save)
        except BaseException as e:
            save(dict(error=repr(e)))
            raise
        save(dict(seconds=time.monotonic()-start))


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    main(sys.argv[1])

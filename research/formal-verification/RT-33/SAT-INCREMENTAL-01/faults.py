"""Compiled positive controls and single-fault workers."""
import gzip
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from collect import HERE, launch, close, transact, sha
from fixtures import sessions

PIN='c67bb8a354adc58d8de0d9e7a3d5820d2ee756db'
FAULTS = {
    'temporary': ([1,6,14], 'if (assumptions.empty()) next.back()', 'next.back()'),
    'popped': ([1,15,17,28,29], 'next.pop_back();',
               'Row stale=next.back()[1].back(); next.pop_back(); next.back()[1].push_back(stale);'),
    'discharge': ([1,11,14], 'model.clear();',
                  'model.clear(); for (auto& e:req.events) if (e[0]==5) '
                  'current.back()[1].emplace_back(e.begin()+1,e.end());'),
    'ignored': ([0,2], 'if (receipt==SIGUSR1)', 'if (receipt==0)')}


def run(exe,commands):
    proc=launch(exe)
    try:
        return [transact(proc,op,[[x] for x in a] if op=='solve' else a,cut,action)
                for op,a,cut,action in commands]
    finally:
        close(proc)


def collect(tmp,log):
    def save(row):
        log.write((json.dumps(row,separators=(',',':'))+'\n').encode())
    start=time.monotonic()
    save(dict(protocol=PIN,source=sha(HERE/'worker.cpp'),driver=sha(HERE/'faults.py'),
              compiler=subprocess.check_output(['g++','--version'],text=True).splitlines()[0]))
    for name in ['original',*FAULTS]:
        folder=tmp/name
        folder.mkdir()
        text=(HERE/'worker.cpp').read_text()
        if name!='original':
            _,old,new=FAULTS[name]
            assert text.count(old)==1
            text=text.replace(old,new)
        src=folder/'worker.cpp'
        src.write_text(text)
        cmd=['g++','-std=c++20','-O2','-Wall','-Wextra','-Werror','worker.cpp','-o','worker']
        subprocess.run(cmd,cwd=folder,timeout=60,check=True)
        save(dict(build=name,command=cmd,source=sha(src),binary=sha(folder/'worker')))
    original=tmp/'original/worker'
    for case,_,base,ops in sessions():
        for name,(indices,_,_) in FAULTS.items():
            commands=[['push',base,'none','RUN']]+[ops[i] for i in indices]
            active=base+[[x] for x in commands[-1][1]]
            save(dict(case=case,fault=name,clean=run(original,commands),
                      mutant=run(tmp/name/'worker',commands),
                      fresh=run(original,[['push',active,'none','RUN'],['solve',[],'none','RUN']])))
    save(dict(seconds=time.monotonic()-start))


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    with tempfile.TemporaryDirectory() as tmp,open(sys.argv[1],'xb') as out, gzip.GzipFile(
            filename='',fileobj=out,mode='wb',mtime=0) as log:
        collect(Path(tmp),log)

"""Evaluate the registered census before any matched publication."""
from pathlib import Path
import os
import platform
import runpy
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
import profiles
from oracle import encode, digest, expected, envelope
import json

if not __debug__:
    raise RuntimeError('checks required')
H = Path(__file__).resolve().parent
P = json.loads((H/'protocol.json').read_bytes())
design = json.loads((H.parent/P['prior'][1]).read_bytes())
routes = ['C1','C2','C3','C4']
old = runpy.run_path(str(H.parent/P['prior'][2]))
gate = old['module']('gate',H.parent/P['prior'][3])
reg = '27e53155c56ad0c1c14a1c1f4153c3c02f4f99d0'


def census(inputs):
    result = []
    for i,name,p in inputs:
        for c in routes:
            answer = profiles.evaluate(p,c)
            assert encode(answer)==encode(expected(p,c)), (i,name,c,answer.get('error'))
            entry = dict(case=i,variant=name,profile=c,source=digest(p),answer=answer)
            if c=='C3' and 'error' in answer:
                entry['wire'] = profiles.send(p)
                assert entry['wire']==answer
            result.append(entry)
    return result


def sweep(folder, programs, c):
    sources = [encode(p) for p in programs]
    oracles = [envelope(p,c) for p in programs]
    history = []
    with old['store'](gate,folder) as (repo,path,db):
        start = perf_counter_ns()
        for raw,oracle in zip(sources,oracles,strict=True):
            p = json.loads(raw)
            answer = profiles.evaluate(p,c)
            key = gate.digest(p)
            packet = gate.envelope(c,key,answer['views'],gate.digest([key,answer['proof']]),
                                   gate.digest(['local',c]))
            tree = gate.archive(repo,packet)
            status = gate.publish(db,repo,key,oracle,tree,1,None)
            assert status=='published'
            history.append((key,tree,1))
        end = perf_counter_ns()
        rows,_ = old['check_inventory'](gate,repo,path,oracles,history)
    return dict(profile=c,start=start,end=end,rows=rows)


def main():
    data = json.loads((H/'sources.json').read_bytes())
    if sys.argv[1]=='census':
        print(encode(census(data)).decode())
        return
    seed = int(os.environ['PYTHONHASHSEED'])
    assert seed in design['seeds']
    assert subprocess.check_output(['findmnt','-no','FSTYPE','-T','/dev/shm']).strip()==b'tmpfs'
    recorded = (H/'census.json').read_bytes()
    assert encode(census(data))+b'\n'==recorded
    runs = []
    direction = 1 if seed==37 else -1
    with TemporaryDirectory(dir='/dev/shm') as tmp:
        for block in design['blocks'][::direction]:
            for target in 'ab'[::direction]:
                programs = [p for _,name,p in data if name=='base' and p['target']==target]
                for c in block:
                    runs.append(dict(target=target,**sweep(Path(tmp)/str(len(runs)),programs,c)))
    print(encode(dict(registration=reg,seed=seed,runs=runs,
                      versions=[platform.python_version(),platform.platform(),sqlite3.sqlite_version,
                                subprocess.check_output(['git','--version']).decode().strip()],
                      inputs={f:digest((H/f).read_text()) for f in
                              ('run.py','profiles.py','oracle.py','census.json')})).decode())


if __name__=='__main__':
    main()

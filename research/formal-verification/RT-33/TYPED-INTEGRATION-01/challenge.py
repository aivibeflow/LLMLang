"""One altered receipt per fresh external worker, plus a real optimistic revision cut."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import gzip
import json
from itertools import product
import os
from pathlib import Path
import shutil
import sqlite3
import sys
import tempfile
import time
from threading import Event

from collect import snapshots, fresh
from interface import HERE, digest, request, sha
from roster import BINS, ROUTES
from store import activate, execute, init


def compare(path,engine,route):
    job=engine+'-'+route+'-alter'
    req=request(job,1,'edit',route,engine)
    bins=dict(z3=shutil.which('z3'),cvc5=os.environ.get('CVC5',shutil.which('cvc5')))
    assert sha(bins[engine])==BINS[engine]
    activate(path,req)
    original=execute(path,bins,req)
    key=original['key']
    value=original['value']
    assert value['answers'][0][0]=='SAT'
    tampered=deepcopy(value)
    transcript=tampered['log']['io']
    assert transcript[-4]==['out','sat'] and transcript[-3][1].startswith('(get-value')
    transcript[-4:-1]=[['out','unsat']]
    tampered['hash']=digest(tampered['log'])
    tampered['answers']=[['UNSAT',[]]]
    def inject(payload):
        with sqlite3.connect(path) as db:
            assert db.execute('update receipts set payload=? where subject=?',
                              (json.dumps(payload),key)).rowcount==1
    inject(tampered)
    decision=execute(path,bins,req)
    ledger=snapshots(path,job)
    inject(value)
    restored=execute(path,bins,req)
    paused,release=Event(),Event()
    def cut():
        paused.set()
        assert release.wait(10)
    new=request(job,2,'base',route,engine)
    with ThreadPoolExecutor(max_workers=1) as pool:
        pending=pool.submit(execute,path,bins,req,cut)
        assert paused.wait(10)
        activate(path,new)
        newer=execute(path,bins,new)
        release.set()
        stale=pending.result()
    return dict(job=job,original=original,altered_cache_fixture=decision,
                after_injection=ledger,restored=restored,pending=stale,new=newer,
                final=snapshots(path,job),isolated=[fresh(bins,req),fresh(bins,new)])


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    t=time.monotonic()
    with tempfile.TemporaryDirectory() as tmp,gzip.open(sys.argv[1],'xt') as out:
        path=Path(tmp)/'cache.db'
        init(path)
        print(json.dumps(dict(protocol='0dd0d58e26ab5c02b936c5fab7b0ebf16c50feb1',
                              checker=sha(HERE/'admission.py'),driver=sha(HERE/'challenge.py'))),file=out)
        for e,r in product(('z3','cvc5'),ROUTES):
            print(json.dumps(compare(path,e,r)),file=out)
        print(json.dumps(dict(seconds=time.monotonic()-t)),file=out)

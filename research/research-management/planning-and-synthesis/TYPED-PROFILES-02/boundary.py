"""Observe the isolated receiver directly, without the sender or evaluator wrapper."""
import json
import os
from pathlib import Path
import subprocess
import sys
from oracle import expected, encode

if not __debug__:
    raise RuntimeError('assertions required')
here = Path(__file__).resolve().parent
for i,name,p in json.loads((here/'sources.json').read_bytes()):
    if name not in ('base','alias','sender','wrong_type'):
        continue
    before = encode(p)
    with subprocess.Popen([sys.executable,'-I','-B',str(here/'profiles.py')],
                          stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as proc:
        assert proc.pid != os.getpid()
        out,err = proc.communicate(encode(dict(p,_sender_pid=os.getpid())),timeout=10)
        assert proc.returncode==0 and not err
    assert before==encode(p)
    answer = expected(p,'C3')
    if name=='base':
        answer = dict(isolated=True,private=True,views=answer['views'])
        assert len(answer['views'])==6
    assert encode(json.loads(out))==encode(answer)
    print(encode([i,name,answer]).decode())

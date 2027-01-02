"""Fixed producer. Input only one rendered prompt over stdin. No tools."""
import argparse,json,sys,time,hashlib
from pathlib import Path
from native import Native
p=argparse.ArgumentParser()
p.add_argument('model',type=Path)
p.add_argument('cfg',type=Path)
p.add_argument('native_site')
a=p.parse_args()
sys.path.append(a.native_site)
cfg=json.loads(a.cfg.read_bytes())
prompt=sys.stdin.buffer.read().decode('utf-8')
t=time.monotonic_ns()
n=Native(a.model,cfg)
setup=time.monotonic_ns()-t
row=n.decode(prompt,b'')
assert row.pop('known_ids')==[] and row.pop('known_hex')==''
row['setup_ns']=setup
row['tokenizer']=n.inv
print(json.dumps(row,separators=(',',':'),sort_keys=True))

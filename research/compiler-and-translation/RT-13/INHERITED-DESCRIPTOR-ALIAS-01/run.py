"""Run the frozen descriptor topology through Linux and real Node WASI calls."""
import hashlib
import json
import os
import platform
import subprocess
import sys
from pathlib import Path

NODE = r"""
const fs = require('node:fs');
const { WASI } = require('node:wasi');
const { createHash } = require('node:crypto');
const [a,b] = process.argv.slice(1).map(Number);
const steps = JSON.parse(fs.readFileSync(0,'utf8'));
const names=['fd_tell','fd_seek','fd_read','fd_pread','fd_close'];
const args=[[0x7f,0x7f],[0x7f,0x7e,0x7f,0x7f],[0x7f,0x7f,0x7f,0x7f],[0x7f,0x7f,0x7f,0x7e,0x7f],[0x7f]];
const leb=n=>{ const result=[]; do {let x=n&127;n>>>=7;result.push(n?x|128:x);} while(n); return result; };
const str=s=>[...leb(s.length),...Buffer.from(s)];
const vec=items=>[...leb(items.length),...items.flat()];
const sec=(k,x)=>[k,...leb(x.length),...x];
const code=args.map((params,i)=>{const body=[0,...params.flatMap((_,j)=>[0x20,j]),0x10,i,0x0b];return [...leb(body.length),...body];});
const wasm=Buffer.from([0,97,115,109,1,0,0,0,
  ...sec(1,vec(args.map(p=>[0x60,...vec(p),1,0x7f]))),
  ...sec(2,vec(names.map((n,i)=>[...str('wasi_snapshot_preview1'),...str(n),0,i]))),
  ...sec(3,vec(names.map((_,i)=>i))),
  ...sec(5,[1,0,1]),
  ...sec(7,vec([[...str('memory'),2,0],...names.map((n,i)=>[...str(n),0,5+i])])),
  ...sec(10,vec(code))]);
const wasi=new WASI({version:'preview1',stdin:a,stdout:b});
const instance=new WebAssembly.Instance(new WebAssembly.Module(wasm),wasi.getImportObject());
wasi.initialize(instance);
const e=instance.exports,m=new DataView(e.memory.buffer),events=[];
for (const [op,slot] of steps) {
  const f=slot==='A'?0:1; let code,value;
  if (op==='close') { code=e.fd_close(f); value=null; }
  else if(op==='tell'||op==='seek2'){
    m.setBigUint64(0,255n,true);
    code=op==='tell'?e.fd_tell(f,0):e.fd_seek(f,2n,0,0);
    value=code===0?Number(m.getBigUint64(0,true)):null;
  } else {
    m.setUint32(8,16,true); m.setUint32(12,1,true);
    m.setUint8(16,255); m.setUint32(20,255,true);
    code=op==='read'?e.fd_read(f,8,1,20):e.fd_pread(f,8,1,0n,20);
    value=code===0?[m.getUint32(20,true),m.getUint8(16)]:null;
  }
  events.push({op,slot,code,value});
  if(code!==0)break;
}
console.log(JSON.stringify({events,node:process.version,uv:process.versions.uv,wasmSha256:createHash('sha256').update(wasm).digest('hex')}));
"""

def native(steps, a, b):
    events = []
    live = {"A": os.dup(a), "B": os.dup(b)}
    try:
        for op, slot in steps:
            fd = live[slot]
            value = None
            try:
                if op == "close":
                    os.close(live.pop(slot))
                elif op in {"tell", "seek2"}:
                    value = os.lseek(fd, 0 if op == "tell" else 2, os.SEEK_CUR if op == "tell" else os.SEEK_SET)
                elif op in {"read", "pread0"}:
                    data = os.read(fd, 1) if op == "read" else os.pread(fd, 1, 0)
                    value = [len(data), data[0] if data else 255]
                else:
                    raise ValueError(op)
                code = 0
            except OSError as err:
                code = err.errno
            events.append(dict(op=op, slot=slot, code=code, value=value))
            if code != 0:
                break
    finally:
        for fd in live.values():
            os.close(fd)
    return {"events": events}

def main(protocol, node):
    steps = protocol["steps"]
    data = protocol["input_ascii"].encode("ascii")
    rows = []
    for profile in protocol["profiles"]:
        for case in protocol["cases"]:
            a = os.memfd_create("rt13-ephemeral")
            try:
                assert os.write(a, data) == len(data)
                os.lseek(a, 0, os.SEEK_SET)
                b = os.dup(a) if case == "duplicate" else os.open(f"/proc/self/fd/{a}", os.O_RDONLY)
                try:
                    assert os.fstat(a).st_ino == os.fstat(b).st_ino
                    assert all(os.lseek(fd, 0, os.SEEK_CUR) == 0 for fd in (a,b))
                    if profile == "linux-posix":
                        obs = native(steps, a, b)
                    else:
                        p = subprocess.run([node, "-e", NODE, str(a), str(b)], input=json.dumps(steps),
                                           check=True, capture_output=True, timeout=10, text=True, pass_fds=(a,b))
                        obs = json.loads(p.stdout)
                    rows.append(dict(profile=profile, case=case, host_final=[os.lseek(fd, 0, os.SEEK_CUR) for fd in (a,b)], **obs))
                finally:
                    os.close(b)
            finally:
                os.close(a)
    return {"python":platform.python_version(),"machine":platform.machine(),"kernel":platform.release(),
            "pythonSha256":hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest(),
            "nodeSha256":hashlib.sha256(Path(node).read_bytes()).hexdigest(),"rows":rows}

if __name__ == "__main__":
    print(json.dumps(main(json.loads(Path(sys.argv[1]).read_text()), sys.argv[2]),indent=2,sort_keys=True))

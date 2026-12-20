"""Fresh, in-memory functional experiment for a bounded SQLite / pipe subject."""
from ctypes import CDLL, POINTER, byref, c_char_p, c_int, c_void_p
from ctypes.util import find_library
from itertools import product
import json
import os
import platform

def finish_native_sqlite(soname):
    api=CDLL(soname)
    def call(name,args,result=c_int):
        f=getattr(api,"sqlite3_"+name)
        f.argtypes=args
        f.restype=result
        return f
    open_db=call("open",[c_char_p, POINTER(c_void_p)])
    prepare=call("prepare_v2",[c_void_p,c_char_p,c_int,POINTER(c_void_p),POINTER(c_char_p)])
    finalize=call("finalize",[c_void_p])
    source=call("sourceid",[],c_char_p)().decode()
    libver=call("libversion",[],c_char_p)().decode()
    close_funcs={name:call(name,[c_void_p]) for name in ("close","close_v2")}
    rows=[]
    for name,n in product(close_funcs,(0,1,2)):
        db=c_void_p()
        assert open_db(b":memory:",byref(db))==0 and db.value
        stmts=[]
        for _ in range(n):
            s=c_void_p()
            assert prepare(db,b"SELECT 42",-1,byref(s),None)==0 and s.value
            stmts.append(s)
        attempt=close_funcs[name](db)
        want=5 if name=="close" and n else 0
        assert attempt==want
        if attempt==0:
            # Do not use the database connection after a successful close.
            db=None
        codes=[finalize(s) for s in stmts]
        assert codes==[0]*n
        retry=None
        if attempt==5:
            retry=close_funcs[name](db)
            assert retry==0
        rows.append({"method":name,"statements":n,"close_result":attempt,"finalize_results":codes,"retry":retry})
    mapped=[]
    if os.path.exists("/proc/self/maps"):
        with open("/proc/self/maps") as fd:
            mapped=sorted({x.split()[-1] for x in fd if x.split() and "libsqlite3.so" in x.split()[-1]})
    return {"soname":soname,"mapped":mapped,"version":libver,"source_id":source,"rows":rows}

def pipe_cases():
    rows=[]
    for n,request in product((0,1,3,9),(1,2,4,16)):
        payload=bytes(range(n))
        reader,writer=os.pipe()
        try:
            assert os.write(writer,payload)==n
            os.close(writer)
            writer=None
            out=[]
            for tick in range(n+1):
                part=os.read(reader,request)
                out.append(part)
                if not part:break
            assert out[-1]==b"" and b"".join(out)==payload
            remaining=n
            for part in out:
                assert len(part)==min(request,remaining)
                remaining-=len(part)
            assert not remaining
            rows.append({"input":n,"request":request,"parts":[part.hex() for part in out],"transferred":sum(map(len,out))})
        finally:
            if writer is not None:os.close(writer)
            os.close(reader)
    return rows

if __name__=="__main__":
    soname=find_library("sqlite3") or "libsqlite3.so.0"
    print(json.dumps({"machine":platform.machine(),"kernel":platform.release(),
         "python":platform.python_version(),"sqlite":finish_native_sqlite(soname),"pipe":pipe_cases()},sort_keys=True,indent=2))

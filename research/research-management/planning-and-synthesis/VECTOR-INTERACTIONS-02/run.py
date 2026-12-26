"""Collect raw MCP exchanges and linked client observations. No derived verdicts."""
import gzip
import hashlib
import json
import os
from pathlib import Path
import platform
import resource
import runpy
import subprocess
import sys
import tempfile
import time

D = Path(__file__).resolve().parent
ROOT = D.parents[3]
H = runpy.run_path(str(ROOT/"research/formal-verification/RT-33/CHECKED-INCREMENT-01/harness.py"))
F = json.loads((D/"fixtures.json").read_text())
BRIDGE = ROOT/"research/language-design/RT-04/NESTED-OPTIONAL-BYTE-01/bridge.c"
SERVER = ROOT/"draft/build/server/target/debug/llmlang-server"
local = H["local"]
scope = H["scope"]


def sha(file):
    """Hash an actual file without retaining paths as identity."""
    with Path(file).open("rb") as stream:
        return hashlib.file_digest(stream,"sha256").hexdigest()


def command(log,args,work,stdin="",binary=False):
    """Capture exact compiler or client inputs and both output streams."""
    start = time.monotonic_ns()
    result = subprocess.run(args,cwd=work,input=stdin,capture_output=True,text=True,timeout=30)
    record = dict(argv=list(map(str,args)),stdin=stdin,code=result.returncode,
                  stderr=result.stderr,ns=time.monotonic_ns()-start)
    if binary:
        record["stdout"] = [list(map(int,line.split())) for line in result.stdout.splitlines()]
    else:
        record["stdout"] = result.stdout
    log.append(record)
    return result.returncode


def fields(text,policy):
    """Parse one JSON fixture under one isolated boundary change."""
    try:
        data = json.loads(text)
    except ValueError:
        return "syntax"
    if set(data)-{"x"} and policy != "permissive":
        return "extra"
    if "x" not in data:
        return [0,0]
    x = data["x"]
    if x is None:
        return [0 if policy == "collapse" else 1,0]
    if type(x) is not int:
        return "type"
    if not 0 <= x <= 255 and policy != "truncate":
        return "range"
    return [2,x & 255]


def native(log,work,artifact,optimized,inputs):
    """Link each build separately and execute the complete paired domain."""
    client = work/"client"
    flags = ["gcc","-std=c11","-Wall","-Wextra","-Werror","-O3" if optimized else "-O0"]
    assert command(log,flags+[D/"client.c",BRIDGE,artifact,"-Wl,-rpath,"+str(Path(artifact).parent),"-o",client],work)==0
    assert command(log,["ldd",client],work)==0
    assert command(log,[client],work,inputs,True)==0
    return dict(client=sha(client),artifact=sha(artifact))


def subject(c,name,work,inputs):
    """Create a contract-bound provider and typed caller. Preserve refused mutations."""
    log = []
    def rpc(method,args,ok=True):
        """Keep both sides of every invocation with wall duration."""
        start = time.monotonic_ns()
        result = c.call(method,args,succeeds=ok)
        log.append(dict(method=method,args=args,answer=result,ns=time.monotonic_ns()-start))
        return result
    language,target,abi,symbol = F["profile"]
    package = "presence"+name
    workspace = rpc("create_package",dict(name=package,language_version=language))["workspace_id"]
    def change(rev,key,ops,ok=True):
        """Submit only one revision at a time."""
        return rpc("apply_change_set",H["apply_request"](workspace,rev,key,ops),ok)
    body = F["body"].replace("ERR","2" if name=="alternate" else "1")
    if name=="collapse":
        body = body.replace("return 256;","return 0;",1)
    rules = [dict(kind=k,predicate=F[k]) for k in ("requires","ensures")]
    first = change(0,"provider",[
        dict(op="set_version",version="1",expected_version=None),
        dict(op="put_contract",id="goal",rules=rules),
        dict(op="put_function",id="provider",signature=F["signature"],canonical_body=body,
             provided_contract=local("goal"))])
    pin,goal = (first["identities"][k] for k in ("provider","goal"))
    def caller(identity):
        """Use exact call grammar with a fixed required contract."""
        return dict(op="put_function",id="caller",signature=F["signature"],provided_contract=goal,
                    canonical_body=f'{{ return call("{identity}", "{goal}", n); }}')
    change(1,"missing",[caller("0"*64)],False)
    rpc("inspect_workspace",dict(workspace_id=workspace))
    current = change(1,"caller",[
        caller(pin),dict(op="put_interface",id="api",name="presence",public_contract=goal),
        dict(op="bind",interface=local("api"),implementation=local("caller"),expected_implementation=None),
        dict(op="put_export",interface=local("api"),declaration=dict(abi=abi,symbol=symbol))])
    state = work/"state.json"
    candidate = json.loads(state.read_text())["workspaces"][workspace]["program"]
    rpc("verify_workspace",scope(current))
    before = json.loads(state.read_text())["snapshots"]
    result = rpc("commit_workspace",scope(current),name!="collapse")
    after = json.loads(state.read_text())["snapshots"]
    data = dict(log=log,candidate=candidate,artifacts=[],before=list(before),after=list(after))
    if name!="collapse":
        snapshot = result["snapshot_id"]
        data["published"] = after[snapshot]
        for level in F["levels"]:
            built = rpc("build_package",dict(snapshot_id=snapshot,target=target,
                                             artifact_kind="c_shared",optimize=level))
            actions = []
            pins = native(actions,work,built["artifact"],level,inputs)
            data["artifacts"].append(dict(actions=actions,pins=pins))
    return data


def run(work):
    """Keep the same daemon, local principal and policy for all subjects."""
    start = time.monotonic_ns()
    files = [SERVER,BRIDGE,D/"client.c",D/"types.c",D/"run.py",D/"fixtures.json",
             Path(os.environ["BOOGIE"]),Path(os.environ["Z3"]),Path("/usr/bin/gcc")]
    data = dict(base=F["base"],hashes={p.name:sha(p) for p in files},host=platform.platform(),
                python=sys.version,uid=os.getuid(),commands=[],subjects={})
    commands = data["commands"]
    command(commands,["gcc","--version"],work)
    for flags in [[],["-DNEW"],["-DSUBSTITUTE"],["-DSUBSTITUTE","-DALIAS"]]:
        command(commands,["gcc","-std=c11","-Wall","-Werror","-Wswitch-enum","-c",D/"types.c",*flags],work)
    data["fields"] = {policy:[fields(t,policy) for t in F["source"]]
                      for policy in ("strict","collapse","truncate","permissive")}
    inputs = "".join(f"{mode} {a[0]} {a[1]}\n" for mode in range(2)
                     for rows in data["fields"].values() for a in rows if isinstance(a,list))
    with H["serve"](SERVER,work) as c:
        for name in F["providers"]:
            print(name,flush=True)
            data["subjects"][name] = subject(c,name,work,inputs)
    data["bpl"] = {sha(p):p.read_text() for p in work.glob("*.bpl")}
    data["wall_ns"] = time.monotonic_ns()-start
    data["peak_child_KiB"] = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    return data


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with tempfile.TemporaryDirectory() as temp:
        Path(sys.argv[1]).write_bytes(gzip.compress(json.dumps(run(Path(temp))).encode(),mtime=0))

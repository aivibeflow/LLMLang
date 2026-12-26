"""Matched exact-revision real native inference and separate actual RT-14 reviews."""
import argparse,hashlib,importlib.metadata,json,platform,subprocess,sys,time
from pathlib import Path
from outlines_core import Index
from native import Native,native_call,walk
from fixture import ARMS,SOURCES,ENUM,cards,opts,turn
HERE=Path(__file__).resolve().parent
PATTERN="(A|B|C|D|Wait)"
def load(n):return json.loads((HERE/n).read_bytes())
def dd(p):
    with p.open("rb") as stream:return hashlib.file_digest(stream,"sha256").hexdigest()
def write(path,o):path.write_text(json.dumps(o,separators=(",",":"),sort_keys=True)+"\n")
def identity():
    import llama_cpp as lc,outlines_core as oc
    def lib(p):return {f.name:dd(f) for f in sorted(p.rglob("*.so"))}
    return {"python":platform.python_version(),"packages":{k:importlib.metadata.version(k) for k in
          ("numpy","llama-cpp-python","outlines-core")},
          "native":lib(Path(lc.__file__).parent/"lib"),"outlines_core":lib(Path(oc.__file__).parent),
          "legacy_judge_sha256":dd(HERE/"legacy_judge.py")}
def send_review(phase,task,rev,visible,patch,refused):
    q={"phase":phase,"task":task,"revision":rev,"visible":visible,"patch":patch,"decoder_refused":refused}
    p=str(HERE/"review.py")
    t=time.monotonic_ns()
    r=subprocess.run([sys.executable,"-B",p],input=json.dumps(q),text=True,capture_output=True,check=True)
    outer=time.monotonic_ns()-t
    row=json.loads(r.stdout)
    assert row["evaluator"]=="RT-14 pinned file-state grader/CPython child"
    return row|{"review_transport_wall_ns":outer}
def execute(phase,n,index,cfg,task,rev,arm):
    view=cards(task,rev); shown=[view[k] for k in SOURCES[arm]]; updated=[view["current"]]
    options=opts(task)
    # Witness labels are behavioral budget controls only. This uses the public current source, not the grader.
    correct=next(k for k,v in options.items() if v=={task["target"]:view["current"]["value"]})
    known=correct if arm in ("full","bounded") else "Wait"
    attempts=[]
    for i in range(2):
        p=turn(task,rev,shown,None if i==0 else (attempts[0]["decoded"],updated))
        row=native_call(n,index,p,cfg["cap"],(known if i==0 else correct).encode("ascii"))
        raw=bytes.fromhex(row["raw_hex"]).decode("ascii")
        refused=row["stop"] is None or raw not in ENUM
        # No out-of-grammar text is injected as an assistant turn. This is a hard invalid-emission boundary.
        if refused:assert raw in ENUM or not raw
        proposal=None if refused else options[raw]
        visibility=shown if not i else updated
        review=send_review(phase,task,rev,visibility,proposal,refused)
        attempts.append({"index":i,"native":row,"decoded":raw,"patch":proposal,"visible":visibility,"review":review})
        if review["outcome"]["status"]=="accepted":break
    return {"id":task["id"],"revision":rev,"arm":arm,"attempts":attempts,"options":options}
def main():
    p=argparse.ArgumentParser();p.add_argument("phase",choices=("identity","qualification","evaluation"))
    p.add_argument("model",type=Path);p.add_argument("out",type=Path);p.add_argument("--native-site",required=True);a=p.parse_args()
    sys.path.append(a.native_site)
    runtime=identity()
    if a.phase=="identity":write(a.out,runtime);return
    protocol=load("protocol.json");cfg=protocol["runtime"]
    assert runtime==load("runtime-lock.json") and dd(a.model)==cfg["model_sha256"]
    assert runtime["legacy_judge_sha256"]==protocol["legacy_evaluator"]["file_sha256"]
    if a.phase=="evaluation":
        assert dd(HERE/"qualification-raw.json")==load("heldout-lock.json")["freeze_sha256"]
    t=time.monotonic_ns();n=Native(a.model,cfg);setup=time.monotonic_ns()-t
    t=time.monotonic_ns();index=Index(PATTERN,n.vocab);compile_ns=time.monotonic_ns()-t
    out={"phase":a.phase,"runtime":runtime,"tokenizer":n.inv,"setup_ns":setup,"index_compile_ns":compile_ns,
         "pattern":PATTERN,"rounds":[]}
    for task_idx,task in enumerate(load(a.phase+".json")):
        for rev in (1,2):
            offset=(2*task_idx+rev-1)%len(ARMS);order=ARMS[offset:]+ARMS[:offset]
            for arm in order:
                out["rounds"].append(execute(a.phase,n,index,cfg,task,rev,arm));write(a.out,out)
if __name__=="__main__":main()

"""Three pinned profile renderers applied to genuinely unmasked local Qwen generation."""
import argparse,hashlib,importlib.metadata,json,platform,sys,time
from pathlib import Path
from backend import PROFILES,SENTINEL,engine,messages,node,grade,controls
from native import Native

HERE=Path(__file__).resolve().parent
def load(n):return json.loads((HERE/n).read_bytes())
def dd(p):
    with p.open("rb") as s:return hashlib.file_digest(s,"sha256").hexdigest()
def write(p,o):p.write_text(json.dumps(o,separators=(",",":"),sort_keys=True)+"\n")
def identity():
    import llama_cpp as lc
    root=Path(lc.__file__).parent/"lib"
    return {"python":platform.python_version(),"packages":{k:importlib.metadata.version(k) for k in ("numpy","llama-cpp-python")},
       "native_libs":{f.name:dd(f) for f in sorted(root.glob("*.so"))}}
def good(row,case):
    return row["model"]["stop"] is not None and row["judge"]["normalized"]["status"]==("unsupported" if case["target"] is None else "accepted")
def main():
    a=argparse.ArgumentParser();a.add_argument("phase",choices=("identity","qualification","evaluation"))
    a.add_argument("model",type=Path);a.add_argument("output",type=Path);a.add_argument("--native-site",required=True)
    a.add_argument("--repo",type=Path,required=True);x=a.parse_args();sys.path.append(x.native_site)
    ident=identity()
    if x.phase=="identity":write(x.output,ident);return
    p=load("protocol.json");cfg=p["runtime"]
    assert ident==load("runtime-lock.json") and dd(x.model)==cfg["model_sha256"]
    if x.phase=="evaluation":
        assert dd(HERE/"qualification-raw.json")==load("heldout-lock.json")["qualification_raw_sha256"]
    t=time.monotonic_ns();n=Native(x.model,cfg);setup=time.monotonic_ns()-t
    with engine(x.repo,p) as b:
        out={"phase":x.phase,"identity":ident,"tokenizer":n.inv,"setup_ns":setup,"cases":[]}
        for i,case in enumerate(load(x.phase+".json")):
            control=controls(b,case)
            order=PROFILES[i%3:]+PROFILES[:i%3]; trials=[]
            for profile in order:
                expected=SENTINEL if case["target"] is None else b["render"](profile,node(b,case["target"])).encode("ascii")
                attempts=[];prev=None
                for j in range(2):
                    model=n.decode(messages(b,profile,case,prev),expected)
                    prev=bytes.fromhex(model["raw_hex"])
                    started=time.monotonic_ns();r=grade(b,profile,case,prev);judge_ns=time.monotonic_ns()-started
                    row={"index":j,"model":model,"judge":r,"grade_ns":judge_ns};attempts.append(row)
                    if good(row,case):break
                trials.append({"profile":profile,"attempts":attempts})
                # Save each finished arm before moving to the next one.
                if len(trials)==1:out["cases"].append({"id":case["id"],"family":case["family"],"controls":control,"trials":trials})
                write(x.output,out)
if __name__=="__main__":main()

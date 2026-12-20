"""Check native GBNF transport only; load public model to access vocabulary, never infer."""
from pathlib import Path
import hashlib,json,sys
from grammar_native import attach
H=Path(__file__).resolve().parent
LOCK=json.loads((H/"model-lock.json").read_text())
PROJECT=json.loads((H/"projects.json").read_text())
CONTROL=json.loads((H/"grammar-controls.json").read_text())
def encoded(h):
    return "".join(r"\n" if b==10 else r"\t" if b==9 else chr(b) if 32<=b<=126 else rf"\x{b:02x}" for b in bytes.fromhex(h))
def known(project):
    payload=project["body_new"]
    if payload.startswith("b'"): payload=payload[2:-1]
    return ("BODY "+payload+"\n"+"\n".join("CASE "+k+" "+encoded(v) for k,v in sorted(project["expected_after"].items()))).encode()
if __name__=="__main__":
    model,sampler=map(Path,sys.argv[1:3])
    assert hashlib.sha256(sampler.read_bytes()).hexdigest()==LOCK["native_py_sha256"]
    with model.open("rb") as handle:
        assert hashlib.file_digest(handle,"sha256").hexdigest()==LOCK["runtime"]["model_sha256"]
    sys.path.insert(0,str(sampler.parent))
    from native import Native
    import llama_cpp,numpy
    assert llama_cpp.__version__==LOCK["packages"]["llama-cpp-python"] and numpy.__version__==LOCK["packages"]["numpy"]
    assert all(hashlib.sha256((Path(llama_cpp.__file__).parent/"lib"/k).read_bytes()).hexdigest()==v for k,v in LOCK["native_libs"].items())
    n=attach(Native)(model,LOCK["runtime"])
    def prohibited(*args,**kw): raise AssertionError("no model forward passes in grammar-only qualification")
    n.cpp.eval=prohibited
    n.decode=prohibited
    summary={}
    for group,expected in (("grammar_admits",True),("grammar_refuses",False)):
        for name,text in CONTROL[group].items():
            accepted=n.admits(text.encode())
            assert accepted==expected,(name,accepted,expected)
            summary[name]={"native_accepts":accepted,"token_positions":len(n.tokenize(text.encode())),"status":"as-preregistered"}
    fit={}
    for name,project in PROJECT.items():
        p=known(project)
        assert n.admits(p)
        fit[name]=len(n.tokenize(p))+1
        assert fit[name]<LOCK["runtime"]["cap"]
    print(json.dumps({"grammar_shape_controls":summary,"known_answer_tokens_including_stop":fit,"actual_model_forward_calls":0},indent=2,sort_keys=True))

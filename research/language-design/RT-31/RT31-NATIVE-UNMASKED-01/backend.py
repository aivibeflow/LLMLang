"""Materialize only exact preexisting profile renderer and semantic backend files from pinned Git."""
from contextlib import contextmanager
from hashlib import sha256
from pathlib import Path
import json
import re
import runpy
import subprocess
import sys
import tempfile
import types
from itertools import product

PROFILES=("infix/1","json-tree/1","s-expression/1")
ROOT_PATH="research/language-design/RT-31/CROSS-PROFILE-SPG-01/run.py"
PROTO_TESTS="research/PROTOTYPES/DEPENDENCY-GRAPH-01/tests"
ARGS=(-19,-6,-2,0,1,9,31)
SENTINEL=b"UNSUPPORTED"
FRAME=re.compile(rb"\A```[A-Za-z0-9_+-]*\n(.*?)\n```\Z",re.DOTALL)
SPACE=b" \t\r\n"

@contextmanager
def engine(repo,protocol):
    root=protocol["base"]
    with tempfile.TemporaryDirectory(prefix="rt31-exact-profile-") as directory:
        d=Path(directory)
        for relative,digest in protocol["backend_git_blobs"].items():
            got=subprocess.check_output(["git","-C",str(repo),"rev-parse",root+":"+relative]).decode().strip()
            assert got==digest
            dst=d/relative;dst.parent.mkdir(parents=True,exist_ok=True)
            dst.write_bytes(subprocess.check_output(["git","-C",str(repo),"cat-file","blob",digest]))
        # Isolate the old namespace tests import from similarly named installed packages.
        tests=types.ModuleType("tests");tests.__path__=[str(d/PROTO_TESTS)];sys.modules["tests"]=tests
        sys.path.insert(0,str((d/ROOT_PATH).parent))
        b=runpy.run_path(str(d/ROOT_PATH))
        assert tuple(b["PROFILES"])==PROFILES
        yield b

def node(b,row):
    return b["entry_term"](row[0],row[1],row[2],swap=row[3])
def graph(b,term):
    g=b["compile_program"](b["make_program"]("alternate",term))
    b["validate"](g)
    return g

def independent(row,x,choose):
    mode,delta,fallback,swap=row
    if not choose:return x+fallback,("fallback",)
    a,c=(x+delta,x) if swap else (x,x+delta)
    result=a-c if mode=="pin" else c-a+5
    return result,("right","left","compute") if swap else ("left","right","compute")

def parse_and_grade(b,p,case,reply):
    if reply==SENTINEL:return {"status":"unsupported" if case["target"] is None else "unsupported-refusal"}
    if case["target"] is None:return {"status":"unsupported-mishandled"}
    try:
        g=graph(b,b["parse"](p,reply.decode("utf-8")))
    except (b["FrontendError"],UnicodeError,RecursionError): return {"status":"syntax-error"}
    except (b["RepresentationError"],KeyError,TypeError,ValueError): return {"status":"graph-error"}
    try:
        obs=tuple(b["observe"](g,"entry",(x,f)) for x,f in product(ARGS,(False,True)))
    except (RuntimeError,ValueError,TypeError): return {"status":"graph-error"}
    want=tuple(independent(case["target"],x,f) for x,f in product(ARGS,(False,True)))
    value_mismatches=sum(a[0]!=c[0] for a,c in zip(obs,want,strict=True))
    effect_mismatches=sum(tuple(a[1])!=c[1] for a,c in zip(obs,want,strict=True))
    expected=graph(b,node(b,case["target"]))
    form=b["encode"](g); target=b["encode"](expected)
    exact=form==target
    if value_mismatches:status="value-error"
    elif effect_mismatches:status="trace-error"
    elif not exact:status="graph-scope-error"
    else:status="accepted"
    return {"status":status,"value_mismatches":value_mismatches,"effect_mismatches":effect_mismatches,
            "exact":exact,"graph_sha256":sha256(form).hexdigest(),"target_sha256":sha256(target).hexdigest()}

def unwrap(raw):
    stripped=raw.strip(SPACE); hit=FRAME.fullmatch(stripped)
    if hit and b"```" not in hit.group(1):
        return hit.group(1).strip(SPACE),"one-fence"
    return stripped, "outer-ascii-space" if stripped!=raw else "unchanged"

def grade(b,profile,case,raw):
    inner,mode=unwrap(raw)
    return {"raw_strict":parse_and_grade(b,profile,case,raw),"normalized":parse_and_grade(b,profile,case,inner),
            "normalized_hex":inner.hex(),"presentation":mode}

def controls(b,case):
    # All controls are authored separately from model responses, and no positive target is included as a candidate.
    if case["target"] is None:
        return {p:{"known":grade(b,p,case,SENTINEL),"unsupported_misuse":grade(b,p,case,b["render"](p,node(b,case["initial"])).encode())} for p in PROFILES}
    # Independent canonical binding/value/scope and an equal-result order-only negative.
    expected=b["encode"](graph(b,node(b,case["target"])))
    q=["op",0,7,False]
    dummy={"target":q}
    equivalent=[]
    checks={}
    for p in PROFILES:
        source=b["render"](p,node(b,case["target"])); base=b["render"](p,node(b,case["initial"]))
        assert b["encode"](graph(b,b["parse"](p,source)))==expected
        file=b["render"](p,node(b,["op",0,7,True])).encode()
        no=grade(b,p,dummy,file)["normalized"]
        yes=grade(b,p,case,source.encode())["normalized"]
        broken=grade(b,p,case,(source + ")").encode())["normalized"]
        assert yes["status"]=="accepted" and no["status"]=="trace-error" and no["value_mismatches"]==0
        assert broken["status"]=="syntax-error"
        checks[p]={"known":yes,"equal_value_reordered":no,"invalid":broken,"original":grade(b,p,case,base.encode())}
    return checks

def card(b,p):
    # Every card is generated from the same unrelated semantic primitives, not from case-specific gold.
    t=b["render"]
    x=["arg","x"]; c=["arg","choose"]
    return "; ".join(label+": "+t(p,term) for label,term in (
        ("integer literal",11),("argument",x),("addition",["add",x,11]),("emit ordered event",["emit","demo",x]),
        ("named dispatch",["op","provider",x,x]),("direct implementation",["pin","primary",x,x]),
        ("conditional",["if",c,1,2])))
def messages(b,p,case,previous=None):
    source=b["render"](p,node(b,case["initial"]))
    system=("Edit one scalar expression. Output one complete replacement expression using only the shown syntax; "
            "do not add an outer response envelope, explanations or Markdown. If the requested behavior cannot be represented "
            "by these scalar, emit and provider-call constructs, reply exactly UNSUPPORTED.")
    user=("Syntax profile: "+p+"\nSyntax card: "+card(b,p)+"\nThe selected named provider is alternate. "
          "Evaluate arguments in the order shown.\nExisting: "+source+"\nRequest: "+case["request"])
    if previous is not None:
        user+=("\nYour previous reply, quoted as data: "+json.dumps(previous.decode("utf-8",errors="replace"),ensure_ascii=True)
              +"\nRecheck the exact original request, syntax, untouched branch, provider binding and effect order. Return the corrected replacement expression only, or UNSUPPORTED if it cannot be expressed.")
    return '<|im_start|>system\n'+system+'<|im_end|>\n<|im_start|>user\n'+user+'<|im_end|>\n<|im_start|>assistant\n'

"""Acquire matched live helper and caller edits through exact ordinary MCP."""
import argparse
from hashlib import file_digest
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
import sys
import tempfile
from time import perf_counter_ns

from guidance import select
from guidance._schema import SamplingParams
from guidance.models._base import Model
from guidance.models._engine import EngineInterpreter
from guidance.models._engine._tokenizer import TokenizerWrappable

from oracle import CASE,TASKS
from provider import evaluate


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
RUNTIME = next(path for path in P["pins"] if path.endswith("/run.py"))
BRIDGE = next(path for path in P["pins"] if path.endswith("/bridge.c"))


def hashfile(path):
    with Path(path).open("rb") as stream:
        return file_digest(stream,"sha256").hexdigest()


def pinned(path):
    def git(*args):
        return subprocess.check_output(["git","-C",str(ROOT),*args])
    identity = P["pins"][path]
    assert git("rev-parse",f"{P['baseline']}:{path}").decode().strip()==identity
    return git("cat-file","blob",identity)


def controls(client,read_object):
    cases = []
    for case in CASE.values():
        for route in ("semantic","text"):
            cases.append((case,route,"reference",reference(case),{"bind":"gross","membership":"passed"},"accepted"))
    t03,t04 = CASE["t03"],CASE["t04"]
    cases.extend([(t03,"text","unused",reference(t03),{"bind":"inline"},"structure-refused"),
                  (t03,"semantic","wrong_argument",reference(t03),{"bind":"unit"},"verification-refused"),
                  (t04,"semantic","early_cap",reference(t04)|{"cap boundary":"early"},
                   {"bind":"gross","membership":"passed"},"verification-refused"),
                  (t04,"text","nearest",reference(t04)|{"rounding":"nearest"},
                   {"bind":"gross","membership":"passed"},"verification-refused")])
    rows = []
    for case,route,control,hfields,cfields,want in cases:
        name = "control_"+"_".join((case["id"],route,control))
        result,_ = evaluate(client,read_object,case,hfields,cfields,route,name)
        assert result["status"]==want,(case["id"],route,control,result)
        rows.append({"id":case["id"],"route":route,"control":control,"helper_fields":hfields,"caller_fields":cfields,"result":result})
    return rows


def reference(case):
    if case["family"]=="T03":
        return {"boundary":">=","threshold":str(case["threshold"]),"amount":str(case["amount"])}
    return {"divisor":str(case["divisor"]),"cap":str(case["cap"]),"rounding":"floor",
            "cap boundary":"exact","selection":"larger","nonmember":"ordinary"}


def plan(case):
    t,amount = case["threshold"],case["amount"]
    htext = f"Private rebate from gross g. Ordinary rule: {amount} cents when g is at least {t}, else 0.\n"
    ctext = "Public quote: multiply u by q into gross once, call the exact private rebate on gross, subtract its result.\n"
    cfields = {"bind":["gross","unit","inline"]}
    if case["family"]=="T03":
        hfields = {"boundary":[">=",">","<"],"threshold":[str(t-1),str(t),str(t+1)],
                   "amount":[str(amount-5),str(amount),str(amount+5)]}
    else:
        divisor,cap = case["divisor"],case["cap"]
        htext += f"Members get floor(g / {divisor}) capped at {cap}. Use the larger offer once. Nonmembers keep ordinary.\n"
        hfields = {"divisor":[str(divisor-1),str(divisor),str(divisor+1)],"cap":[str(cap-1),str(cap),str(cap+1)],
                   "rounding":["floor","nearest"],"cap boundary":["exact","early"],
                   "selection":["larger","stack"],"nonmember":["ordinary","none"]}
        ctext += "Pass through the original member flag.\n"
        cfields["membership"] = ["passed","false"]
    return {"helper":(htext,hfields),"caller":(ctext,cfields)}


def recorder(base):
    class Recorder(base):
        def __init__(self,native,tokenizer):
            super().__init__(native,tokenizer)
            self.tokens = []

        def get_next_token_with_top_k(self,*args,**kwargs):
            token = super().get_next_token_with_top_k(*args,**kwargs)
            mask = kwargs.get("mask") if "mask" in kwargs else args[3] if len(args)>3 else None
            assert mask is None or mask[token.token_id]
            self.tokens.append({"segment":self.segment,"id":token.token_id,"masked":mask is not None})
            return token
    return Recorder


def generate(state,engine,stage,prompt,fields):
    engine.segment = stage
    start = perf_counter_ns()
    state += prompt
    output = {}
    for index,(field,values) in enumerate(fields.items()):
        capture = f"{stage}_{index}"
        state += field+": "
        state += select(values,name=capture)
        output[field] = state[capture]
        state += "\n"
    elapsed = perf_counter_ns()-start
    assert max(len(call["token_ids"]) for call in engine.trace)<=256
    return state,output,elapsed


def diagnostic(outcome,feedback):
    generic = f"\nToolchain check: {outcome['status']}. Recheck the original request.\n"
    proof = outcome["proof"] or {}
    if feedback=="generic" or not proof.get("witnesses"):
        return generic
    witness = proof["witnesses"][0]
    values = ",".join(f"{key}={val}" for key,val in sorted(witness["arguments"].items()))
    return generic+f"Source replay {values}; output={witness['observed_outcome']['value']}.\n"


def workflow(client,read_object,model_runtimes,engine_type,case,split,route,feedback):
    instruction = plan(case)
    contexts,engines,fields = {},{},{}
    generation = {}
    for role,(prompt,domain) in instruction.items():
        engine = engine_type(*model_runtimes[role])
        engines[role] = engine
        state = Model(interpreter=EngineInterpreter(engine),echo=False,sampling_params=SamplingParams(temperature=0))
        contexts[role],fields[role],generation[role] = generate(state,engine,"first",prompt,domain)
    ident = "live_"+"_".join((case["id"],route,feedback))
    first,cost = evaluate(client,read_object,case,fields["helper"],fields["caller"],route,ident+"_first")
    clock = {"id":case["id"],"route":route,"feedback":feedback,"first_model":generation,"first_tools":cost,
             "repair_model":None,"repair_tools":None}
    retry,feedback_text,final = None,None,first
    if first["status"]!="accepted":
        retry = {}
        clock["repair_model"] = {}
        feedback_text = diagnostic(first,feedback)
        for role,(_prompt,domain) in instruction.items():
            _state,retry[role],clock["repair_model"][role] = generate(contexts[role],engines[role],"repair",feedback_text,domain)
        final,clock["repair_tools"] = evaluate(client,read_object,case,retry["helper"],retry["caller"],route,ident+"_repair")
    return {"id":case["id"],"split":split,"route":route,"feedback":feedback,"plan":instruction,
            "first_fields":fields,"first_result":first,"retry_fields":retry,"retry_prompt":feedback_text,"final_result":final,
            "model":{role:{"tokens":engine.tokens,"prefix":engine.trace} for role,engine in engines.items()}},clock


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets",type=Path,required=True)
    parser.add_argument("--server",type=Path,required=True)
    parser.add_argument("--timing",type=Path,required=True)
    parser.add_argument("--controls-only",action="store_true")
    args = parser.parse_args()
    assert os.environ["PYTHONHASHSEED"]==str(P["seed"])
    assert P["packages"]=={key:version(key) for key in P["packages"]}
    assert all(hashfile(args.assets/name)==digest for name,digest in P["assets"].items())
    rust = subprocess.check_output(["which","rustc"]).decode().strip()
    assert P["tools"]=={"server":hashfile(args.server),"boogie":hashfile(os.environ["BOOGIE"]),
                         "z3":hashfile(os.environ["Z3"]),"rustc":hashfile(rust)}
    rows,clocks = [],[]
    with tempfile.TemporaryDirectory(prefix="provider-workflow-live-") as temp:
        root = Path(temp)
        for path in P["pins"]:
            data = pinned(path)
            target = root/path
            target.parent.mkdir(parents=True,exist_ok=True)
            target.write_bytes(data)
        sys.path.insert(0,str(root/"draft/build/server/tests"))
        from mcp_e2e import read_object,server,shutdown_suite_daemons
        try:
            with server(args.server.resolve(),root/"state",timeout=160) as client:
                if args.controls_only:
                    return controls(client,read_object)
                guide = runpy.run_path(str(root/RUNTIME))
                guide["LocalModel"].__init__.__globals__.update({"pinned":pinned,"BRIDGE":BRIDGE})
                runtimes = {}
                try:
                    for role in ("helper","caller"):
                        scratch = root / (role + "-checkpoint")
                        scratch.mkdir()
                        native = guide["LocalModel"](scratch,args.assets.resolve())
                        tokens = TokenizerWrappable(eos_token_id=2,bos_token_id=1,tokens=native.pieces,
                                                    special_token_ids=[0,1,2],encode_callable=native.encode).as_ll_tokenizer()
                        runtimes[role] = native,guide["NativeTokenizer"](native,tokens)
                    engine = recorder(guide["GuidanceEngine"])
                    for split,tasks in TASKS.items():
                        for index,case in enumerate(tasks):
                            arms = P["arms"][index:]+P["arms"][:index]
                            for route,feedback in arms:
                                row,clock = workflow(client,read_object,runtimes,engine,case,split,route,feedback)
                                rows.append(row)
                                clocks.append(clock)
                finally:
                    for native,_tokenizer in runtimes.values():
                        native.api.research_close()
        finally:
            shutdown_suite_daemons()
    args.timing.write_text(json.dumps({"host":platform.release(),"affinity":sorted(os.sched_getaffinity(0)),"rows":clocks},
                                      indent=2,sort_keys=True)+"\n")
    return {"id":P["id"],"model_sha256":P["assets"]["stories15M.bin"],"server_sha256":P["tools"]["server"],"rows":rows}


if __name__ == "__main__":
    print(json.dumps(main(),indent=2,sort_keys=True))

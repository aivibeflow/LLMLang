"""Acquire live same-task A-E and paired maintenance F from a pinned local model."""
import argparse
from hashlib import file_digest, sha256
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

from toolchain import Session, body, rules


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
F = json.loads((HERE / "fixtures.json").read_bytes())
BRIDGE = next(path for path in P["pins"] if path.endswith("/bridge.c"))
RUNTIME = next(path for path in P["pins"] if path.endswith("/run.py"))


def hashfile(path):
    with Path(path).open("rb") as stream:
        return file_digest(stream,"sha256").hexdigest()


def pinned(path):
    def git(*args):
        return subprocess.check_output(["git","-C",str(ROOT),*args])
    identity = P["pins"][path]
    assert git("rev-parse",f"{P['baseline']}:{path}").decode().strip() == identity
    return git("cat-file","blob",identity)


def recorder(base):
    class Recorder(base):
        def __init__(self, native, tokens):
            super().__init__(native,tokens)
            self.selected = []

        def get_next_token_with_top_k(self,*args,**kwargs):
            value = super().get_next_token_with_top_k(*args,**kwargs)
            mask = kwargs.get("mask") if "mask" in kwargs else args[3] if len(args)>3 else None
            assert mask is None or mask[value.token_id]
            self.selected.append({"segment":self.segment,"id":value.token_id,"masked":mask is not None})
            return value
    return Recorder


def model_state(native,tokenizer,engine):
    record = engine(native,tokenizer)
    return Model(interpreter=EngineInterpreter(record),echo=False,sampling_params=SamplingParams(temperature=0)),record


def generate(state,engine,phase,text,fields):
    start = perf_counter_ns()
    choices = {}
    engine.segment = phase
    state += text
    for index,(field,values) in enumerate(fields.items()):
        key = f"{phase}_{index}"
        state += field + ": "
        state += select(values,name=key)
        choices[field] = state[key]
        state += "\n"
    elapsed = perf_counter_ns()-start
    assert max(len(call["token_ids"]) for call in engine.trace) <= 256
    return state,choices,elapsed


def reference(task,delay):
    return {"delay":str(delay),"test":F["tasks"][task][1]}


def prompts(task,arm,contract):
    delay = 2 if arm.startswith("F") else 0
    base = (F["tasks"][task][0]+f" Delay {delay}. a=15..20 q=5..20. Test a vs q+delay for 1.\n")
    author = base+"Contract (free means unconstrained).\n" if arm in ("D","E") else None
    text = base if arm != "D" else ""
    if arm.startswith("F"):
        text += "Keep old exports. Prior delay 0 test "+F["tasks"][task][1]+". Add new entry.\n"
    if arm != "A":
        text += "Contract: "+"; ".join(x["predicate"] for x in rules(contract))+".\n"
    return author,text+"Body.\n"


def diagnostic(arm,proof):
    if arm in ("C","D","E","F1") and not proof["verified"] and proof["witnesses"]:
        w = proof["witnesses"][0]
        return f"Verifier rejects a={w['arguments']['a']} q={w['arguments']['q']} output={w['observed_outcome']['value']}. Revise.\n"


def control(svc,task,native,delay):
    ref = reference(task,delay)
    counts = {}
    for arm in P["arms"]:
        if arm.startswith("F") != bool(delay):
            continue
        author,text = prompts(task,arm,ref)
        context = ""
        for field,choice in ref.items():
            assert all(choice in F[k][field] for k in ("contract_fields","body_fields"))
        answer = "".join(k+": "+v+"\n" for k,v in ref.items())
        if author:
            context = author+answer
            counts[arm+"_author"] = 1+len(native.encode(context.encode()))
            if arm == "E":
                context = ""
        context += text+answer
        if arm in ("C","D","E","F1"):
            context += "Verifier rejects a=20 q=20 output=1. Revise.\n"+answer
        counts[arm] = 1+len(native.encode(context.encode()))
    if not delay:
        for arm in ("D","E"):
            for offset in F["contract_fields"]["delay"]:
                for test in F["contract_fields"]["test"]:
                    spec = {"delay":offset,"test":test}
                    author,text = prompts(task,arm,spec)
                    prefix = author+f"delay: {offset}\ntest: {test}\n" if arm=="D" else ""
                    # Include a full initial attempt before the business-correct retry.
                    transcript = prefix+text+"delay: 2\ntest: always\nVerifier rejects a=20 q=20 output=1. Revise.\n"+answer
                    counts[f"{arm}/{offset}/{test}"] = 1+len(native.encode(transcript.encode()))
    assert max(counts.values()) < 256
    result = {}
    for name,test in [("positive",ref["test"]),("edge",F["tasks"][task][2])]:
        fields = ref | {"test":test}
        w,freeze = svc.draft(name+str(delay),fields,ref)
        proof = svc.check(w)
        if name == "positive":
            assert proof["verified"],proof
        else:
            assert proof["witnesses"] and not proof["verified"],proof
        result[name] = dict(fields=fields,freeze=freeze,proof=proof)
    return dict(counts=counts,checks=result)


def save(path,data):
    with path.open("x") as out:
        json.dump(data,out,sort_keys=True,indent=1)
        out.write("\n")


def trial(svc,models,out,task,arm,baseline):
    ref = reference(task,2 if baseline else 0)
    author,_ = prompts(task,arm,ref)
    state,engine = model_state(*models)
    contract = ref
    separate = None
    clock = {"author":0,"repair":0,"recheck":0}
    if author:
        state,contract,clock["author"] = generate(state,engine,"contract",author,F["contract_fields"])
        save(out/(arm+"-contract.json"),dict(prompt=author,fields=contract,rules=rules(contract)))
        if arm == "E":
            separate = dict(calls=engine.trace,selected=engine.selected)
            state,engine = model_state(*models)
    _,prompt = prompts(task,arm,contract)
    state,first,clock["first"] = generate(state,engine,"first",prompt,F["body_fields"])
    start = perf_counter_ns()
    w,frozen = svc.draft("trial_"+arm.lower(),first,contract,baseline)
    retained = svc.assert_retained(w,baseline) if baseline else None
    initial = dict(arm=arm,task=task,prompt=prompt,fields=first,contract=contract,rules=rules(contract),
                   freeze=frozen,retained=retained,snapshot=baseline and baseline["snapshot"],
                   separate=separate,calls=list(engine.trace),selected=list(engine.selected))
    save(out/(arm+"-first.json"),initial)

    def check(workspace,freeze,fields,phase):
        proof = svc.check(workspace)
        if not author:
            return dict(primary=proof)
        clone,copy = svc.draft(phase+"_"+arm.lower(),fields,ref)
        assert copy["canonicalBody"] == freeze["canonicalBody"]
        return dict(primary=proof,copy=copy,reference=svc.check(clone))

    proofs = check(w,frozen,first,"blind")
    clock["initial_tools"] = perf_counter_ns()-start
    feedback = diagnostic(arm,proofs["primary"])
    final,receipt,checks = first,frozen,proofs
    if feedback:
        state,final,clock["repair"] = generate(state,engine,"repair",feedback,F["body_fields"])
        start = perf_counter_ns()
        updated,receipt = svc.repair(w,frozen,final)
        if baseline:
            assert svc.assert_retained(updated,baseline) == retained
        checks = check(updated,receipt,final,"second")
        clock["recheck"] = perf_counter_ns()-start
    save(out/(arm+"-final.json"),dict(initial=proofs,feedback=feedback,fields=final,freeze=receipt,
         checks=checks,calls=engine.trace,selected=engine.selected,ns=clock))
    return contract


def panel(svc,task,contracts):
    results = []
    for i,(delay,spec) in enumerate(sorted(contracts)):
        contract = dict(spec)
        for test in (F["tasks"][task][2],"always","never"):
            fields = {"delay":str(delay),"test":test}
            w,freeze = svc.draft(f"mutation_{i}_{len(results)}",fields,contract)
            results.append(dict(delay=delay,contract=contract,fields=fields,freeze=freeze,proof=svc.check(w)))
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets",type=Path,required=True)
    parser.add_argument("--server",type=Path,required=True)
    parser.add_argument("--out",type=Path,required=True)
    parser.add_argument("task",choices=F["tasks"])
    parser.add_argument("--preflight",action="store_true")
    args = parser.parse_args()
    assert os.environ["PYTHONHASHSEED"] == str(P["seed"])
    assert P["packages"] == {key:version(key) for key in P["packages"]}
    assert all(hashfile(args.assets/name)==digest for name,digest in P["assets"].items())
    rust = subprocess.check_output(["which","rustc"]).decode().strip()
    assert P["tools"] == {"server":hashfile(args.server),"boogie":hashfile(os.environ["BOOGIE"]),
                          "z3":hashfile(os.environ["Z3"]),"rustc":hashfile(rust)}
    args.out.mkdir()
    with tempfile.TemporaryDirectory(prefix="contract-feedback-live-") as temp:
        root = Path(temp)
        for path in P["pins"]:
            data = pinned(path)
            out = root / path
            out.parent.mkdir(parents=True,exist_ok=True)
            out.write_bytes(data)
        sys.path.insert(0,str(root/"draft/build/server/tests"))
        from mcp_e2e import read_object, server, shutdown_suite_daemons
        guide = runpy.run_path(str(root/RUNTIME))
        guide["LocalModel"].__init__.__globals__.update({"pinned":pinned,"BRIDGE":BRIDGE})
        native = guide["LocalModel"](root,args.assets.resolve())
        token_io = TokenizerWrappable(eos_token_id=2,bos_token_id=1,tokens=native.pieces,
                                       special_token_ids=[0,1,2],encode_callable=native.encode).as_ll_tokenizer()
        tokenizer = guide["NativeTokenizer"](native,token_io)
        models = native,tokenizer,recorder(guide["GuidanceEngine"])
        try:
            with server(args.server.resolve(),root/"catalog",timeout=160) as client:
                svc = Session(client,read_object)
                task = args.task
                prior = reference(task,0)
                baseline = svc.baseline(prior,prior,task)
                save(args.out/"baseline.json",baseline)
                save(args.out/"controls.json",[control(svc,task,native,d) for d in (0,2)])
                if not args.preflight:
                    contracts = set()
                    for arm in P["arms"]:
                        maintenance = arm.startswith("F")
                        contract = trial(svc,models,args.out,task,arm,baseline if maintenance else None)
                        contracts.add((2 if maintenance else 0,tuple(sorted(contract.items()))))
                    save(args.out/"mutations.json",panel(svc,task,contracts))
                save(args.out/"trace.json",dict(operations=svc.trace,ns=svc.clock,
                     cpu=sorted(os.sched_getaffinity(0)),host=platform.release()))
        finally:
            native.api.research_close()
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()

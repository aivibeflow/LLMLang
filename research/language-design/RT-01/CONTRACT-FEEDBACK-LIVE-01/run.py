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

from oracle import body_observations, compare_edits, contract_observations, detection
from toolchain import Session, body, rules


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
F = json.loads((HERE / "fixtures.json").read_bytes())
BRIDGE = next(path for path in P["pins"] if path.endswith("/bridge.c"))
RUNTIME = next(path for path in P["pins"] if path.endswith("/run.py"))
REFERENCE = F["reference_contract"]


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


def draft_prompt(floor):
    return ("Stock hold. a is available from 0 to 20. q is request from 1 to 20. "
            f"Subtract q only if at least {floor} units would remain. On shortage return a unchanged.\n")


def contract_text(contract,floor):
    predicates = rules(contract,floor)
    return "Contract: " + "; ".join(row["kind"]+" "+row["predicate"] for row in predicates)+".\n"


def disclose(proof):
    witness = next(iter(proof["witnesses"]),None)
    if witness is None:
        return None
    a,q = (witness["arguments"][name] for name in ("a","q"))
    result = witness["observed_outcome"]["value"]
    return f"\nVerifier rejects. Source replay a={a}, q={q}, output={result}. Revise fields.\n"


def model_record(engine):
    return {"calls":engine.trace,"selected_tokens":engine.selected}


def product_trial(svc,models,root,arm,baseline):
    floor = int(arm.startswith("F"))*F["maintenance_floor"]
    state,engine = model_state(*models)
    author_engine = None
    authored = arm in ("D","E")
    selected_contract,contract_ns = REFERENCE,0
    contract_prompt = None
    if authored:
        contract_prompt = draft_prompt(floor)+"Author the formal contract fields.\n"
        state,selected_contract,contract_ns = generate(state,engine,"contract",contract_prompt,F["contract_fields"])
        author_engine = engine
        frozen_contract_file = root / (arm+"-contract.json")
        frozen_contract_file.write_text(json.dumps(rules(selected_contract,floor),sort_keys=True))
        if arm == "E":
            state,engine = model_state(*models)
    text = draft_prompt(floor)+"Write the stock function fields.\n"
    if arm != "A":
        text += contract_text(selected_contract,floor)
    if baseline:
        text += "Previous published rule: subtract q when q <= a. Preserve the prior exports.\n"
    state,first,first_ns = generate(state,engine,"first",text,F["body_fields"])
    (root/(arm+"-first.json")).write_text(json.dumps({"fields":first,"canonicalBody":body(first)},sort_keys=True))
    timed_start = len(svc.clock)
    w,frozen = svc.draft("trial_"+arm.lower(),first,selected_contract,floor,baseline)
    retained = svc.assert_retained(w,baseline) if baseline else None
    proof = svc.check(w)
    primary_end = len(svc.clock)
    independent_reference = proof
    if authored:
        ref,clone = svc.draft("reference_"+arm.lower(),first,REFERENCE,floor)
        assert clone["canonicalBody"] == frozen["canonicalBody"]
        independent_reference = svc.check(ref)
    first_last = len(svc.clock)
    diagnostic = disclose(proof) if arm in ("C","D","E","F1") and not proof["verified"] else None
    final,receipt,final_proof,last_reference,repair_ns = first,frozen,proof,independent_reference,0
    if diagnostic:
        state,final,repair_ns = generate(state,engine,"repair",diagnostic,F["body_fields"])
        updated,receipt = svc.repair(w,frozen,final)
        if baseline:
            assert svc.assert_retained(updated,baseline) == retained
        final_proof = svc.check(updated) if receipt != frozen else proof
        if authored and receipt != frozen:
            ref,clone = svc.draft("final_reference_"+arm.lower(),final,REFERENCE,floor)
            assert clone["canonicalBody"] == receipt["canonicalBody"]
            last_reference = svc.check(ref)
        elif not authored:
            last_reference = final_proof
    if authored:
        assert json.loads(frozen_contract_file.read_bytes()) == rules(selected_contract,floor)
    return {"arm":arm,"floor":floor,"start_snapshot":baseline["snapshot"] if baseline else None,"retained":retained,
            "contract_authored":authored,"contract_fields":selected_contract,"contract_rules":rules(selected_contract,floor),
            "contract_observations":contract_observations(selected_contract,floor),"contract_prompt":contract_prompt,
            "body_prompt":text,"first":first,"first_freeze":frozen,"first_proof":proof,"first_reference":independent_reference,
            "first_oracle":body_observations(first,floor),"first_class":detection(first,floor,proof["status"],proof["witnesses"]),
            "feedback":diagnostic,"final":final,"final_freeze":receipt,"final_proof":final_proof,"final_reference":last_reference,
            "final_oracle":body_observations(final,floor),"delta":compare_edits(first,final,floor),
            "model":model_record(engine),"separate_author":model_record(author_engine) if arm=="E" else None}, {
            "arm":arm,"author_ns":contract_ns,"first_model_ns":first_ns,"repair_model_ns":repair_ns,
            "first_tool_ns":sum(x["ns"] for x in svc.clock[timed_start:primary_end]),
            "first_secondary_tool_ns":sum(x["ns"] for x in svc.clock[primary_end:first_last]),
            "repair_tool_ns":sum(x["ns"] for x in svc.clock[first_last:])}


def mutation_panel(svc,arms):
    variants = {(row["floor"],tuple(sorted(row["contract_fields"].items()))) for row in arms}
    result = []
    for index,(floor,spec) in enumerate(sorted(variants)):
        contract = dict(spec)
        for label,mutation in F["mutations"].items():
            fields = F["baseline"] | {"floor":str(floor)} | mutation
            w,frozen = svc.draft(f"mutation_{index}_{label}",fields,contract,floor)
            status = svc.check(w)
            result.append({"id":label,"floor":floor,"contract":contract,"fields":fields,"freeze":frozen,"proof":status,
                           "oracle":body_observations(fields,floor),
                           "classification":detection(fields,floor,status["status"],status["witnesses"])})
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets",type=Path,required=True)
    parser.add_argument("--server",type=Path,required=True)
    parser.add_argument("--timing",type=Path,required=True)
    args = parser.parse_args()
    assert os.environ["PYTHONHASHSEED"] == str(P["seed"])
    assert P["packages"] == {key:version(key) for key in P["packages"]}
    assert all(hashfile(args.assets/name)==digest for name,digest in P["assets"].items())
    rust = subprocess.check_output(["which","rustc"]).decode().strip()
    assert P["tools"] == {"server":hashfile(args.server),"boogie":hashfile(os.environ["BOOGIE"]),
                          "z3":hashfile(os.environ["Z3"]),"rustc":hashfile(rust)}
    rows,clocks = [],[]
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
                baseline = svc.baseline(F["baseline"],REFERENCE)
                for arm in P["arms"]:
                    row,clock = product_trial(svc,models,root,arm,baseline if arm.startswith("F") else None)
                    rows.append(row)
                    clocks.append(clock)
                panel = mutation_panel(svc,rows)
        finally:
            native.api.research_close()
            shutdown_suite_daemons()
    args.timing.write_text(json.dumps({"host":platform.release(),"affinity":sorted(os.sched_getaffinity(0)),
                                       "rows":clocks,"tool_clock":svc.clock},indent=2,sort_keys=True)+"\n")
    return {"experiment":P["id"],"source_server":P["tools"]["server"],"baseline":baseline,
            "rows":rows,"mutations":panel,"tool_trace":svc.trace}


if __name__ == "__main__":
    print(json.dumps(main(),indent=2,sort_keys=True))

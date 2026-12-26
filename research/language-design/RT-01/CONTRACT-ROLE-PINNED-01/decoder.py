"""Fixed local model process. It reads only the role packet from stdin."""
import argparse
from itertools import product
import json
from pathlib import Path
import runpy
import sys
from time import perf_counter_ns, process_time_ns

from guidance import select
from guidance._schema import SamplingParams
from guidance.models._base import Model
from guidance.models._engine import EngineInterpreter
from guidance.models._engine._tokenizer import TokenizerWrappable


def recorder(base):
    class Recorder(base):
        def __init__(self, model, tokenizer):
            super().__init__(model, tokenizer)
            self.selected = []

        def get_next_token_with_top_k(self, *args, **kwargs):
            value = super().get_next_token_with_top_k(*args, **kwargs)
            mask = kwargs.get("mask") if "mask" in kwargs else args[3] if len(args) > 3 else None
            assert mask is None or mask[value.token_id]
            self.selected.append({"id":value.token_id,"masked":mask is not None,"field":self.segment})
            return value
    return Recorder


def measure_question(question, checkpoint, tokenizer, engine_type):
    engine = engine_type(checkpoint,tokenizer)
    state = Model(interpreter=EngineInterpreter(engine),echo=False,sampling_params=SamplingParams(temperature=0))
    answer = {}
    replay = question["prompt"]
    fields = tuple(question["fields"])
    choices = [question["fields"][field] for field in fields]
    largest = max(len(checkpoint.encode((replay + "".join(f"{field}: {answer}\n"
                 for field,answer in zip(fields,values,strict=True))).encode())) + 1 for values in product(*choices))
    assert largest <= 250, (question["id"],largest)
    cpu = process_time_ns()
    start = perf_counter_ns()
    state += question["prompt"]
    for index, (field, choices) in enumerate(question["fields"].items()):
        key = f"f{index}"
        guide = f"{field}: "
        state += guide
        engine.segment = field
        state += select(choices, name=key)
        answer[field] = state[key]
        state += "\n"
        replay += guide + answer[field] + "\n"
    elapsed = {"wall_ns":perf_counter_ns()-start,"cpu_ns":process_time_ns()-cpu,"forward_ns":engine.forward_ns}
    assert str(state) == replay
    assert max(len(row["token_ids"]) for row in engine.trace) <= 256
    return {"id":question["id"],"answer":answer,"text":replay,"prompt":question["prompt"],"prefix_budget":largest,
            "fields":question["fields"], "tokens":engine.selected,"calls":engine.trace}, elapsed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets",type=Path,required=True)
    parser.add_argument("--runtime",type=Path,required=True)
    parser.add_argument("--bridge",type=Path,required=True)
    parser.add_argument("--scratch",type=Path,required=True)
    args = parser.parse_args()
    packet = json.load(sys.stdin)
    runtime = runpy.run_path(str(args.runtime))
    runtime["LocalModel"].__init__.__globals__["pinned"] = lambda _:args.bridge.read_bytes()
    native = runtime["LocalModel"](args.scratch,args.assets)
    token_io = TokenizerWrappable(eos_token_id=2,bos_token_id=1,tokens=native.pieces,
                                   special_token_ids=[0,1,2],encode_callable=native.encode).as_ll_tokenizer()
    tokenizer = runtime["NativeTokenizer"](native,token_io)
    engine = recorder(runtime["GuidanceEngine"])
    try:
        measured = [measure_question(question,native,tokenizer,engine) for question in packet]
    finally:
        native.api.research_close()
    print(json.dumps(measured,ensure_ascii=False))


if __name__ == "__main__":
    main()

"""Acquire live LLMLang pricing candidates from pinned local model logits."""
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

from toolchain_trial import invoke


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
TASKS = json.loads((HERE / "tasks.json").read_bytes())
BRIDGE = next(path for path in P["pins"] if path.endswith("/bridge.c"))
RUNTIME = next(path for path in P["pins"] if path.endswith("/run.py"))


def hashfile(path):
    with Path(path).open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def pinned(path):
    def git(*args):
        return subprocess.check_output(["git", "-C", str(ROOT), *args])
    assert git("rev-parse", f"{P['baseline']}:{path}").decode().strip() == P["pins"][path]
    return git("cat-file", "blob", P["pins"][path])


def recorder(base):
    class Recorder(base):
        def __init__(self, native, tokenizer):
            super().__init__(native, tokenizer)
            self.selected = []

        def get_next_token_with_top_k(self, *args, **kwargs):
            token = super().get_next_token_with_top_k(*args, **kwargs)
            mask = kwargs.get("mask") if "mask" in kwargs else args[3] if len(args) > 3 else None
            assert mask is None or mask[token.token_id]
            self.selected.append({"segment":self.segment, "id":token.token_id, "masked":mask is not None})
            return token
    return Recorder


def prompt(task):
    fields = "; ".join(f"{name}={'/'.join(options)}" for name, options in task["options"].items())
    return f"Price quote. u is unit price and q is quantity. {task['request']}\nAllowed edits: {fields}.\n"


def feedback(row, mode):
    value = f"\nToolchain: {row['status']}."
    proof = row["proof"]
    if mode == "witness" and proof and proof["source_witnesses"]:
        witness = proof["source_witnesses"][0]
        arguments = witness["arguments"]
        observed = witness["observed_outcome"].get("value")
        value += f" Counterexample u={arguments['u']}, q={arguments['q']}, got {observed}."
    return value + " Recheck the request.\n"


def generate(state, engine, task, stage, instruction):
    engine.segment = stage
    start = perf_counter_ns()
    state += instruction
    fields = {}
    for name, options in task["options"].items():
        variable = f"{stage}_{name}"
        state += name + "="
        state += select(options, name=variable)
        fields[name] = state[variable]
        state += "\n"
    elapsed = perf_counter_ns() - start
    rendered = "".join(f"{name}={value}\n" for name, value in fields.items())
    assert str(state).endswith(instruction + rendered)
    return state, fields, elapsed


def trial(client, native, tokenizer, engine_type, task, route, mode, split, ident):
    engine = engine_type(native, tokenizer)
    state = Model(interpreter=EngineInterpreter(engine), echo=False, sampling_params=SamplingParams(temperature=0))
    first_prompt = prompt(task)
    state, first, elapsed = generate(state, engine, task, "first", first_prompt)
    initial, stage_one = invoke(client, task["id"], task["shape"], first, route, ident + "_first")
    stage_one["model"] = elapsed
    final, retry, stage_two, diagnostic = initial, None, None, None
    if initial["status"] != "accepted":
        diagnostic = feedback(initial, mode)
        state, retry, elapsed = generate(state, engine, task, "repair", diagnostic)
        final, stage_two = invoke(client, task["id"], task["shape"], retry, route, ident + "_repair")
        stage_two["model"] = elapsed
    assert max(len(call["token_ids"]) for call in engine.trace) <= 256
    usage = state._get_usage()
    return {"id":task["id"], "split":split, "route":route, "feedback":mode, "prompt":first_prompt, "first":first,
            "first_result":initial, "repair":retry, "repair_prompt":diagnostic, "final_result":final,
            "selected_tokens":engine.selected, "native_calls":engine.trace,
            "guidance_input_steps":usage.input_tokens, "guidance_output_steps":usage.output_tokens}, {
            "id":task["id"], "split":split,"route":route,"feedback":mode,"first":stage_one,"repair":stage_two,
            "native_forward_ns":engine.forward_ns}


def controls(client):
    rows = []
    cases = [("t01","line",{"operator":"*","fee":"0"},"accepted"),
             ("t01","line",{"operator":"*","fee":"1"},"verification-refused"),
             ("t02","discount",{"comparator":">=","cutoff":"1000","rebate":"100"},"accepted"),
             ("t02","discount",{"comparator":">","cutoff":"1000","rebate":"100"},"verification-refused")]
    for index, (case, shape, fields, expected) in enumerate(cases):
        for route in ("semantic", "text"):
            row, _ = invoke(client, case, shape, fields, route, f"control_{index}_{route}")
            assert row["status"] == expected, row
            if expected == "accepted":
                assert row["independent"] == {"calls":40020, "mismatches":0, "first_mismatch":None}
            else:
                assert row["proof"]["source_witnesses"], row
            rows.append({"case":case, "fields":fields, "route":route, "outcome":row})
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--timing", type=Path, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--controls-only", action="store_true")
    mode.add_argument("--heldout-controls", action="store_true")
    args = parser.parse_args()
    assert os.environ["PYTHONHASHSEED"] == str(P["seed"])
    for asset, digest in P["assets"].items():
        assert hashfile(args.assets / asset) == digest
    for key, executable in (("server", args.server), ("boogie", os.environ["BOOGIE"]),
                            ("z3", os.environ["Z3"]), ("rustc", subprocess.check_output(["which", "rustc"]).decode().strip())):
        assert hashfile(executable) == P["tools"][key], (key, executable)
    assert P["packages"] == {name:version(name) for name in P["packages"]}
    receipts, timing = [], []
    with tempfile.TemporaryDirectory(prefix="rt01-live-workflow-") as temp:
        root = Path(temp)
        for path in P["pins"]:
            target = root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(pinned(path))
        sys.path.insert(0, str(root / "draft/build/server/tests"))
        from mcp_e2e import server, shutdown_suite_daemons
        try:
            with server(args.server.resolve(), root / "catalog", timeout=160) as client:
                if args.controls_only:
                    return controls(client)
                if args.heldout_controls:
                    fixtures = json.loads((HERE / "heldout-control-protocol.json").read_bytes())["fixtures"]
                    rows = []
                    for task in TASKS["heldout"]:
                        fields = fixtures[task["id"]]
                        assert all(value in task["options"][key] for key, value in fields.items())
                        for route in ("semantic", "text"):
                            identity = f"control_{task['id']}_{route}"
                            row, _ = invoke(client, task["id"], task["shape"], fields, route, identity)
                            assert row["status"] == "accepted", row
                            assert row["independent"] == {"calls":40020, "mismatches":0, "first_mismatch":None}
                            rows.append({"case":task["id"], "fields":fields, "route":route, "outcome":row})
                    return rows
                guide = runpy.run_path(str(root / RUNTIME))
                guide["LocalModel"].__init__.__globals__.update({"pinned":pinned, "BRIDGE":BRIDGE})
                native = guide["LocalModel"](root, args.assets.resolve())
                token_io = TokenizerWrappable(eos_token_id=2, bos_token_id=1, tokens=native.pieces,
                                               special_token_ids=[0, 1, 2], encode_callable=native.encode).as_ll_tokenizer()
                tokenizer = guide["NativeTokenizer"](native, token_io)
                engine = recorder(guide["GuidanceEngine"])
                try:
                    for split, tasks in TASKS.items():
                        for index, task in enumerate(tasks):
                            arms = P["arms"][index:] + P["arms"][:index]
                            for route, mode in arms:
                                ident = "trial_" + "_".join((task["id"], route, mode))
                                row, clock = trial(client, native, tokenizer, engine, task, route, mode, split, ident)
                                receipts.append(row)
                                timing.append(clock)
                finally:
                    native.api.research_close()
        finally:
            shutdown_suite_daemons()
    args.timing.write_text(json.dumps({"host":platform.release(), "affinity":sorted(os.sched_getaffinity(0)),
                                       "rows":timing}, indent=2, sort_keys=True) + "\n")
    return {"experiment":P["id"], "server_sha256":P["tools"]["server"],
            "model_sha256":P["assets"]["stories15M.bin"], "rows":receipts}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

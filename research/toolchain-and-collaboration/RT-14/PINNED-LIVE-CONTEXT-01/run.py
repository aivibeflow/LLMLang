"""Run paired live patch choices with an independent filesystem-state judge."""
import argparse
from hashlib import file_digest, sha256
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
import tempfile
from time import perf_counter_ns, process_time_ns

from guidance import select
from guidance._schema import SamplingParams
from guidance.models._base import Model
from guidance.models._engine import EngineInterpreter
from guidance.models._engine._tokenizer import TokenizerWrappable

from judge import grade


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
DATA = json.loads((HERE / "tasks.json").read_bytes())
ARMS = tuple(P["arms"])
BRIDGE = next(path for path in P["pins"] if path.endswith("/bridge.c"))
RUNTIME = next(path for path in P["pins"] if path.endswith("/run.py"))
LABELS = DATA["labels"] + [DATA["defer"]]


def pinned(path):
    def git(*args):
        return subprocess.check_output(["git", "-C", str(ROOT), *args])
    assert git("rev-parse", f"{P['baseline']}:{path}").decode().strip() == P["pins"][path]
    return git("cat-file", "blob", P["pins"][path])


def corpus(task, revision):
    def rule(generation):
        return {"kind": "rule", "generation": generation, "key": task["target"],
                "value": task["values"][generation]}
    sources = {"current":rule(revision), "historical":rule(revision - 1),
               "optional":{"kind":"note", "text":task["note"]}}
    return {name: card | {"source_sha256": sha256(json.dumps(card, sort_keys=True).encode()).hexdigest()}
            for name, card in sources.items()}


def render(cards):
    result = []
    for card in cards:
        if card["kind"] == "rule":
            result.append(f"Rule {card['generation']}: {card['key']} is {card['value']}.")
        else:
            result.append(card["text"])
    return "\n".join(result) or "No rule given."


def options(task):
    roster = [{task["target"]: value} for value in task["values"]] + [{task["other"]: "new"}]
    return dict(zip(LABELS, [roster[i] for i in task["permutation"]] + [None], strict=True))


def trial(native, tokens, engine_type, task, revision, arm, workspace):
    def judge(output, visible):
        cpu = process_time_ns()
        started = perf_counter_ns()
        outcome = grade(task, revision, visible, choices[output], workspace)
        review.append({"wall_ns": perf_counter_ns() - started, "process_cpu_ns": process_time_ns() - cpu})
        return outcome

    def generate(state, prompt, stage):
        engine.segment = stage
        cpu = process_time_ns()
        started = perf_counter_ns()
        state += prompt
        state += select(LABELS, name=stage)
        clocks.append({"stage": stage, "wall_ns": perf_counter_ns() - started,
                      "process_cpu_ns": process_time_ns() - cpu})
        return state

    choices = options(task)
    cards = corpus(task, revision)
    visible = [cards[name] for name in P["arms"][arm]]
    fresh = [cards["current"]]
    lines = []
    for label, choice in choices.items():
        if choice is not None:
            field, value = next(iter(choice.items()))
            lines.append(f"{label}: {field} = {value}.")
    prompt = (f"Edit only {task['target']} using rule {revision}. Choose one.\n" +
              "\n".join(lines) + "\nWait: ask for the rule.\n" + render(visible) + "\nChoice: ")
    clocks, review = [], []
    engine = engine_type(native, tokens)
    state = Model(interpreter=EngineInterpreter(engine), echo=False, sampling_params=SamplingParams(temperature=0))
    state = generate(state, prompt, "first")
    first = state["first"]
    assert str(state) == prompt + first
    first_result = judge(first, visible)
    retry, repair_prompt, final = None, None, first_result
    if first_result["status"] != "accepted":
        repair_prompt = "\n" + P["retry_diagnostic"] + render(fresh) + "\nChoice: "
        state = generate(state, repair_prompt, "repair")
        retry = state["repair"]
        assert str(state) == prompt + first + repair_prompt + retry
        final = judge(retry, fresh)
    usage = state._get_usage()
    return {"id": task["id"], "revision":revision, "arm":arm, "prompt":prompt,
            "visible":visible, "choices":choices, "first":first, "first_result":first_result,
            "repair_prompt":repair_prompt, "repair_visible":fresh if repair_prompt else None,
            "repair":retry, "final_result":final, "tokens":engine.tokens, "calls":engine.trace,
            "guidance_input_steps":usage.input_tokens, "guidance_output_steps":usage.output_tokens}, {
                "native_forward_ns":engine.forward_ns, "model":clocks, "review":review}


def recording(base):
    class Recorder(base):
        def __init__(self, native, tokenizer):
            super().__init__(native, tokenizer)
            self.tokens = []

        def get_next_token_with_top_k(self, *args, **kwargs):
            selected = super().get_next_token_with_top_k(*args, **kwargs)
            mask = kwargs.get("mask") if "mask" in kwargs else args[3] if len(args) > 3 else None
            assert mask is None or mask[selected.token_id]
            self.tokens.append({"stage": self.segment, "id":selected.token_id, "masked":mask is not None})
            return selected
    return Recorder


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--timing", type=Path, required=True)
    parser.add_argument("--seed", type=int, choices=P["seeds"], required=True)
    args = parser.parse_args()
    assert os.environ["PYTHONHASHSEED"] == str(args.seed)
    for asset, digest in P["assets"].items():
        with (args.assets / asset).open("rb") as stream:
            assert file_digest(stream, "sha256").hexdigest() == digest
    assert P["packages"] == {name:version(name) for name in P["packages"]}
    records = []
    clocks = []
    with tempfile.TemporaryDirectory(prefix="rt14-live-context-") as temp:
        directory = Path(temp)
        runtime = directory / RUNTIME
        runtime.parent.mkdir(parents=True)
        runtime.write_bytes(pinned(RUNTIME))
        runtime.with_name("protocol.json").write_bytes(pinned(RUNTIME.replace("run.py", "protocol.json")))
        guide = runpy.run_path(str(runtime))
        guide["LocalModel"].__init__.__globals__.update({"pinned":pinned, "BRIDGE":BRIDGE})
        native = guide["LocalModel"](directory, args.assets.resolve())
        raw_tokenizer = TokenizerWrappable(eos_token_id=2, bos_token_id=1, tokens=native.pieces,
                                           special_token_ids=[0, 1, 2], encode_callable=native.encode).as_ll_tokenizer()
        tokenizer = guide["NativeTokenizer"](native, raw_tokenizer)
        recorder = recording(guide["GuidanceEngine"])
        try:
            for ix, task in enumerate(DATA["tasks"]):
                for revision in (1, 2):
                    offset = (2 * ix + revision - 1) % len(ARMS)
                    order = ARMS[offset:] + ARMS[:offset]
                    if args.seed == P["seeds"][1]:
                        order = order[::-1]
                    for arm in order:
                        workspace = directory / f"{task['id']}-{revision}-{arm}"
                        workspace.mkdir()
                        row, timing = trial(native, tokenizer, recorder, task, revision, arm, workspace)
                        assert max(len(call["token_ids"]) for call in row["calls"]) <= P["max_native_prefix"]
                        records.append(row)
                        clocks.append({"id":task["id"], "revision":revision, "arm":arm, **timing})
        finally:
            native.api.research_close()
    args.timing.write_text(json.dumps({"clock_host":platform.release(), "affinity":sorted(os.sched_getaffinity(0)),
                                       "seed":args.seed, "rows":clocks}, sort_keys=True, indent=2) + "\n")
    return {"experiment":P["id"], "model":P["assets"]["stories15M.bin"], "packages":P["packages"],
            "rows":sorted(records, key=lambda row:(row["id"], row["revision"], row["arm"]))}


if __name__ == "__main__":
    print(json.dumps(main(), sort_keys=True, indent=2))

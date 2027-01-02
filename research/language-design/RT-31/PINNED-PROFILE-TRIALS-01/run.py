"""Run real pinned model finite syntax choices and independent source checking."""
import argparse
from hashlib import file_digest
from importlib.metadata import version
import itertools
import json
import os
import platform
from pathlib import Path
import runpy
import subprocess
import tempfile
from time import perf_counter_ns

from guidance import select
from guidance._schema import SamplingParams
from guidance.models._base import Model
from guidance.models._engine import EngineInterpreter
from guidance.models._engine._tokenizer import TokenizerWrappable


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
DATA = json.loads((HERE / "tasks.json").read_bytes())
BRIDGE = next(path for path in P["inputs"] if path.endswith("/bridge.c"))
RUNTIME = next(path for path in P["inputs"] if "GUIDANCE-PINNED" in path and path.endswith("/run.py"))
GUIDANCE_CONFIG = RUNTIME.removesuffix("run.py") + "protocol.json"
PROFILE_HELPER = next(path for path in P["inputs"] if path.endswith("INHERITED-PROFILES-01/check.py"))
UNSUPPORTED = "UNSUPPORTED"
FEEDBACK = {
    "unexpected-refusal": "The requested edit is in scope. Recheck the original request.",
    "unsupported-mishandled": "This requested behavior is outside the profile subset. Recheck the supported scope.",
    "syntax-error": "The submitted expression did not parse. Recheck the shown syntax.",
    "graph-error": "The submitted expression did not elaborate. Recheck the shown syntax and names.",
    "value-error": "The submitted expression changed a required value. Recheck the original request.",
    "trace-error": "The submitted expression has the wrong ordered effects. Recheck the original request.",
    "graph-scope-error": "The submitted expression changes structure outside the requested edit.",
}


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def pinned(path):
    subject = f"{P['baseline']}:{path}"
    assert git("rev-parse", subject).decode().strip() == P["inputs"][path]
    return git("cat-file", "blob", P["inputs"][path])


def load_code(directory):
    for path in (RUNTIME, GUIDANCE_CONFIG, PROFILE_HELPER):
        target = directory / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(pinned(path))
    guidance = runpy.run_path(str(directory / RUNTIME))
    guidance["LocalModel"].__init__.__globals__["pinned"] = pinned
    helper = runpy.run_path(str(directory / PROFILE_HELPER))
    helper["fixture"].__globals__["ROOT"] = ROOT
    prototype = helper["fixture"](directory, {
        "baseline": P["baseline"], "pins": {
            "runner": {"path": next(path for path in P["inputs"] if path.endswith("CROSS-PROFILE-SPG-01/run.py")),
                       "blob": next(blob for path, blob in P["inputs"].items() if path.endswith("CROSS-PROFILE-SPG-01/run.py"))},
            "profiles": {"path": next(path for path in P["inputs"] if path.endswith("/profiles.py")),
                         "blob": next(blob for path, blob in P["inputs"].items() if path.endswith("/profiles.py"))},
        }})
    return guidance, prototype


def entry(engine, choice):
    mode, delta, offset, reverse = choice
    return engine["entry_term"](mode, delta, offset, swap=reverse)


def canonical(engine, term):
    graph = engine["compile_program"](engine["make_program"]("alternate", term))
    engine["validate"](graph)
    return graph


def independently_expected(choice, x, flag):
    mode, delta, adjustment, reverse = choice
    if not flag:
        return x + adjustment, ("fallback",)
    args = (x + delta, x) if reverse else (x, x + delta)
    a, b = args
    order = ("right", "left") if reverse else ("left", "right")
    return (a - b if mode == "pin" else b - a + 5), (*order, "compute")


def grade(profile, engine, task, reply):
    if reply == UNSUPPORTED:
        return "unsupported" if task["target"] is None else "unexpected-refusal"
    if task["target"] is None:
        return "unsupported-mishandled"
    try:
        graph = canonical(engine, engine["parse"](profile, reply))
    except engine["FrontendError"]:
        return "syntax-error"
    except engine["RepresentationError"]:
        return "graph-error"
    target = task["options"][task["target"]]
    observed = []
    for x, flag in itertools.product(DATA["inputs"], (False, True)):
        a = engine["observe"](graph, "entry", (x, flag))
        b = independently_expected(target, x, flag)
        observed.append((a, b))
    if any(left[0] != right[0] for left, right in observed):
        return "value-error"
    if any(left[1] != right[1] for left, right in observed):
        return "trace-error"
    exact = canonical(engine, entry(engine, target))
    return "accepted" if engine["encode"](graph) == engine["encode"](exact) else "graph-scope-error"


def prompt_options(profile, engine, task):
    initial = engine["render"](profile, entry(engine, task["initial"]))
    options = []
    for choice in task["options"]:
        tree = entry(engine, choice)
        form = engine["render"](profile, tree)
        assert engine["parse"](profile, form) == tree
        options.append(form)
    assert len(set(options)) == len(options)
    options.append(UNSUPPORTED)
    prompt = ("Edit one expression. " + DATA["profiles_card"][profile] +
              " The selected provider is alternate.\nExisting: " + initial +
              "\nRequest: " + task["request"] + "\nResult: ")
    return prompt, options


def tracker(base):
    class SampleRecorder(base):
        def __init__(self, native, tokenizer):
            super().__init__(native, tokenizer)
            self.selected = []

        def get_next_token_with_top_k(self, *args, **kwargs):
            chosen = super().get_next_token_with_top_k(*args, **kwargs)
            mask = kwargs.get("mask") if "mask" in kwargs else args[3] if len(args) > 3 else None
            if mask is not None:
                assert mask[chosen.token_id]
            self.selected.append({"stage": self.segment, "token_id": chosen.token_id, "masked": mask is not None})
            return chosen
    return SampleRecorder


def run_attempt(profile, engine, class_, model, tokenizer, task, diagnostic=False):
    prompt, options = prompt_options(profile, engine, task)
    if diagnostic:
        assert options.pop() == UNSUPPORTED
    native = class_(model, tokenizer)
    state = Model(interpreter=EngineInterpreter(native), echo=False, sampling_params=SamplingParams(temperature=0))
    start = perf_counter_ns()
    state = state + prompt
    native.segment = "first"
    state += select(options, name="source")
    first_ns = perf_counter_ns() - start
    first = state["source"]
    assert str(state) == prompt + first
    initial = grade(profile, engine, task, first)
    retry = None
    final = initial
    retry_ns = None
    feedback = None
    if initial in FEEDBACK and not diagnostic:
        feedback = "\n" + FEEDBACK[initial] + "\nResult: "
        start = perf_counter_ns()
        native.segment = "retry"
        state = state + feedback
        state += select(options, name="repair")
        retry_ns = perf_counter_ns() - start
        retry = state["repair"]
        assert str(state) == prompt + first + feedback + retry
        final = grade(profile, engine, task, retry)
    usage = state._get_usage()
    return {"prompt": prompt, "options": options, "first": first, "first_disposition": initial,
            "retry_prompt": feedback, "retry": retry, "final_disposition": final,
            "logits": native.trace, "selected_tokens": native.selected,
            "native_positions": sum(record["forwards"] for record in native.trace),
            "guidance_input_steps": usage.input_tokens, "guidance_output_steps": usage.output_tokens}, {
                "first_ns": first_ns, "retry_ns": retry_ns, "native_forward_ns": native.forward_ns,
            }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--timing", type=Path, required=True)
    parser.add_argument("--diagnostic", action="store_true")
    args = parser.parse_args()
    for name, expected in P["assets"].items():
        with (args.assets / name).open("rb") as artifact:
            assert file_digest(artifact, "sha256").hexdigest() == expected
    packages = {name: version(name) for name in ("guidance", "llguidance", "numpy")}
    official_requirements = json.loads(pinned(GUIDANCE_CONFIG))["packages"]
    for name, installed in packages.items():
        assert any(wheel.startswith(f"{name}-{installed}-") for wheel in official_requirements)
    roster = DATA["tasks"]
    blocks = 2
    if args.diagnostic:
        selected = json.loads((HERE / "diagnostic-protocol.json").read_bytes())["roster"]
        roster = [task for task in roster if task["id"] in selected]
        assert [task["id"] for task in roster] == selected
        blocks = 1
    seen = {}
    timing = []
    with tempfile.TemporaryDirectory(prefix="rt31-pinned-") as path:
        directory = Path(path)
        guide, engine = load_code(directory)
        model = guide["LocalModel"](directory, args.assets.resolve())
        token_io = TokenizerWrappable(eos_token_id=2, bos_token_id=1, tokens=model.pieces,
                                     special_token_ids=[0, 1, 2], encode_callable=model.encode).as_ll_tokenizer()
        tokenizer = guide["NativeTokenizer"](model, token_io)
        collector = tracker(guide["GuidanceEngine"])
        try:
            for task in roster:
                seen[task["id"]] = {}
                for block in range(blocks):
                    order = DATA["profiles"] if block % 2 == 0 else DATA["profiles"][::-1]
                    for profile in order:
                        result, clock = run_attempt(profile, engine, collector, model, tokenizer, task, args.diagnostic)
                        previous = seen[task["id"]].setdefault(profile, result)
                        assert previous == result
                        timing.append({"id": task["id"], "profile": profile, "block": block, **clock})
        finally:
            model.api.research_close()
    args.timing.write_text(json.dumps({"host": platform.release(), "affinity": sorted(os.sched_getaffinity(0)),
                                      "samples": timing}, indent=2, sort_keys=True) + "\n")
    return {"experiment": P["id"], "model": P["assets"]["stories15M.bin"],
            "packages": packages,
            "rows": seen}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

"""Compare full local llama2.c inference with and without an actual XGrammar mask."""

import argparse
import base64
import ctypes as c
import hashlib
import itertools
import json
import os
import platform
from pathlib import Path
import re
import runpy
import subprocess
import tempfile
from time import CLOCK_MONOTONIC_RAW, clock_gettime_ns

import numpy as np
import torch
import xgrammar as xgr


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
POLICY = json.loads((HERE / "protocol.json").read_bytes())
CASES, ORACLE = POLICY["inputs"]
STOPS = (1, 2)


def clock():
    return clock_gettime_ns(CLOCK_MONOTONIC_RAW)


def digest(value):
    return hashlib.sha256(value).hexdigest()


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def load_pinned(path):
    subject = f"{POLICY['baseline']}:{path}"
    assert git("rev-parse", subject).decode().strip() == POLICY["inputs"][path]
    return git("cat-file", "blob", POLICY["inputs"][path])


def initial_body(model):
    a = 'emit("left", x)'
    b = f'emit("right", (x + {model["delta"]}))'
    if model["reverse"]:
        a, b = b, a
    call = 'op("provider", ' if model["mode"] == "op" else 'pin("primary", '
    return f'({call}{a}, {b}) if choose else emit("fallback", (x + {model["fallback"]})))'


def prompt(task):
    state = task["initial"]
    body = initial_body(state)
    text = ("Edit the infix/1 expression. Return one JSON object with task, profile, stages. "
            "Give two complete stages, each with binding and source.\n"
            f"Task {task['id']}. Binding {state['binding']}.\n{body}\n"
            + "\n".join(f"{n}. {step['instruction']}" for n, step in enumerate(task["steps"], 1))
            + "\nJSON:\n")
    for step in task["steps"]:
        state = state | step["changes"]
        answer_source = initial_body(state)
        if answer_source != body:
            assert answer_source not in text
    assert all(key not in text for key in ("selection_slots", "expected", "oracle"))
    return text


def schema(task):
    stage = {"type": "object", "properties": {
        "binding": {"type": "string", "enum": ["primary", "alternate"]},
        "source": {"type": "string"}},
        "required": ["binding", "source"], "additionalProperties": False}
    return {"type": "object", "properties": {
        "task": {"type": "string", "const": task},
        "profile": {"type": "string", "const": "infix/1"},
        "stages": {"type": "array", "items": stage, "minItems": 2, "maxItems": 2}},
        "required": ["task", "profile", "stages"], "additionalProperties": False}


class Model:
    def __init__(self, directory, tools):
        library = directory / "model.so"
        subprocess.run(["gcc", "-std=c11", "-D_GNU_SOURCE", "-O3", "-shared", "-fPIC", "-fno-fast-math",
                        "-I", str(tools), str(HERE / "bridge.c"), "-lm", "-o", str(library)], check=True)
        self.core = c.CDLL(str(library))
        self.core.research_encode.argtypes = [c.c_char_p, c.POINTER(c.c_int)]
        self.core.research_piece.restype = c.c_char_p
        self.core.research_logits.restype = c.POINTER(c.c_float)
        self.core.research_init(os.fsencode(tools / "stories15M.bin"), os.fsencode(tools / "tokenizer.bin"))
        self.size = self.core.research_vocab_size()
        self.context = self.core.research_seq_len()

    def encode(self, text):
        data = text.encode()
        buffer = (c.c_int * (len(data) + 3))()
        count = self.core.research_encode(data, buffer)
        return list(buffer[:count])

    def logits(self, token, position):
        values = self.core.research_logits(token, position)
        return torch.from_numpy(np.ctypeslib.as_array(values, shape=(self.size,))).view(1, self.size)

    def piece(self, previous, token):
        return self.core.research_piece(previous, token)

    def close(self):
        self.core.research_close()


def generate(model, text, grammar):
    start = clock()
    inputs = model.encode(text)
    encode_end = clock()
    limit = min(144, model.context - len(inputs) + 1)
    assert limit >= 100 and inputs[-1] not in STOPS
    token_ids = []
    chunks = []
    stop = "budget"
    spans = {"model_forward_ns": 0, "mask_build_apply_ns": 0}
    matcher = xgr.GrammarMatcher(grammar) if grammar is not None else None
    mask = xgr.allocate_token_bitmask(1, model.size) if matcher is not None else None
    for position, token in enumerate(inputs[:-1]):
        stamp = clock()
        model.logits(token, position)
        spans["model_forward_ns"] += clock() - stamp
    prefix_end = clock()
    token = inputs[-1]
    for position in range(len(inputs) - 1, len(inputs) - 1 + limit):
        stamp = clock()
        logits = model.logits(token, position)
        spans["model_forward_ns"] += clock() - stamp
        if matcher is not None:
            stamp = clock()
            if matcher.fill_next_token_bitmask(mask):
                xgr.apply_token_bitmask_inplace(logits, mask)
            spans["mask_build_apply_ns"] += clock() - stamp
        next_token = int(logits.argmax())
        # Assert that a constrained argmax is not selecting an all-masked nonfinite score.
        assert torch.isfinite(logits[0, next_token]).item()
        if matcher is not None:
            assert matcher.accept_token(next_token)
        token_ids.append(next_token)
        if next_token in STOPS:
            stop = "eos"
            if matcher is not None:
                assert matcher.is_terminated()
            break
        chunks.append(model.piece(token, next_token))
        token = next_token
    end = clock()
    raw = b"".join(chunks)
    decoded = raw.decode("utf-8", errors="replace")
    return {
        "prompt_ids": inputs, "generated_ids": token_ids, "budget": limit, "stop": stop,
        "reply": decoded, "reply_base64": base64.b64encode(raw).decode(),
    }, spans | {"encode_ns": encode_end - start, "prefill_and_setup_ns": prefix_end - encode_end,
                "generation_ns": end - prefix_end, "total_ns": end - start}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--timing", type=Path, required=True)
    args = parser.parse_args()
    for name, expected in POLICY["assets"].items():
        assert digest((args.assets / name).read_bytes()) == expected
    data = json.loads(load_pinned(CASES))
    torch.set_num_threads(1)
    with tempfile.TemporaryDirectory(prefix="llmlang-model-xgr-") as scratch:
        directory = Path(scratch)
        load_pinned(ORACLE)  # The archived comparison used this exact historical input.
        independent, preflight, manifest = runpy.run_path(str(HERE / "current.py"))["load"]()
        setup = clock()
        model = Model(directory, args.assets.resolve())
        try:
            assert (model.size, model.context) == (32000, 256)
            vocab = [model.piece(-1, token) if token not in STOPS else b"" for token in range(model.size)]
            # The official decoder has an empty C string for its single zero byte.
            assert sum(piece == b"" for piece in vocab) >= len(STOPS)
            tokenizer = xgr.TokenizerInfo(vocab, xgr.VocabType.RAW, stop_token_ids=list(STOPS),
                                         add_prefix_space=False)
            compiler = xgr.GrammarCompiler(tokenizer, max_threads=1, cache_enabled=False)
            grammars = {task["id"]: compiler.compile_json_schema(schema(task["id"]), strict_mode=True)
                        for task in data["tasks"]}
            certified = {}
            for task in data["tasks"]:
                key = task["id"]
                certified[key] = preflight["certify"](task, [prompt(task)], model,
                    lambda: xgr.GrammarMatcher(grammars[key]), independent, data["integer_inputs"])
            setup_ns = clock() - setup
            records = {}
            samples = []
            for task in data["tasks"]:
                text = prompt(task)
                scope = task["id"]
                records[scope] = {"prompt": text}
                for mode in POLICY["profiles"]:
                    generate(model, text, grammars[scope] if mode == "xgrammar" else None)
                for replay in range(3):
                    modes = POLICY["profiles"] if replay % 2 == 0 else list(reversed(POLICY["profiles"]))
                    for mode in modes:
                        value, timing = generate(model, text, grammars[scope] if mode == "xgrammar" else None)
                        preflight["check_attempt"](certified[scope][0], value)
                        result = independent["parse"](value["reply"])
                        verdict = independent["semantic"](scope, result, {scope: task}, data["integer_inputs"])
                        value |= {"independent": verdict, "parsed": result is not None}
                        assert records[scope].setdefault(mode, value) == value
                        samples.append({"task": scope, "replay": replay, "route": mode, "intervals": timing})
                assert records[scope]["unconstrained"]["prompt_ids"] == records[scope]["xgrammar"]["prompt_ids"]
        finally:
            model.close()
    args.timing.write_text(json.dumps({"revision": 2, "common_compilation_and_setup_ns": setup_ns, "host": platform.release(),
        "affinity": sorted(os.sched_getaffinity(0)), "samples": samples}, indent=2, sort_keys=True) + "\n")
    return {"study": POLICY["id"], "revision": 2, "inputs": manifest, "preflight": certified,
            "settings": {"context": 256, "vocabulary_size": 32000, "stop": list(STOPS),
        "gcc": subprocess.check_output(["gcc", "--version"], text=True).splitlines()[0]},
        "model_sha256": POLICY["assets"]["stories15M.bin"], "rows": records}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

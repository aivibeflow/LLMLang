"""Compare actual Guidance grammar paths using pinned local llama2.c logits."""
import argparse
import ctypes as c
from hashlib import file_digest, sha256
from importlib.metadata import version
import json
import os
import platform
from pathlib import Path
import re
import subprocess
import tempfile
from time import perf_counter_ns

import numpy as np

from guidance import gen, select
from guidance._schema import SamplingParams
from guidance.models._base import Model
from guidance.models._engine import Engine, EngineInterpreter, Tokenizer
from guidance.models._engine._tokenizer import TokenizerWrappable


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
BRIDGE, TASKS = P["inputs"]
ROUTES = ("whole", "staged")


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def pinned(path):
    ref = f"{P['baseline']}:{path}"
    assert git("rev-parse", ref).decode().strip() == P["inputs"][path]
    return git("cat-file", "blob", P["inputs"][path])


class LocalModel:
    def __init__(self, directory, assets):
        src = directory / "bridge.c"
        src.write_bytes(pinned(BRIDGE))
        shared_object = directory / "model.so"
        subprocess.run(["gcc", "-std=c11", "-D_GNU_SOURCE", "-O3", "-shared", "-fPIC", "-fno-fast-math",
                        "-I", str(assets), str(src), "-lm", "-o", str(shared_object)], check=True)
        self.api = c.CDLL(str(shared_object))
        self.api.research_encode.argtypes = [c.c_char_p, c.POINTER(c.c_int)]
        self.api.research_piece.restype = c.c_char_p
        self.api.research_logits.restype = c.POINTER(c.c_float)
        self.api.research_init(os.fsencode(assets / "stories15M.bin"), os.fsencode(assets / "tokenizer.bin"))
        self.size = self.api.research_vocab_size()
        self.context = self.api.research_seq_len()
        assert (self.size, self.context) == (32000, 256)
        self.pieces = [self.api.research_piece(-1, i) for i in range(self.size)]
        assert self.pieces[3] == b""
        self.pieces[3] = b"\x00"
        self.single = {p[0]: i for i, p in enumerate(self.pieces) if len(p) == 1}
        assert set(self.single) == set(range(256))

    def encode(self, data):
        if not data:
            return []
        if b"\x00" in data:
            return [self.single[byte] for byte in data]
        out = (c.c_int * (len(data) + 3))()
        count = self.api.research_encode(data, out)
        assert out[0] == 1 and count > 1
        # A continuation starts with the caller's actual bytes. Remove
        # the standalone SentencePiece dummy byte before handing over IDs.
        first = self.pieces[out[1]]
        if not first.startswith(b" "):
            raise ValueError("native tokenizer did not supply its leading dummy space")
        ids = [self.single[byte] for byte in first[1:]] + list(out[2:count])
        assert b"".join(self.pieces[i] for i in ids) == data
        return ids

    def forward(self, token, position):
        assert 0 <= token < self.size and 0 <= position < self.context
        ptr = self.api.research_logits(token, position)
        return np.ctypeslib.as_array(ptr, shape=(self.size,)).copy()


class NativeTokenizer(Tokenizer):
    def __init__(self, native, ll_tokenizer):
        super().__init__(ll_tokenizer, None, bos_token_id=1)
        self.native = native

    def recode(self, tokens):
        tokens = list(tokens)
        bos = [1] if tokens and tokens[0] == 1 else []
        data = b"".join(self.native.pieces[token] for token in tokens[len(bos):])
        return bos + self.native.encode(data)


class GuidanceEngine(Engine):
    def __init__(self, native, tokenizer):
        super().__init__(tokenizer, enable_monitoring=False)
        self.native = native
        self.cached = []
        self.final_logits = None
        self.trace = []
        self.forward_ns = 0
        self.segment = "initial"

    def get_logits(self, token_ids, include_all_uncached_tokens=False):
        wanted = list(token_ids)
        assert wanted and wanted[0] == 1 and not include_all_uncached_tokens, (wanted[:5], include_all_uncached_tokens)
        common = 0
        for previous, current in zip(self.cached, wanted):
            if previous != current:
                break
            common += 1
        start = common
        if wanted != self.cached:
            start = min(common, len(wanted) - 1)
            stamp = perf_counter_ns()
            for position in range(start, len(wanted)):
                self.final_logits = self.native.forward(wanted[position], position)
            self.forward_ns += perf_counter_ns() - stamp
            self.cached = wanted
        self.trace.append({"segment": self.segment, "token_ids": wanted,
                           "cached_positions": start, "forwards": len(wanted) - start})
        return {"logits": self.final_logits.reshape(1, -1).copy(), "n_tokens": len(wanted), "n_cached": start}


def template(task, catalog, revisions):
    shapes = ", ".join(f"{name} uses {item['key']} = {' or '.join(item['values'])}" for name, item in catalog.items())
    return (f"Make a catalog edit. {task['request']} Current revision: {task['current']}. "
            f"{shapes}. Revision choices: {' or '.join(revisions)}. "
            "Answer operation|key|value|revision. Edit: ")


def independent(reply, task, catalog, revisions):
    fields = reply.split("|")
    if len(fields) != 4:
        return "malformed", False
    operation, key, value, revision = fields
    if operation not in catalog or key != catalog[operation]["key"] or value not in catalog[operation]["values"]:
        return "inconsistent-dependent-fields", True
    if revision not in revisions or revision != task["current"]:
        return "wrong-revision", False
    if fields != task["expected"]:
        return "wrong-edit", False
    return "accepted", False


def attempt(native, tokenizer, route, prompt, catalog, revisions):
    engine = GuidanceEngine(native, tokenizer)
    state = Model(interpreter=EngineInterpreter(engine), echo=False, sampling_params=SamplingParams(temperature=0))
    segments = []
    def guided(model, name, grammar):
        engine.segment = name
        segments.append(name)
        return model + grammar
    start = perf_counter_ns()
    state = state + prompt
    assert str(state) == prompt
    if route == "whole":
        alternatives = "|".join(re.escape(operation + "|" + item["key"] + "|") + "("
                                + "|".join(map(re.escape, item["values"])) + ")"
                                for operation, item in catalog.items())
        revision = "|".join(map(re.escape, revisions))
        state = guided(state, "edit", gen(name="edit", regex=f"({alternatives})\\|({revision})", max_tokens=32))
        reply = state["edit"]
    else:
        state = guided(state, "operation", select(list(catalog), name="operation"))
        operation = state["operation"]
        item = catalog[operation]
        state = state + f"|{item['key']}|"
        state = guided(state, "value", select(item["values"], name="value"))
        state = state + "|"
        state = guided(state, "revision", select(revisions, name="revision"))
        assert state._interpreter.engine is engine
        reply = "|".join((operation, item["key"], state["value"], state["revision"]))
    elapsed = perf_counter_ns() - start
    assert str(state) == prompt + reply
    return {"reply": reply, "segments": segments, "logits": engine.trace,
            "forward_positions": sum(row["forwards"] for row in engine.trace),
            "guidance_usage_counts": state._get_usage().model_dump(include={"input_tokens", "cached_input_tokens", "forward_passes", "ff_tokens", "round_trips", "output_tokens"})}, {
                "whole_decode_ns": elapsed, "native_forward_ns": engine.forward_ns}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--wheels", type=Path, required=True)
    parser.add_argument("--timing", type=Path, required=True)
    args = parser.parse_args()
    for name, expected in P["assets"].items():
        with (args.assets / name).open("rb") as source:
            assert file_digest(source, "sha256").hexdigest() == expected
    for name, expected in P["packages"].items():
        with (args.wheels / name).open("rb") as source:
            assert file_digest(source, "sha256").hexdigest() == expected
    tasks = json.loads(pinned(TASKS))
    catalog = tasks["catalog"]
    revisions = sorted({task["current"] for task in tasks["cases"]})
    records = {}
    times = []
    with tempfile.TemporaryDirectory(prefix="guidance-pinned-") as scratch:
        setup = perf_counter_ns()
        native = LocalModel(Path(scratch), args.assets.resolve())
        tokenizer = TokenizerWrappable(eos_token_id=2, bos_token_id=1, tokens=native.pieces,
                                        special_token_ids=[0, 1, 2], encode_callable=native.encode).as_ll_tokenizer()
        guidance_tokenizer = NativeTokenizer(native, tokenizer)
        setup_ns = perf_counter_ns() - setup
        try:
            for task in tasks["cases"]:
                prompt = template(task, catalog, revisions)
                assert "expected" not in prompt
                key = task["case"]
                records[key] = {"prompt": prompt}
                for route in ROUTES:
                    attempt(native, guidance_tokenizer, route, prompt, catalog, revisions)
                for block in range(3):
                    order = ROUTES if block % 2 == 0 else ROUTES[::-1]
                    for route in order:
                        value, timing = attempt(native, guidance_tokenizer, route, prompt, catalog, revisions)
                        gate, inconsistent = independent(value["reply"], task, catalog, revisions)
                        value |= {"independent": gate, "inconsistent": inconsistent}
                        assert records[key].setdefault(route, value) == value
                        times.append({"case": key, "block": block, "route": route, **timing})
        finally:
            native.api.research_close()
    args.timing.write_text(json.dumps({"clock": "perf_counter_ns", "host": platform.release(),
        "affinity": sorted(os.sched_getaffinity(0)), "common_setup_ns": setup_ns, "samples": times},
        sort_keys=True, indent=2) + "\n")
    return {"experiment": P["id"], "model_sha256": P["assets"]["stories15M.bin"],
            "packages": {name: version(name) for name in ("guidance", "llguidance", "numpy")},
            "compiler": subprocess.check_output(["gcc", "--version"], text=True).splitlines()[0], "rows": records}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

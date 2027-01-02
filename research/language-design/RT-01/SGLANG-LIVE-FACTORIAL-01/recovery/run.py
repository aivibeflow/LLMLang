"""Measure the actual pinned SGLang frontend against serial CPU model inference."""
import argparse
from contextlib import contextmanager
from hashlib import file_digest, sha256
from http.server import BaseHTTPRequestHandler, HTTPServer
from itertools import product
import json
import math
from pathlib import Path
from threading import Thread
from time import perf_counter_ns

import llama_cpp as lc
import sglang as sgl
import oracle

HERE = Path(__file__).resolve().parent
P = oracle.ROSTER
CAP = 72
CTX = 1024
ARMS = list(product(("independent", "fork"), ("free", "schema")))
CUES = P["slots"]
FINAL = "<|im_end|>\n<|im_start|>assistant\n"
PROP = {"binding": {"enum": ["A", "P"]}, "call": {"enum": ["A", "P", "selected"]},
        "order": {"enum": ["LR", "RL"]}, "delta": {"type": "integer"}}
SCHEMA = json.dumps({"type": "object", "properties": {"task": {"type": "string"},
    "stages": {"type": "array", "items": {"type": "object", "properties": PROP,
        "required": list(PROP), "additionalProperties": False}, "minItems": 2, "maxItems": 2}},
    "required": ["task", "stages"], "additionalProperties": False}, separators=(",", ":"))


def prefix(case):
    state = json.dumps(dict(zip(P["shape"], case["initial"], strict=True)), separators=(",", ":"))
    return ('<|im_start|>system\nYou edit structured records. Follow the exact requested changes. Answer with JSON only.\n'
            '<|im_end|>\n<|im_start|>user\n'
            f'Task ID: {case["id"]}. Initial snapshot: {state}.\n'
            'Return an object with "task" equal to the Task ID and "stages" an array of exactly two objects. '
            'Each stage has complete fields binding, call, order and delta, of the same types as the initial snapshot. '
            'Stage 2 starts from stage 1. Keep every field not explicitly changed.\n'
            f'Stage 1: {case["task"][0]}\nStage 2: {case["task"][1]}\n')


@sgl.function
def independent(s, text, tail, schema):
    s += text
    s += tail
    s += sgl.gen("final", max_tokens=CAP, temperature=0.0, json_schema=schema)


@sgl.function
def forked(s, text, tails, schema):
    s += text
    assert s.text() == text
    branches = s.fork(len(tails))
    for branch, tail in zip(branches, tails, strict=True):
        branch += tail
        branch += sgl.gen("final", max_tokens=CAP, temperature=0.0, json_schema=schema)
    branches.join()


def fit(model, vocab, grammar, case, text):
    subject = json.dumps(oracle.known(case), separators=(",", ":"))
    assert oracle.check(case, subject) == "accepted"
    prompt_ids = model.tokenize(text.encode(), add_bos=False, special=True)
    full_ids = model.tokenize((text + subject).encode(), add_bos=False, special=True)
    assert full_ids[:len(prompt_ids)] == prompt_ids, "answer crosses last prompt token"
    candidate = full_ids[len(prompt_ids):]
    assert model.detokenize(candidate, prev_tokens=prompt_ids).decode() == subject
    eos = model.token_eos()
    assert lc.llama_vocab_is_eog(vocab, eos)
    assert len(candidate) + 1 <= CAP and len(prompt_ids) + CAP <= CTX
    sampler = lc.llama_sampler_init_grammar(vocab, grammar._grammar.encode(), grammar._root.encode())
    assert sampler
    try:
        for token in [*candidate, eos]:
            arr = (lc.llama_token_data * 1)(lc.llama_token_data(token, 0., 0.))
            view = lc.llama_token_data_array(arr, 1, -1, False)
            lc.llama_sampler_apply(sampler, view)
            assert math.isfinite(arr[0].logit), ("native grammar refused known answer", token)
            lc.llama_sampler_accept(sampler, token)
    finally:
        lc.llama_sampler_free(sampler)
    return {"prompt_ids": prompt_ids, "candidate_ids": candidate, "eos": eos, "candidate": subject,
            "output_positions_with_termination": len(candidate) + 1}


@contextmanager
def endpoint(model, vocab, prepared_grammar, journal_path):
    active = {}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def send_json(self, obj):
            raw = json.dumps(obj, separators=(",", ":")).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def do_GET(self):
            assert self.path == "/get_model_info"
            self.send_json({"model_path": "Qwen/Qwen2.5-Coder-1.5B-Instruct"})

        def do_POST(self):
            assert self.path == "/generate"
            req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            text = req["text"]
            sampling = req["sampling_params"]
            active["requests"].append(req)
            if sampling["max_new_tokens"] == 0:
                self.send_json({"text": "", "meta_info": {}})
                return
            assert text in active["expected"] and text not in active["records"]
            assert sampling["max_new_tokens"] == CAP and sampling["temperature"] == 0.
            assert sampling.get("json_schema") == active["schema"]
            data = active["expected"][text]
            ids = model.tokenize(text.encode(), add_bos=False, special=True)
            assert ids == data["prompt_ids"]
            assert len(ids) + CAP <= CTX
            start = perf_counter_ns()
            model.reset()
            tokens = []
            stop = "length"
            generator = model.generate(ids, top_k=0, temp=0., reset=True,
                                       grammar=prepared_grammar if active["schema"] is not None else None)
            for token in generator:
                tokens.append(token)
                if lc.llama_vocab_is_eog(vocab, token):
                    stop = "eos"
                    break
                if len(tokens) == CAP:
                    break
            generator.close()
            elapsed = perf_counter_ns() - start
            kept = tokens[:-1] if stop == "eos" else tokens
            raw = model.detokenize(kept, prev_tokens=ids)
            answer = raw.decode("utf-8", errors="replace")
            active["records"][text] = {"prompt_sha256": sha256(text.encode()).hexdigest(),
                "prompt_tokens": len(ids), "generated_ids_including_eos": tokens,
                "budget": CAP, "reply": answer, "reply_hex": raw.hex(), "stop": stop,
                "decode_ns": elapsed}
            with journal_path.open("a", encoding="utf-8") as journal:
                journal.write(json.dumps({"case": active["case"], "arm": active["arm"], "request": req,
                                           "row": active["records"][text]}, separators=(",", ":")) + "\n")
                journal.flush()
            self.send_json({"text": answer, "meta_info": {"completion_tokens": len(tokens)}})

    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield sgl.RuntimeEndpoint(f"http://127.0.0.1:{server.server_port}"), active
        finally:
            server.shutdown()
            thread.join()


def measure(active, backend, roster, certified, seed, development):
    records = {}
    for index, case in enumerate(roster):
        case_id = case["id"]
        outcomes = {}
        text = prefix(case)
        tails = [cue + "\n" + FINAL for cue in CUES]
        prompts = [text + tail for tail in tails]
        arms = [("independent", "schema"), ("fork", "schema")] if development else ARMS[index:] + ARMS[:index]
        if seed == 91:
            arms = list(reversed(arms))
        for route, mode in arms:
            schema = SCHEMA if mode == "schema" else None
            active.update(requests=[], records={}, schema=schema, case=case_id, arm=f"{route}/{mode}",
                          expected=dict(zip(prompts, certified[case_id], strict=True)))
            start = perf_counter_ns()
            if route == "independent":
                replies = [independent.run(text=text, tail=t, schema=schema, backend=backend)["final"] for t in tails]
            else:
                replies = forked.run(text=text, tails=tails, schema=schema, backend=backend)["final"]
            after = perf_counter_ns()
            durations = [active["records"][p] for p in prompts]
            assert [r["reply"] for r in durations] == replies
            rows = [{**row, "verdict": oracle.check(case_id, row["reply"])} for row in durations]
            preloads = [r for r in active["requests"] if r["sampling_params"]["max_new_tokens"] == 0]
            actual = sorted([r for r in active["requests"] if r not in preloads],
                            key=lambda r: prompts.index(r["text"]))
            assert len(preloads) == int(route == "fork") and all(p["text"] == text for p in preloads)
            assert [r["text"] for r in actual] == prompts
            outcomes[f"{route}/{mode}"] = {"preload": preloads, "issued": actual, "rows": rows,
                                           "route_ns": after - start, "with_oracle_ns": perf_counter_ns() - start}
        records[case_id] = outcomes
    return records


def fingerprint(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--model", type=Path, required=True)
    ap.add_argument("--gate", type=Path)
    ap.add_argument("--journal", type=Path, required=True)
    ap.add_argument("--development", action="store_true")
    ap.add_argument("--seed", type=int, choices=[37, 91], default=37)
    args = ap.parse_args()
    manifest = json.loads((HERE / "environment.json").read_bytes())
    assert fingerprint(args.model) == manifest["model_sha256"]
    root = Path(sgl.__file__).parent
    assert all(fingerprint(root / path) == identity for path, identity in manifest["frontend"].items())
    assert lc.__version__ == "0.3.19"
    libs = Path(lc.__file__).parent / "lib"
    assert all(fingerprint(libs / name) == identity for name, identity in manifest["native_library"].items())
    if not args.development:
        gate = json.loads(args.gate.read_bytes())
        assert gate["development"] and gate["positive"]
    start = perf_counter_ns()
    model = lc.Llama(model_path=str(args.model), n_ctx=CTX, n_threads=4, n_batch=128, n_gpu_layers=0,
                     seed=args.seed, verbose=False)
    vocab = lc.llama_model_get_vocab(model._model.model)
    grammar = lc.LlamaGrammar.from_json_schema(SCHEMA, verbose=False)
    cases = [P["development"]] if args.development else P["heldout"]
    cues = CUES
    certified = {case["id"]: [fit(model, vocab, grammar, case["id"], prefix(case) + cue + "\n" + FINAL)
                              for cue in cues] for case in cases}
    controls = {case["id"]: oracle.controls(case["id"]) for case in cases}
    with endpoint(model, vocab, grammar, args.journal) as (backend, active):
        setup = perf_counter_ns() - start
        rows = measure(active, backend, cases, certified, args.seed, args.development)
    positive = args.development and all(all(r["verdict"] == "accepted" for r in arm["rows"])
                                         for arm in rows[cases[0]["id"]].values())
    print(json.dumps({"seed": args.seed, "development":args.development,
                      "positive": positive, "records": rows, "fit": certified,
                      "controls": controls, "setup_ns": setup}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

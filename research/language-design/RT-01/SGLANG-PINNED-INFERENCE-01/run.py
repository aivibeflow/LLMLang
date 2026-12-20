"""Run the real SGLang frontend against a local llama2.c inference endpoint."""

import argparse
from contextlib import contextmanager
from copy import deepcopy
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, HTTPServer
from itertools import product
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread
from time import CLOCK_MONOTONIC_RAW, clock_gettime_ns

import sglang as sgl

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
POLICY = json.loads((HERE / "protocol.json").read_bytes())
NAMES = ("independent", "fork")
MODES = ("free", "schema")
SLOTS = ("", "Object only.\n", "In order.\n")
FRONTEND = ("lang/api.py", "lang/interpreter.py", "lang/backend/runtime_endpoint.py", "lang/ir.py")


def clock():
    return clock_gettime_ns(CLOCK_MONOTONIC_RAW)


def digest(data):
    return sha256(data).hexdigest()


def pinned(path):
    expected = POLICY["inputs"][path]
    subject = f"{POLICY['baseline']}:{path}"
    assert subprocess.check_output(["git", "-C", ROOT, "rev-parse", subject], text=True).strip() == expected
    return subprocess.check_output(["git", "-C", ROOT, "cat-file", "blob", expected])


@sgl.function
def independent(s, prefix, slot, schema):
    s += prefix
    s += slot + "JSON:\n"
    s += sgl.gen("reply", max_tokens=144, temperature=0.0, json_schema=schema)


@sgl.function
def forked(s, prefix, schema):
    s += prefix
    assert s.text() == prefix
    branches = s.fork(len(SLOTS))
    for branch, slot in zip(branches, SLOTS, strict=True):
        branch += slot + "JSON:\n"
        branch += sgl.gen("reply", max_tokens=144, temperature=0.0, json_schema=schema)
    branches.join()


@contextmanager
def endpoint(model, infer):
    """Receive actual requests; a preload only records the request."""
    active = {"requests": [], "values": {}, "times": {}, "error": None}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def send_json(self, row, status=200):
            body = json.dumps(row).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            assert self.path == "/get_model_info"
            self.send_json({"model_path": "pinned-local-tinystories"})

        def do_POST(self):
            try:
                assert self.path == "/generate"
                payload = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                text = payload["text"]
                params = payload["sampling_params"]
                active["requests"].append({"text": text, "params": params})
                if params["max_new_tokens"] == 0:
                    self.send_json({"text": "", "meta_info": {}})
                    return
                assert text in active["prompts"] and text not in active["values"]
                assert params["max_new_tokens"] == 144 and params["temperature"] == 0.0
                assert params.get("json_schema") == active["schema"]
                value, timing = infer(model, text, active["grammar"])
                active["values"][text] = value
                active["times"][text] = timing
                self.send_json({"text": value["reply"], "meta_info": {"completion_tokens": len(value["generated_ids"])}})
            except Exception as error:
                active["error"] = repr(error)
                self.send_json({"error": active["error"]}, 500)

    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        worker = Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            yield sgl.RuntimeEndpoint(f"http://127.0.0.1:{server.server_port}"), active
        finally:
            server.shutdown()
            worker.join()


def oracle_controls(oracle, tasks, inputs):
    verdicts = {}
    for task, case in tasks.items():
        state = case["initial"].copy()
        row = {"task": task, "profile": "infix/1", "stages": []}
        for step in case["steps"]:
            state.update(step["changes"])
            row["stages"].append({"binding": state["binding"], "source": oracle["required_source"](state)})
        wrong_scope = deepcopy(row)
        wrong_scope["task"] = next(key for key in tasks if key != task)
        wrong_binding = deepcopy(row)
        wrong_binding["stages"][0]["binding"] = (
            "alternate" if row["stages"][0]["binding"] == "primary" else "primary"
        )
        wrong_order = deepcopy(row)
        source = wrong_order["stages"][0]["source"]
        wrong_order["stages"][0]["source"] = source.replace('"left"', '"TMP"').replace('"right"', '"left"').replace('"TMP"', '"right"')
        variants = {"known_good": row, "wrong_scope": wrong_scope, "wrong_binding": wrong_binding,
                    "wrong_order": wrong_order}
        observed = {name: oracle["semantic"](task, oracle["parse"](json.dumps(value)), tasks, inputs)
                    for name, value in variants.items()}
        assert observed["known_good"] == "accepted"
        assert observed["wrong_scope"] == "issued-scope-refused"
        assert observed["wrong_order"] == "ordered-effects-refused"
        assert observed["wrong_binding"] in {"value-refused", "edit-scope-refused"}
        verdicts[task] = observed
    return verdicts


def measure(backend, active, prompts_by_case, module, oracle, grammars, tasks, inputs, seed, preflight, controls):
    evidence, timings = {}, []
    configurations = list(product(NAMES, MODES))
    for index, (case, (prefix, prompts)) in enumerate(prompts_by_case.items()):
        schema = json.dumps(module["schema"](case))
        grammar = grammars[case]
        order = configurations[index:] + configurations[:index]
        if seed == 91:
            order.reverse()
        rows = {}
        for route, mode in order:
            issued_schema = schema if mode == "schema" else None
            active.update(requests=[], values={}, times={}, error=None, prompts=prompts,
                          schema=issued_schema, grammar=grammar if issued_schema else None)
            start = clock()
            if route == "independent":
                replies = [independent.run(prefix=prefix, slot=slot, schema=issued_schema, backend=backend)["reply"]
                           for slot in SLOTS]
            else:
                replies = forked.run(prefix=prefix, schema=issued_schema, backend=backend)["reply"]
            after_route = clock()
            assert active["error"] is None and len(replies) == len(prompts)
            values = [active["values"][text] for text in prompts]
            assert [value["reply"] for value in values] == replies
            for control, value in zip(controls[case], values, strict=True):
                preflight["check_attempt"](control, value)
            verdicts = [oracle["semantic"](case, oracle["parse"](text), tasks, inputs) for text in replies]
            end = clock()
            preloads = [row for row in active["requests"] if row["params"]["max_new_tokens"] == 0]
            requests = sorted((row for row in active["requests"] if row not in preloads),
                              key=lambda row: prompts.index(row["text"]))
            assert len(preloads) == int(route == "fork")
            assert all(row["text"] == prefix for row in preloads)
            assert [row["text"] for row in requests] == prompts
            arm = f"{route}/{mode}"
            rows[arm] = {"preloads": preloads, "requests": requests,
                         "attempts": [value | {"verdict": verdict} for value, verdict in zip(values, verdicts, strict=True)]}
            timings.append({"case": case, "arm": arm, "route_ns": after_route - start, "oracle_ns": end - after_route,
                            "total_ns": end - start, "attempts": [active["times"][text] for text in prompts]})
        for mode in MODES:
            for field in ("requests", "attempts"):
                assert rows[f"independent/{mode}"][field] == rows[f"fork/{mode}"][field]
        for route in NAMES:
            for free, constrained in zip(rows[f"{route}/free"]["attempts"], rows[f"{route}/schema"]["attempts"], strict=True):
                assert (free["prompt_ids"], free["budget"]) == (constrained["prompt_ids"], constrained["budget"])
        evidence[case] = rows
    return evidence, timings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--seed", choices=(37, 91), type=int, required=True)
    parser.add_argument("--timing", type=Path, required=True)
    args = parser.parse_args()
    files = list(POLICY["inputs"])
    # Retain the original input map. Only the revised oracle and decoder have
    # separate active identities. The fixture, bridge and decoder policy are frozen.
    for name in files:
        historical = pinned(name)
        if name not in files[1:3] and (ROOT / name).read_bytes() != historical:
            raise ValueError(f"changed experiment input: {name}")
    fixture = json.loads(pinned(files[0]))
    tasks = {task["id"]: task for task in fixture["tasks"]}
    inputs = fixture["integer_inputs"]
    oracle, preflight, manifest = runpy.run_path(str((ROOT / files[2]).with_name("current.py")))["load"]()
    controls = oracle_controls(oracle, tasks, inputs)
    module = runpy.run_path(str(ROOT / files[2]))
    for name, expected in module["POLICY"]["assets"].items():
        assert digest((args.assets / name).read_bytes()) == expected
    sgl_root = Path(sgl.__file__).parent
    frontend = {name: digest((sgl_root / name).read_bytes()) for name in FRONTEND}
    recorded = json.loads((HERE.parent / "SGLANG-FRONTEND-REPLAY-01" / "evidence.json").read_bytes())
    assert frontend == recorded["source_sha256"]
    xgr = module["xgr"]
    module["torch"].set_num_threads(1)
    start = clock()
    with TemporaryDirectory(prefix="llmlang-sglang-live-") as directory:
        model = module["Model"](Path(directory), args.assets.resolve())
        try:
            vocab = [model.piece(-1, index) if index not in module["STOPS"] else b"" for index in range(model.size)]
            tokenizer = xgr.TokenizerInfo(vocab, xgr.VocabType.RAW, stop_token_ids=list(module["STOPS"]), add_prefix_space=False)
            compiler = xgr.GrammarCompiler(tokenizer, max_threads=1, cache_enabled=False)
            prompts_by_case, certified, grammars = {}, {}, {}
            for key, task in tasks.items():
                # Shorten the common instruction without changing the three slots or edit requests.
                original = module["prompt"](task)
                prefix = manifest["sglang_instruction"] + original[original.index("Task "):].removesuffix("JSON:\n")
                variants = [prefix + slot + "JSON:\n" for slot in SLOTS]
                grammars[key] = compiler.compile_json_schema(json.dumps(module["schema"](key)), strict_mode=True)
                certified[key] = preflight["certify"](task, variants, model,
                    lambda: xgr.GrammarMatcher(grammars[key]), oracle, inputs)
                prompts_by_case[key] = (prefix, variants)
            with endpoint(model, module["generate"]) as (backend, active):
                setup_ns = clock() - start
                records, times = measure(backend, active, prompts_by_case, module, oracle, grammars,
                                         tasks, inputs, args.seed, preflight, certified)
        finally:
            model.close()
    args.timing.write_text(json.dumps({"seed": args.seed, "revision": 2, "setup_ns": setup_ns, "host": platform.release(),
                                      "affinity": sorted(os.sched_getaffinity(0)), "samples": times}, indent=2) + "\n")
    return {"id": POLICY["id"], "revision": 2, "inputs": manifest, "preflight": certified,
            "frontend_sha256": frontend, "oracle_controls": controls,
            "model_sha256": module["POLICY"]["assets"]["stories15M.bin"], "cases": records}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

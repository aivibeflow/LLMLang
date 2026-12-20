"""Replay SGLang independent requests and DSL branches against a local scripted endpoint."""

import argparse
from collections import Counter
from contextlib import contextmanager
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, HTTPServer
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
import sys
from tempfile import TemporaryDirectory
from threading import Thread

import sglang as sgl
import xgrammar as xgr

HERE = Path(__file__).resolve().parent
GRAMMAR = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01"
sys.path.insert(0, str(GRAMMAR))
from verify_scalar import server, shutdown_suite_daemons, validate

SCHEMA = (GRAMMAR / "edit.schema.json").read_text()
GOOD = '{"op":"replace_body","expected_revision":"r1","body":"{ return 42; }"}'
STALE = GOOD.replace('"r1"', '"r0"')
WRONG = GOOD.replace("42", "41")
FIXTURES = {
    "mixed": (GOOD, STALE, WRONG),
    "malformed": (GOOD[:-1], GOOD + " extra", GOOD.replace('"r1"', '"r2"')),
    "operation": (GOOD.replace("replace_body", "update_contract"), GOOD, STALE),
    "duplicates": (GOOD, GOOD, GOOD),
    "alien_field": (GOOD[:-1] + ',"other":false}', WRONG, GOOD),
    "zero_shape": ("", "unavailable", GOOD[:-1]),
}
SOURCE_NAMES = ("lang/api.py", "lang/interpreter.py", "lang/backend/runtime_endpoint.py", "lang/ir.py")
PIN = "40fa10022ceab0c782dd59ce956b70551fbb5c1c"


@sgl.function
def independent(s, case, slot, schema):
    """Emit one exact DSL generation with a shared prefix and an independent slot."""
    s += f"CASE={case}\nKeep the fixed contract result 42. Current revision r1.\n"
    s += f"SLOT={slot}\n"
    s += sgl.gen("reply", max_tokens=128, temperature=0.0, json_schema=schema)


@sgl.function
def branched(s, case, schema):
    """Fork the same prefix, send three generations and gather results in slot order."""
    s += f"CASE={case}\nKeep the fixed contract result 42. Current revision r1.\n"
    assert s.text().endswith("Current revision r1.\n")
    branches = s.fork(3)
    for slot in range(3):
        branches[slot] += f"SLOT={slot}\n"
        branches[slot] += sgl.gen("reply", max_tokens=128, temperature=0.0, json_schema=schema)
    branches.join()


def unique_pairs(pairs):
    """Keep validation independent of grammar and reject duplicate fields."""
    output = {}
    for key, value in pairs:
        if key in output:
            raise ValueError(key)
        output[key] = value
    return output


def decode(reply):
    """Apply the same strict local validation in every experimental arm."""
    try:
        doc = json.loads(reply, object_pairs_hook=unique_pairs)
    except ValueError:
        return None
    if (type(doc) is dict and set(doc) == {"op", "expected_revision", "body"} and doc["op"] == "replace_body"
            and doc["expected_revision"] in ("r0", "r1") and type(doc["body"]) is str):
        return doc
    return None


def compile_grammar():
    """Use the released XGrammar matcher with a fixed ASCII byte vocabulary."""
    stop = 128
    tokenizer = xgr.TokenizerInfo([bytes([index]) for index in range(stop)] + [b"<stop>"],
                                  xgr.VocabType.RAW, stop_token_ids=[stop])
    compiler = xgr.GrammarCompiler(tokenizer, max_threads=1, cache_enabled=False)
    grammar = compiler.compile_json_schema(SCHEMA, strict_mode=True, any_whitespace=True)

    def admits(text):
        matcher = xgr.GrammarMatcher(grammar)
        return all(matcher.accept_token(byte) for byte in text.encode("ascii")) and matcher.accept_token(stop)

    return admits


@contextmanager
def loopback(admits):
    """Serve SGLang's real client protocol using only public synthetic fixture values."""
    requests = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            """Suppress random port and timestamp logging."""

        def send_json(self, response):
            """Return one scripted SGLang-protocol JSON object."""
            body = json.dumps(response).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            assert self.path == "/get_model_info"
            self.send_json({"model_path": "local-fixture"})

        def do_POST(self):
            assert self.path == "/generate"
            payload = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            params = payload["sampling_params"]
            text = payload["text"]
            case, = re.findall(r"CASE=(\w+)", text)
            budget = params["max_new_tokens"]
            if budget == 0:
                assert "SLOT=" not in text
                requests.append({"case": case, "kind": "preload", "text": text})
                self.send_json({"text": "", "meta_info": {}})
                return
            match, = re.findall(r"SLOT=(\d+)", text)
            slot = int(match)
            schema = params.get("json_schema")
            assert budget == 128 and params["temperature"] == 0 and schema in (None, SCHEMA)
            scripted = FIXTURES[case][slot]
            replaced = schema is not None and not admits(scripted)
            reply = GOOD if replaced else scripted
            if schema is not None:
                assert admits(reply)
            requests.append({"case": case, "kind": "generate", "slot": slot, "text": text,
                             "schema": schema is not None, "substituted": replaced})
            self.send_json({"text": reply, "meta_info": {}})

    with HTTPServer(("127.0.0.1", 0), Handler) as http:
        thread = Thread(target=http.serve_forever, daemon=True)
        thread.start()
        try:
            yield sgl.RuntimeEndpoint(f"http://127.0.0.1:{http.server_port}"), requests
        finally:
            http.shutdown()
            thread.join()


def evaluate(binary, scratch, admits):
    """Measure equal attempt budgets and check every decoded edit in a real workspace."""
    results = {}
    with server(binary, scratch) as client, loopback(admits) as (backend, requests):
        for route in ("independent", "branches"):
            for mode, schema in (("free", None), ("schema", SCHEMA)):
                attempts = []
                row_start = len(requests)
                for case in FIXTURES:
                    if route == "independent":
                        replies = [independent.run(case=case, slot=slot, schema=schema, backend=backend)["reply"]
                                   for slot in range(3)]
                    else:
                        replies = branched.run(case=case, schema=schema, backend=backend)["reply"]
                    assert len(replies) == 3
                    for slot, reply in enumerate(replies):
                        decoded = decode(reply)
                        result = "malformed"
                        if decoded is not None:
                            name = f"{route}-{mode}-{case.replace('_', '-')}-{slot}"
                            published = validate(client, name, decoded["body"], decoded["expected_revision"] == "r0")
                            result = published["commit"] or published["edit"]
                        attempts.append({"case": case, "slot": slot, "reply": reply, "disposition": result})
                observed = sorted(requests[row_start:], key=lambda record: (record["case"], record["kind"], record.get("slot", -1)))
                count = dict(sorted(Counter(row["disposition"] for row in attempts).items()))
                generations = [row for row in observed if row["kind"] == "generate"]
                preloads = [row for row in observed if row["kind"] == "preload"]
                assert len(generations) == len(attempts) == 18
                assert len(preloads) == (6 if route == "branches" else 0), (route, mode, preloads)
                results[route, mode] = {"attempts": attempts, "requests": observed, "dispositions": count,
                                        "distinct_payloads": len({row["reply"] for row in attempts}),
                                        "distinct_admitted_payloads": len({row["reply"] for row in attempts
                                                                          if row["disposition"] != "malformed"}),
                                        "preloads": len(preloads), "grammar_substitutions": sum(row["substituted"]
                                                                                               for row in generations)}
    for mode in ("free", "schema"):
        independent_rows, branch_rows = results["independent", mode], results["branches", mode]
        assert independent_rows["attempts"] == branch_rows["attempts"]
        assert [row for row in branch_rows["requests"] if row["kind"] == "generate"] == independent_rows["requests"]
    return {f"{route}/{mode}": result for (route, mode), result in results.items()}


def main():
    """Bind the frontend sources, exact schema, Toolchain and categorical observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    package = Path(sgl.__file__).parent
    with TemporaryDirectory(prefix="llmlang-sglang-frontend-") as directory:
        try:
            results = evaluate(args.server, Path(directory) / "server", compile_grammar())
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "grammar_version": version("xgrammar"),
        "server_sha256": sha256(args.server.read_bytes()).hexdigest(),
        "source_sha256": {name: sha256((package / name).read_bytes()).hexdigest() for name in SOURCE_NAMES},
        "fixtures_sha256": {path.name: sha256(path.read_bytes()).hexdigest() for path in (
            Path(__file__), GRAMMAR / "edit.schema.json", GRAMMAR / "verify_scalar.py",
        )},
        "results": results,
    }, indent=2))


if __name__ == "__main__":
    main()

"""Measure one common streaming request protocol on isolated SGLang and vLLM endpoints."""

import argparse
from contextlib import contextmanager
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import platform
from statistics import median
from threading import Thread
from time import perf_counter_ns
from urllib.parse import urlsplit
from urllib.request import Request, urlopen

HERE = Path(__file__).resolve().parent
SCHEMA_PATH = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01/edit.schema.json"
REQUEST_PATHS = {"sglang": "/flush_cache", "vllm": "/reset_prefix_cache"}
WORK = (("free", "Draft the smallest body edit for a function that must return 42."),
        ("schema", "Emit one JSON body edit for a function that must return 42."))
PREFIX = "The workspace revision is r1. The function must keep its public contract.\n" * 24


def digest(body):
    """Identify fixture inputs and requests from deterministic bytes."""
    return sha256(body).hexdigest()


def common_body(model, scenario, task):
    """Pin one greedy single-output stream and vary only the reply schema."""
    request = {"model": model, "messages": [{"role": "user", "content": PREFIX + task}], "temperature": 0,
               "top_p": 1, "n": 1, "max_tokens": 128, "seed": 134, "stream": True,
               "stream_options": {"include_usage": True}}
    if scenario == "schema":
        request["response_format"] = {"type": "json_schema", "json_schema": {
            "name": "scalar_edit", "strict": True, "schema": json.loads(SCHEMA_PATH.read_text()),
        }}
    return json.dumps(request, separators=(",", ":"), sort_keys=True).encode()


def loopback_url(value):
    """Restrict cache resets and requests to a local test engine."""
    url = urlsplit(value)
    assert (url.scheme == "http" and url.hostname in ("127.0.0.1", "::1", "localhost") and url.port
            and not (url.username or url.password or url.query or url.fragment) and url.path in ("", "/"))
    return value.rstrip("/")


def request(endpoint, path, body):
    """Submit a JSON action to an isolated engine's local HTTP API."""
    return urlopen(Request(endpoint + path, data=body, headers={"Content-Type": "application/json"}), timeout=120)


def stream(endpoint, body):
    """Read first nonempty text and the final usage rows without inventing missing cache metrics."""
    started = perf_counter_ns()
    first = None
    fragments = []
    usage = None
    done = False
    with request(endpoint, "/v1/chat/completions", body) as response:
        for line in response:
            if not line.startswith(b"data:"):
                continue
            payload = line[5:].strip()
            if payload == b"[DONE]":
                done = True
                break
            row = json.loads(payload)
            if row.get("usage") is not None:
                usage = row["usage"]
            for choice in row.get("choices", []):
                fragment = choice.get("delta", {}).get("content")
                if fragment:
                    if first is None:
                        first = perf_counter_ns()
                    fragments.append(fragment)
    elapsed = perf_counter_ns() - started
    assert first is not None and done and usage is not None, "Absent text, usage, or normal stream terminator"
    cached = (usage.get("prompt_tokens_details") or {}).get("cached_tokens")
    tokens = usage["completion_tokens"]
    assert type(tokens) is int and tokens > 0
    assert cached is None or 0 <= cached <= usage["prompt_tokens"]
    return {"request_sha256": digest(body), "response": "".join(fragments), "usage": usage,
            "cached_prompt_tokens": cached, "first_text_ns": first - started, "elapsed_ns": elapsed,
            "completion_tokens_per_s": tokens * 1e9 / elapsed}


def run(engines, model, repetitions):
    """Use one reset and repeat sequence for each matching arm and request."""
    rows = []
    for trial in range(repetitions):
        names = tuple(engines) if trial % 2 == 0 else tuple(reversed(engines))
        for scenario, task in WORK:
            body = common_body(model, scenario, task)
            for name in names:
                endpoint = engines[name]
                with request(endpoint, REQUEST_PATHS[name], b"{}") as response:
                    assert response.status == 200
                cold, warm = (stream(endpoint, body) for _ in range(2))
                assert cold["usage"]["prompt_tokens"] == warm["usage"]["prompt_tokens"]
                rows.append({"trial": trial, "scenario": scenario, "engine": name, "cold": cold, "warm": warm})
    for scenario, _ in WORK:
        assert len({entry["cold"]["request_sha256"] for entry in rows if entry["scenario"] == scenario}) == 1
        assert len({entry["cold"]["usage"]["prompt_tokens"] for entry in rows if entry["scenario"] == scenario}) == 1
    return rows


@contextmanager
def fixture():
    """Rehearse protocol boundaries with counters that are explicitly synthetic."""
    class Handler(BaseHTTPRequestHandler):
        warm = False

        def log_message(self, *_):
            """Suppress host, port and wall clock fields in the fixture."""

        def do_POST(self):
            request_data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            if self.path in REQUEST_PATHS.values():
                self.server.warm = False
                self.send_response(200)
                self.end_headers()
                return
            assert self.path == "/v1/chat/completions"
            assert request_data["stream_options"] == {"include_usage": True}
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            events = [{"choices": [{"delta": {"role": "assistant"}}]},
                      {"choices": [{"delta": {"content": "edit "}}]},
                      {"choices": [{"delta": {"content": "42"}}]}]
            usage = {"prompt_tokens": 200, "completion_tokens": 2}
            if self.server.warm:
                usage["prompt_tokens_details"] = {"cached_tokens": 192}
            events.append({"choices": [], "usage": usage})
            for event in events:
                self.wfile.write(b"data: " + json.dumps(event).encode() + b"\n\n")
            self.wfile.write(b"data: [DONE]\n\n")
            self.server.warm = True

    with HTTPServer(("127.0.0.1", 0), Handler) as http:
        thread = Thread(target=http.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{http.server_port}"
        finally:
            http.shutdown()
            thread.join()


def define_cli():
    """Require paired engines and a pinned runtime/model/tokenizer manifest for measurements."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    for name in REQUEST_PATHS:
        parser.add_argument(f"--{name}", type=loopback_url)
    parser.add_argument("--manifest", type=Path)
    parser.add_argument("--repetitions", type=int, default=7)
    return parser, parser.parse_args()


def main():
    """Report measured durations only for an explicitly supplied isolated engine pair."""
    parser, args = define_cli()
    if args.self_test:
        assert not (args.sglang or args.vllm or args.manifest)
        with fixture() as endpoint:
            tested = run({name: endpoint for name in REQUEST_PATHS}, "scripted", 2)
        assert all(row["cold"]["cached_prompt_tokens"] is None and row["warm"]["cached_prompt_tokens"] == 192
                   and row["cold"]["response"] == row["warm"]["response"] == "edit 42" for row in tested)
        print(json.dumps({"status": "scripted transport only", "paired_cases": len(tested),
                          "response_text_events_per_request": 2, "missing_cold_count_preserved": True,
                          "synthetic_warm_cached_tokens": 192,
                          "request_sha256": sorted({row["cold"]["request_sha256"] for row in tested})}, indent=2))
        return
    if not args.sglang or not args.vllm or not args.manifest or args.repetitions <= 1:
        parser.error("supply both isolated engines, an exact manifest, and repeated paired requests")
    manifest = json.loads(args.manifest.read_text())
    for key in ("model", "weights_digest", "tokenizer_digest", "hardware", "sglang_version",
                "vllm_version", "sglang_command", "vllm_command"):
        assert type(manifest[key]) is str and manifest[key]
    rows = run({name: getattr(args, name) for name in REQUEST_PATHS}, manifest["model"], args.repetitions)
    summary = {f"{name}/{scenario}/{scope}": median(row[scope]["first_text_ns"] for row in rows
               if row["engine"] == name and row["scenario"] == scenario)
               for name in REQUEST_PATHS for scenario, _ in WORK for scope in ("cold", "warm")}
    print(json.dumps({"status": "isolated engine measurement", "manifest": manifest, "python": platform.python_version(),
                      "schema_sha256": digest(SCHEMA_PATH.read_bytes()), "concurrency": 1,
                      "median_first_text_ns": summary, "pairs": rows}, indent=2))


if __name__ == "__main__":
    main()

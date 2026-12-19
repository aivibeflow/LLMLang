"""Compare a generated BAML client and a strict JSON client on identical local replies."""

import argparse
from collections import Counter
from contextlib import contextmanager
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, HTTPServer
from importlib.metadata import version
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Thread
from unittest.mock import patch
from urllib.error import HTTPError
from urllib.request import Request, urlopen

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01/verify_scalar.py"


def fixture_cases():
    """Build exact reply mutations and a separate provider HTTP failure."""
    base = {"op": "replace_body", "expected_revision": "r1", "body": "{ return 42; }"}
    compact = json.dumps(base, separators=(",", ":"))
    return {
        "valid": compact,
        "wrong": compact.replace("42", "41"),
        "stale": compact.replace('"r1"', '"r0"'),
        "property_order": json.dumps(dict(reversed(list(base.items()))), indent=2),
        "escaped_value": compact.replace('"r1"', r'"r\u0031"'),
        "trailing_space": compact + "\t",
        "markdown": "```json\n" + compact + "\n```",
        "surrounding_text": "Proposed edit: " + compact + " done.",
        "single_quotes": compact.replace('"', "'"),
        "trailing_comma": compact[:-1] + ",}",
        "truncated": compact[:-5],
        "empty": "",
        "extra": compact[:-1] + ',"extra":true}',
        "duplicate": compact[:-1] + ',"op":"replace_body"}',
        "conflicting_duplicate": compact[:-1] + ',"expected_revision":"r0"}',
        "missing_revision": json.dumps({name: value for name, value in base.items() if name != "expected_revision"}),
        "missing_body": json.dumps({name: value for name, value in base.items() if name != "body"}),
        "unknown_operation": compact.replace("replace_body", "update_contract"),
        "unknown_revision": compact.replace('"r1"', '"r2"'),
        "number_body": json.dumps(base | {"body": 42}),
        "null_body": json.dumps(base | {"body": None}),
        "second_object": compact + json.dumps(base | {"body": "{ return 41; }"}),
        "provider_error": None,
    }


def unique_fields(pairs):
    """Refuse repeated exact or escaped decoded JSON keys."""
    output = {}
    for key, value in pairs:
        if key in output:
            raise ValueError("duplicate field")
        output[key] = value
    return output


def strict_parse(text):
    """Check a decoded reply against the closed scalar edit contract."""
    try:
        value = json.loads(text, object_pairs_hook=unique_fields)
    except ValueError:
        return None
    if (type(value) is dict and set(value) == {"op", "expected_revision", "body"}
            and value["op"] == "replace_body" and value["expected_revision"] in ("r0", "r1")
            and type(value["body"]) is str):
        return value
    return None


@contextmanager
def provider(cases):
    """Serve fixed OpenAI-shaped HTTP responses on an ephemeral loopback port."""
    calls = Counter()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            """Suppress per-request console logs."""

        def do_POST(self):
            """Route by case ID and return the fixture response bytes."""
            assert self.path == "/v1/chat/completions"
            message = self.rfile.read(int(self.headers["Content-Length"])).decode()
            name, = set(re.findall(r"CASE=([a-z_]+)", message))
            reply = cases[name]
            calls[name] += 1
            if reply is None:
                status = 400
                response = {"error": {"message": "fixture provider rejected request", "type": "invalid_request_error"}}
            else:
                status = 200
                response = {
                    "id": "fixture", "object": "chat.completion", "created": 0, "model": "fixture-model",
                    "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": reply}}],
                    "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2},
                }
            body = json.dumps(response).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    with HTTPServer(("127.0.0.1", 0), Handler) as host:
        thread = Thread(target=host.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{host.server_port}/v1", calls
        finally:
            host.shutdown()
            thread.join()


def direct(endpoint, name, expected):
    """Fetch and independently parse the provider's exact reply through real HTTP."""
    request = Request(endpoint + "/chat/completions", json.dumps({
        "messages": [{"role": "user", "content": f"CASE={name}"}]
    }).encode(), {"Content-Type": "application/json"})
    try:
        with urlopen(request, timeout=10) as response:
            raw = json.load(response)["choices"][0]["message"]["content"]
    except HTTPError as error:
        assert error.code == 400 and expected is None
        return {"status": "provider_error", "http_status": error.code}
    assert raw == expected
    parsed = strict_parse(raw)
    return {"status": "parsed", "edit": parsed} if parsed is not None else {"status": "parse_refused"}


def typed(client, name, expected):
    """Observe generated BAML types and normalize enum members to their wire literals."""
    from baml_py.errors import BamlClientHttpError, BamlValidationError

    try:
        result = client.Propose(name)
    except BamlClientHttpError as error:
        assert expected is None
        return {"status": "provider_error", "http_status": error.status_code}
    except BamlValidationError:
        assert expected is not None
        return {"status": "parse_refused"}
    assert expected is not None
    return {"status": "parsed", "edit": {
        "op": {"ReplaceBody": "replace_body"}[result.op.name],
        "expected_revision": {"Old": "r0", "Current": "r1"}[result.expected_revision.name],
        "body": result.body,
    }}


def semantic_controls(binary, scratch, rows):
    """Run the three common admitted payloads against the exact same contract gate."""
    import runpy

    helpers = runpy.run_path(str(SOURCE))
    results = {}
    try:
        with helpers["server"](binary, scratch / "server") as client:
            for name in ("valid", "wrong", "stale"):
                row = rows[name]
                assert row["typed"] == row["direct"]
                edit = row["typed"]["edit"]
                results[name] = helpers["validate"](client, f"baml_{name}", edit["body"],
                                                    edit["expected_revision"] == "r0")
    finally:
        helpers["shutdown_suite_daemons"]()
    return results


def file_hash(path):
    """Identify the exact input or generated Python source bytes."""
    return sha256(path.read_bytes()).hexdigest()


def main():
    """Generate the actual client, capture its classifications and submit fixed controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    args = parser.parse_args()
    cases = fixture_cases()
    with TemporaryDirectory(prefix="llmlang-baml-") as directory:
        scratch = Path(directory)
        shutil.copytree(HERE / "baml_src", scratch / "baml_src")
        subprocess.run([sys.executable, "-c", "from baml_py import invoke_runtime_cli; invoke_runtime_cli()",
                        "generate", "--from", str(scratch / "baml_src")], check=True, stdout=sys.stderr)
        sys.path.insert(0, str(scratch))
        with provider(cases) as (endpoint, calls):
            with patch.dict("os.environ", {"LLMLANG_BAML_FIXTURE_URL": endpoint, "BAML_LOG": "off"}):
                from baml_client.sync_client import b

                rows = {name: {"raw_reply": raw, "direct": direct(endpoint, name, raw), "typed": typed(b, name, raw)}
                        for name, raw in cases.items()}
        assert calls == Counter({name: 2 for name in cases}), calls
        outcomes = semantic_controls(args.server, scratch, rows)
        generated = {path.name: file_hash(path) for path in sorted((scratch / "baml_client").glob("*.py"))}
    print(json.dumps({
        "packages": {name: version(name) for name in ("baml-py", "pydantic", "pydantic-core")},
        "python": sys.version.split()[0], "source_sha256": {name: file_hash(path) for name, path in (
            ("baml_source", HERE / "baml_src/main.baml"), ("runner", Path(__file__)), ("toolchain_control", SOURCE),
            ("server", args.server),
        )},
        "generated_client_sha256": generated,
        "requests_by_case": dict(calls), "rows": rows, "toolchain_controls": outcomes,
    }, indent=2))


if __name__ == "__main__":
    main()

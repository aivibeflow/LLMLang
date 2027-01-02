#!/usr/bin/env python3
"""Cross-check bounded SGLang comparison claims and the scalar schema example."""

from array import array
import ast
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from importlib.metadata import version
from itertools import product, takewhile
import json
import platform
import re
import subprocess
from types import SimpleNamespace

from jsonschema import Draft202012Validator

SGLANG = "40fa10022ceab0c782dd59ce956b70551fbb5c1c"
LLMLANG = "9176a0144c43833b77511af6c1c71bdcea6d6797"
SERVER = "b81c05effde04c2c7acb1028fa1d583f053622a0"
REPORT = "research/language-design/RT-01/COMPARISON-SGLANG-LLMLANG.md"
RADIX = "python/sglang/srt/mem_cache/radix_cache.py"
UPSTREAM = {
    "python/sglang/lang/api.py": ("def gen(", "SglSelect("),
    "python/sglang/lang/backend/runtime_endpoint.py": ("def select(", "logprob"),
    "python/sglang/lang/backend/openai.py": ("def select(", "select/choices is not supported for chat models"),
    "python/sglang/lang/interpreter.py": ("exes[i].variables = dict(self.variables)",
                                        "exes[i].messages_ = list(self.messages_)"),
    "python/sglang/srt/constrained/grammar_manager.py": (
        "self.grammar_backend is None", "req.set_finish_with_abort(error_msg)",
    ),
    "docs/docs/advanced_features/structured_outputs.mdx": ("json_schema",),
    RADIX: ("def match_prefix(", "key.page_aligned(self.page_size)", "def evict("),
}


def local(revision, path):
    return subprocess.check_output(["git", "show", f"{revision}:{path}"])


def fetch(path):
    url = f"https://raw.githubusercontent.com/sgl-project/sglang/{SGLANG}/{path}"
    data = subprocess.check_output(["curl", "-fLsS", "--max-time", "25", url])
    witnesses = {fragment: data[:data.index(fragment.encode())].count(b"\n") + 1
                 for fragment in UPSTREAM[path]}
    return path, data, {"url": url, "sha256": sha256(data).hexdigest(), "witness_lines": witnesses}


def radix_check(source):
    # Execute only the pure class under test. Empty media metadata and an
    # unused sentinel stand in for unneeded dependencies; no server is run.
    node, = [entry for entry in ast.parse(source).body
             if isinstance(entry, ast.ClassDef) and entry.name == "RadixKey"]
    annotations = ast.parse("from __future__ import annotations").body
    script = ast.Module(body=[*annotations, node], type_ignores=[])
    scope = {"array": array, "msgspec": SimpleNamespace(UNSET=object()),
             "EMPTY_MEDIA_PREFIX": SimpleNamespace(boundaries=())}
    exec(compile(script, RADIX, "exec"), scope)
    radix = scope["RadixKey"]
    values = [seq for length in range(6) for seq in product((1, 2), repeat=length)]
    counts = {}
    for bigrams in (False, True):
        keys = [radix(array("q", seq), extra_key="scope", is_bigram=bigrams) for seq in values]
        units = [list(zip(seq, seq[1:])) if bigrams else seq for seq in values]
        checked = 0
        for i, j, page_size in product(range(len(keys)), range(len(keys)), (1, 2, 4)):
            shared = sum(1 for _ in takewhile(lambda pair: pair[0] == pair[1], zip(units[i], units[j])))
            assert keys[i].match(keys[j], page_size) == (shared // page_size) * page_size
            checked += 1
        counts["bigram" if bigrams else "token"] = checked
    controls = {}
    for field, kwargs in (("extra_key", {"extra_key": "alternate"}),
                          ("cache_salt", {"cache_salt": "alternate"}),
                          ("is_bigram", {"is_bigram": True})):
        try:
            radix(array("q", (1, 2))).match(radix(array("q", (1, 2)), **kwargs))
        except ValueError:
            controls[field] = "refused"
        else:
            raise AssertionError(f"Expected a refusal for different {field}")
    return {"cases": counts, "controls": controls, "max_raw_tokens": 5, "page_sizes": [1, 2, 4]}


def schema_check(report):
    raw, = re.findall(r"(?ms)^```json\n(.+?)^```$", report)
    schema = json.loads(raw)
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    cases = ("{}", '{"value":"42"}', '{"value":41}', '{"value":42}',
             '{"value":41.0}', '{"value":42.0}', '{"value":42,"other":0}', '{"value":true}')
    outcomes = []
    for reply in cases:
        input_value = json.loads(reply)
        shape_ok = validator.is_valid(input_value)
        postcondition = int(input_value["value"]) == 42 if shape_ok else None
        outcomes.append({"reply": reply, "schema": shape_ok, "fixed_postcondition": postcondition})
    assert [case["fixed_postcondition"] for case in outcomes] == [
        None, None, False, True, False, True, None, None,
    ]
    return {"schema": schema, "cases": outcomes}


def main():
    with ThreadPoolExecutor(max_workers=4) as workers:
        sources = {path: (data, record) for path, data, record in workers.map(fetch, UPSTREAM)}
    server = local(SERVER, "draft/src/server/lib.rs")
    e2e = local(SERVER, "draft/build/server/tests/mcp_e2e.py")
    assert b"first_operations(result=41)" in e2e and b'row["status"] == "REJECTED"' in e2e
    assert b"self.verify_revision(&args)" in server and b'"VerificationFailed"' in server
    report = local(LLMLANG, REPORT)
    print(json.dumps({
        "llmlang_report_baseline": LLMLANG, "llmlang_server_baseline": SERVER,
        "llmlang_sources_sha256": {"report": sha256(report).hexdigest(),
                                  "server": sha256(server).hexdigest(),
                                  "mcp_e2e": sha256(e2e).hexdigest()},
        "sglang_baseline": SGLANG, "upstream_sources": {key: item[1] for key, item in sources.items()},
        "environment": {"python": platform.python_version(),
                        "packages": {p: version(p) for p in ("jsonschema", "attrs",
                                     "jsonschema-specifications", "referencing", "rpds-py", "typing-extensions")}},
        "radix": radix_check(sources[RADIX][0]),
        "shape_vs_contract": schema_check(report.decode()),
    }, indent=2))


if __name__ == "__main__":
    main()

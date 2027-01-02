"""Measure staged edit shape, mask decisions and isolated XGrammar timing."""

import argparse
import base64
from collections import Counter
from copy import deepcopy
import hashlib
from importlib.metadata import version
import json
import os
import platform
from pathlib import Path
import subprocess
import tarfile
import tempfile
from time import CLOCK_MONOTONIC_RAW, clock_gettime_ns

import torch
import xgrammar as xgr

from oracle import SCOPES, parse, semantic


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
SOURCE = "research/language-design/RT-01/BAML-INHERITED-LIVE-01/"
MODES = {"compact": False, "whitespace": True}


def clock():
    return clock_gettime_ns(CLOCK_MONOTONIC_RAW)


def compact(value):
    return json.dumps(value, separators=(",", ":"))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read_archive(filename):
    git = ["git", "-C", str(ROOT)]
    ref = f"{PLAN['baseline']}:{SOURCE}{filename}"
    assert subprocess.check_output([*git, "rev-parse", ref], text=True).strip() == PLAN["inputs"][filename]
    return json.loads(subprocess.check_output([*git, "show", ref]))


def object_fields(fields):
    return {"type": "object", "properties": fields, "required": list(fields), "additionalProperties": False}


def staged_schema():
    stage = object_fields({"binding": {"type": "string", "enum": ["primary", "alternate"]},
                           "source": {"type": "string"}})
    return object_fields({
        "task": {"type": "string", "enum": list(SCOPES)},
        "profile": {"type": "string", "enum": ["infix/1"]},
        "stages": {"type": "array", "items": stage, "minItems": 2, "maxItems": 2},
    })


def cases():
    archive = read_archive("live-replies.json")["replies"]
    result = [{"scope": row["case"].split("/")[0], "case": row["case"], "family": "live",
               "attempt": row["attempt"], "text": row["text"]} for row in archive]
    for entry in result[:3]:
        assert entry["case"].endswith("/bare") and entry["attempt"] == 1
        scope = entry["scope"]
        source = parse(entry["text"])
        controls = {"canonical": source, "reordered_fields": dict(reversed(list(source.items())))}
        controls["missing_stage"] = source | {"stages": source["stages"][:1]}
        controls["wrong_task"] = source | {"task": next(label for label in SCOPES if label != scope)}
        controls["wrong_binding"] = deepcopy(source)
        stage = controls["wrong_binding"]["stages"][0]
        stage["binding"] = "primary" if stage["binding"] == "alternate" else "alternate"
        if scope == "held-order-07":
            controls["wrong_effect"] = deepcopy(source)
            stage = controls["wrong_effect"]["stages"][0]
            original = 'emit("right", (x + 0)), emit("left", x)'
            assert original in stage["source"]
            stage["source"] = stage["source"].replace(original, 'emit("left", x), emit("right", (x + 0))')
        result.extend({"scope": scope, "family": label, "text": compact(value)} for label, value in controls.items())
        duplicate = '{"task":' + json.dumps(scope) + "," + compact(source)[1:]
        result.append({"scope": scope, "family": "duplicate_scope_key", "text": duplicate})
    assert len(result) == 28
    return result


def tokenize(directory, rows):
    for name, members in (("js-tiktoken-1.0.21", ("dist/index.cjs", "dist/ranks/o200k_base.cjs")),
                          ("base64-js-1.5.1", ("index.js",))):
        archive = directory / (name + ".tgz")
        assert digest(archive.read_bytes()) == PLAN["artifacts"][archive.name]
        with tarfile.open(archive) as sources:
            for member in members:
                assert sources.extractfile("package/" + member).read() == (
                    directory / "node_modules" / name.rsplit("-", 1)[0] / member).read_bytes()
    with tempfile.TemporaryDirectory() as scratch:
        target = Path(scratch) / "input.json"
        target.write_text(compact([row["text"] for row in rows]))
        return json.loads(subprocess.check_output(["node", str(HERE / "tokenizer.cjs"), str(directory), str(target)]))


def tokenizer_info(data):
    regular = {int(i): base64.b64decode(value, validate=True) for i, value in data["regular"].items()}
    special = {i: text.encode() for text, i in data["special"].items()}
    assert len(regular) == 199998 and not set(special) & set(regular)
    full = regular | special
    eos = data["special"]["<|endoftext|>"]
    vocab_size = max(full) + 1
    info = xgr.TokenizerInfo([full.get(i, b"") for i in range(vocab_size)], xgr.VocabType.RAW,
                             stop_token_ids=[eos], add_prefix_space=False)
    return info, vocab_size, regular, eos


def compile_grammar(info, mode):
    compiler = xgr.GrammarCompiler(info, max_threads=1, cache_enabled=False)
    return compiler.compile_json_schema(staged_schema(), strict_mode=True,
                                        any_whitespace=MODES[mode], indent=None, separators=(",", ":"))


def replay(compiled, mask, tokens, eos):
    matcher = xgr.GrammarMatcher(compiled)
    nontrivial = 0
    for offset, token in enumerate([*tokens, eos]):
        must_mask = matcher.fill_next_token_bitmask(mask)
        nontrivial += must_mask
        allowed = not must_mask or bool((int(mask[0, token // 32]) >> (token % 32)) & 1)
        admitted = matcher.accept_token(token)
        assert admitted == allowed, (offset, token, admitted, allowed)
        if not admitted:
            return {"admitted": False, "examined": offset + 1, "nontrivial_masks": nontrivial,
                    "refused_token_index": offset, "refused_token_id": token}
    assert matcher.is_terminated()
    return {"admitted": True, "examined": len(tokens) + 1, "nontrivial_masks": nontrivial}


def timings(info, grammars, mask, compact_rows, eos):
    duration = []
    chooser = ("match", "match_and_mask")
    sequences = [[*row["tokens"], eos] for row in compact_rows]
    def measure(compiled, boundary):
        matchers = [xgr.GrammarMatcher(compiled) for _ in sequences]
        start = clock()
        for grammar, sequence in zip(matchers, sequences, strict=True):
            for token in sequence:
                if boundary == "match_and_mask":
                    grammar.fill_next_token_bitmask(mask)
                assert grammar.accept_token(token)
        return clock() - start
    for compiled in grammars.values():
        for boundary in chooser:
            measure(compiled, boundary)
    for batch in range(7):
        order = tuple(grammars) if batch % 2 == 0 else tuple(reversed(grammars))
        for mode in order:
            start = clock()
            compiled = compile_grammar(info, mode)
            measured_compile = clock() - start
            loops = chooser if (batch + (mode == "whitespace")) % 2 == 0 else tuple(reversed(chooser))
            duration.append({"batch": batch, "mode": mode, "compile_ns": measured_compile, "order": list(loops),
                             "tokens_including_eos": sum(map(len, sequences)),
                             "elapsed_ns": {boundary: measure(compiled, boundary) for boundary in loops}})
    return {"host": platform.release(), "affinity": sorted(os.sched_getaffinity(0)),
            "compiler_threads": 1, "torch_threads": torch.get_num_threads(), "samples": duration}


def fixed_selection(records):
    result = {}
    for scope in SCOPES:
        options = [next(row for row in records if row["scope"] == scope and row["family"] == "live"
                        and row["case"].endswith("/fence") and row["attempt"] == attempt)
                   for attempt in (1, 2)]
        options += [next(row for row in records if row["scope"] == scope and row["family"] == "canonical")]
        result[scope] = {}
        for route in ("unconstrained", *MODES):
            consumed = []
            selected = None
            for index, row in enumerate(options, 1):
                consumed.append(len(row["tokens"]))
                if route == "unconstrained" or row["matches"][route]["admitted"]:
                    selected = {"ordinal": index, "independent": row["independent"]}
                    break
            result[scope][route] = {"selected": selected, "paths_considered": len(consumed),
                                    "candidate_tokens_considered": sum(consumed)}
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tokenizer-tools", type=Path, required=True)
    parser.add_argument("--wheels", type=Path, required=True)
    parser.add_argument("--timing", type=Path)
    args = parser.parse_args()
    packages = {name: version(name) for name in ("xgrammar", "torch", "apache-tvm-ffi")}
    for name, current in packages.items():
        artifacts = list(args.wheels.glob(f"{name.replace('-', '_')}-{current}-*.whl"))
        if artifacts:
            artifact, = artifacts
            assert digest(artifact.read_bytes()) == PLAN["artifacts"][artifact.name]
        else:
            assert name == "apache-tvm-ffi"
    torch.set_num_threads(1)
    rows = cases()
    tokenization = tokenize(args.tokenizer_tools.resolve(), rows)
    info, vocab_size, regular, eos = tokenizer_info(tokenization)
    grammars = {mode: compile_grammar(info, mode) for mode in MODES}
    mask = xgr.allocate_token_bitmask(1, vocab_size)
    task_data = read_archive("tasks.json")
    tasks = {row["id"]: row for row in task_data["tasks"]}
    prior = read_archive("evidence.json")["rows"]
    counts = {group: {mode: Counter() for mode in MODES} for group in ("live", "controls")}
    records = []
    for i, (row, tokens) in enumerate(zip(rows, tokenization["tokenPaths"], strict=True)):
        assert b"".join(regular[token] for token in tokens) == row["text"].encode()
        verdict = semantic(row["scope"], parse(row["text"]), tasks, task_data["integer_inputs"])
        if row["family"] == "live":
            assert (verdict == "accepted") == (prior[i]["strict_gate"][0] == "accepted")
        matches = {mode: replay(grammar, mask, tokens, eos) for mode, grammar in grammars.items()}
        records.append(row | {"tokens": tokens, "matches": matches, "independent": verdict})
        for mode in MODES:
            count = counts["live" if row["family"] == "live" else "controls"][mode]
            count.update({"rows": 1, "independent_accepted": verdict == "accepted",
                          "grammar_accepted": matches[mode]["admitted"],
                          "joint_accepted": verdict == "accepted" and matches[mode]["admitted"],
                          "checked_prefix_tokens_including_eos": matches[mode]["examined"]})
    assert [row["independent"] for row in records if row["family"] == "wrong_effect"] == ["ordered-effects-refused"]
    if args.timing:
        report = timings(info, grammars, mask, [row for row in records if row["family"] == "canonical"], eos)
        args.timing.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    return {"packages": packages, "vocabulary": {"raw_regular": len(regular), "slots": vocab_size, "eos": eos},
            "schema": staged_schema(), "conditions": MODES, "node": subprocess.check_output(["node", "--version"], text=True).strip(),
            "counts": counts, "fixed_selection": fixed_selection(records), "rows": records}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

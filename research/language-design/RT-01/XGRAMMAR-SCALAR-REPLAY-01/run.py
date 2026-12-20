"""Compare XGrammar with an independent scalar-edit JSON reader."""

import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
from itertools import permutations, product
import json
import os
from pathlib import Path
import platform
from statistics import median, quantiles
from time import perf_counter_ns

import torch
import xgrammar as xgr

HERE = Path(__file__).resolve().parent
SCHEMA = HERE / "edit.schema.json"
OPS = ("op", "expected_revision", "body")
STOP = 128
VOCAB = [bytes([index]) for index in range(STOP)] + [b"<stop>"]
EDIT = dict(op="replace_body", expected_revision="r1", body="{ return 42; }")
COMPACT = json.dumps(EDIT, separators=(",", ":"))


class DuplicateKey(ValueError):
    """A repeated JSON object field in the edit envelope."""


def unique_pairs(pairs):
    """Preserve decoded field names and reject repeated fields."""
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise DuplicateKey(key)
        obj[key] = value
    return obj


def reference(value):
    """Check the external edit contract independently of the grammar schema."""
    try:
        obj = json.loads(value, object_pairs_hook=unique_pairs)
    except (json.JSONDecodeError, DuplicateKey):
        return False
    return (type(obj) is dict and set(obj) == set(OPS) and obj["op"] == "replace_body"
            and obj["expected_revision"] in ("r0", "r1") and type(obj["body"]) is str)


def corpus():
    """Generate valid permutations, alternate spellings, malformed prefixes and edits."""
    for order, revision, body, indent in product(
            permutations(OPS), ("r0", "r1"), ("{ return 42; }", "{ return 41; }"), (None, 2)):
        value = EDIT | {"expected_revision": revision, "body": body}
        yield "field_order", json.dumps({key: value[key] for key in order}, indent=indent)
    for old, new in (('"op"', r'"\u006fp"'), ('"r1"', r'"r\u0031"'), ('"replace_body"', r'"replace_\u0062ody"'),
                     ("42", r"4\u0032"), ("42", r"\u2603"), ("42", r"\n42")):
        yield "escapes", COMPACT.replace(old, new, 1)
    for suffix in (" ", "\r\n", "\t", " extra", "{}", ","):
        yield "suffix", COMPACT + suffix
    for index in range(len(COMPACT)):
        yield "truncated", COMPACT[:index]
        yield "delete", COMPACT[:index] + COMPACT[index + 1:]
        yield "replace", COMPACT[:index] + "!" + COMPACT[index + 1:]
    for index in range(len(COMPACT) + 1):
        yield "insert", COMPACT[:index] + "," + COMPACT[index:]
    for row in (
        COMPACT.replace('"r1"', '"r2"'), COMPACT.replace('"r1"', '1'),
        COMPACT.replace('"replace_body"', '"update_contract"'),
        COMPACT.replace('"body":', '"unknown":'), COMPACT[:-1] + ',"op":"replace_body"}',
        COMPACT[:-1] + ',"extra":false}', COMPACT.replace('"{ return 42; }"', "null"),
        '{"op":"replace_body","body":""}', COMPACT.replace('"{ return 42; }"', "[]"),
    ):
        yield "schema_controls", row


def compiled_grammar():
    """Compile one uncached strict schema with the fixed byte vocabulary."""
    tokenizer = xgr.TokenizerInfo(VOCAB, xgr.VocabType.RAW, stop_token_ids=[STOP])
    return xgr.GrammarCompiler(tokenizer, max_threads=1, cache_enabled=False).compile_json_schema(
        SCHEMA.read_text(encoding="utf-8"), strict_mode=True, any_whitespace=True
    )


def accepted(compiled, value):
    """Consume all bytes and the explicit stop token in the runtime matcher."""
    matcher = xgr.GrammarMatcher(compiled)
    return all(matcher.accept_token(byte) for byte in value.encode("ascii")) and matcher.accept_token(STOP)


def timings(compiled, repetitions):
    """Measure uncached compilation and incremental updates with and without masks."""
    compile_ns = []
    samples = {mode: [] for mode in ("match", "match_and_mask")}
    tokens = (*COMPACT.encode("ascii"), STOP)
    bitmask = xgr.allocate_token_bitmask(1, len(VOCAB))
    for index in range(repetitions):
        start = perf_counter_ns()
        compiled_grammar()
        compile_ns.append(perf_counter_ns() - start)
        order = ("match", "match_and_mask") if index % 2 == 0 else ("match_and_mask", "match")
        for mode in order:
            matcher = xgr.GrammarMatcher(compiled)
            start = perf_counter_ns()
            for token in tokens:
                if mode == "match_and_mask":
                    matcher.fill_next_token_bitmask(bitmask)
                assert matcher.accept_token(token), token
            samples[mode].append(perf_counter_ns() - start)
    return {"compilation_ns": compile_ns, "tokens_per_sample_including_stop": len(tokens), "loop_ns": samples}


def main():
    """Write conformance and optional CPU timing observations separately."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--timing", type=Path)
    parser.add_argument("--repetitions", type=int, default=51)
    args = parser.parse_args()
    torch.set_num_threads(1)
    compiled = compiled_grammar()
    assert accepted(compiled, COMPACT)
    assert accepted(compiled, COMPACT.replace("42", "41"))
    assert not accepted(compiled, COMPACT[:-1])
    assert not accepted(compiled, COMPACT.replace('"r1"', '"r2"'))
    rows = []
    summary = {}
    for family, payload in corpus():
        expected, actual = reference(payload), accepted(compiled, payload)
        counts = summary.setdefault(family, Counter())
        outcome = ("accepted" if expected else "rejected") if expected == actual else (
            "false_acceptance" if actual else "false_rejection")
        counts[outcome] += 1
        rows.append({"family": family, "payload": payload, "reference": expected, "grammar": actual})
    metadata = {
        "python": platform.python_version(),
        "dependencies": {name: version(name) for name in ("xgrammar", "apache-tvm-ffi", "torch", "transformers")},
        "source_sha256": {item.name: sha256(item.read_bytes()).hexdigest()
                          for item in (SCHEMA, Path(__file__))},
        "vocabulary_sha256": sha256(b"".join(VOCAB)).hexdigest(),
    }
    args.out.write_text(json.dumps(metadata | {"by_family": summary, "rows": rows}, indent=2) + "\n", encoding="utf-8")
    if args.timing:
        samples = timings(compiled, args.repetitions)
        tokens = samples["tokens_per_sample_including_stop"]
        timing = metadata | {
            "host": {"processor": platform.machine(), "kernel": platform.release(),
                     "cpus": sorted(os.sched_getaffinity(0))},
            "repetitions": args.repetitions, "samples": samples,
            "compile_median_ns": median(samples["compilation_ns"]),
            "loop_median_ns_per_token": {mode: median(values) / tokens for mode, values in samples["loop_ns"].items()},
            "loop_quartiles_ns_per_token": {mode: [q / tokens for q in quantiles(values)]
                                            for mode, values in samples["loop_ns"].items()},
        }
        args.timing.write_text(json.dumps(timing, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()

"""Evaluate actual LMQL where clauses on a pinned native local checkpoint."""
import argparse
import asyncio
from hashlib import file_digest, sha256
from importlib.metadata import version
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import lmql
import lmql.runtime.caching
from lmql.models.lmtp.backends.lmtp_model import LMTPModel
from lmql.runtime.tokenizer import LMQLTokenizer, runtime_tokenizers

from native import LocalLMTP, NAME, Native, NativeTokenizer


HERE = Path(__file__).resolve().parent
P = json.loads((HERE / "protocol.json").read_bytes())


def query(context, allowed):
    fixture = P["fixtures"][context]
    message = (f"Select one edit for {context}. The current revision is {fixture['current']}. "
               f"The user wants the result {fixture['goal']} rather than {fixture['initial']}. Operation: [OP]")
    return (f'argmax(max_len=128, chunksize=1)\n{json.dumps(message)} where OP in {json.dumps(allowed)}\n'
            '" Revision: [REV]" where REV in ["r0", "r1"]\nreturn [OP, REV]')


async def evaluate(assets, directory):
    global_cache = Path(directory) / "cache"
    global_cache.mkdir()
    lmql.runtime.caching.CACHE_DIR = global_cache
    (global_cache / "cache-version").write_text(str(lmql.runtime.caching.CACHE_VERSION))
    native = Native(Path(directory), assets)
    LMTPModel.registry[NAME] = LocalLMTP
    LocalLMTP.native = native
    adapter = NativeTokenizer(native)
    tokenizer = LMQLTokenizer(NAME, tokenizer_impl=adapter)
    runtime_tokenizers[NAME] = tokenizer
    model = lmql.model(NAME, inprocess=True, async_transport=True, chunksize=1)
    outcomes = []
    timed = []
    try:
        for context, fixture in P["fixtures"].items():
            valid = fixture["valid"]
            options = {"broad": P["broad"], "exact": valid, "cut": valid[:1]}
            for arm, allowed in options.items():
                LocalLMTP.calls = []
                LocalLMTP.attempt += 1
                text = query(context, allowed)
                stamp = perf_counter_ns()
                try:
                    result = await lmql.run(text, model=model)
                except AssertionError as error:
                    if "exceeds the provided max_len" not in str(error):
                        raise
                    attempts = [entry.copy() for entry in LocalLMTP.calls]
                    timings = [entry.pop("elapsed_ns") for entry in attempts]
                    generated = [token for entry in attempts if entry["kind"] == "generate" for token in entry["generated"]]
                    outcomes.append({"context": context, "arm": arm, "query": text, "reply": None,
                                     "failure": str(error), "backend": attempts,
                                     "offered_trace_preview": adapter.decode([token["token"] for token in generated]),
                                     "excluded": [choice for choice in valid if choice not in allowed]})
                    timed.append({"context": context, "arm": arm, "total_ns": perf_counter_ns() - stamp,
                                  "backend_spans_ns": timings})
                    continue
                total = perf_counter_ns() - stamp
                op, rev = result
                assert op in allowed and rev in ("r0", "r1"), (context, arm, result)
                raw = json.dumps(result, separators=(",", ":"))
                assert LocalLMTP.calls
                model_calls = [entry.copy() for entry in LocalLMTP.calls]
                elapsed = [entry.pop("elapsed_ns") for entry in model_calls]
                for entry in model_calls:
                    if entry["kind"] == "generate":
                        entry["prefix_text"] = adapter.decode(entry["prefix_ids"][1:])
                        entry["chosen_text"] = adapter.decode([token["token"] for token in entry["generated"]])
                timed.append({"context": context, "arm": arm, "total_ns": total, "backend_spans_ns": elapsed})
                outcomes.append({"context": context, "arm": arm, "query": text, "reply": raw,
                                 "operation": op, "revision": rev, "independent_context_valid": op in valid,
                                 "independent_revision_current": rev == fixture["current"],
                                 "excluded": [choice for choice in valid if choice not in allowed],
                                 "backend": model_calls})
    finally:
        native.api.research_close()
    return outcomes, timed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--timing", type=Path, required=True)
    args = parser.parse_args()
    for name, expected in P["assets"].items():
        with (args.assets / name).open("rb") as artifact:
            assert file_digest(artifact, "sha256").hexdigest() == expected
    assert sha256((HERE / "bridge.c").read_bytes()).hexdigest() == P["bridge_sha256"]
    with TemporaryDirectory(prefix="lmql-pinned-native-") as directory:
        observations, timed = asyncio.run(evaluate(args.assets.resolve(), directory))
    args.timing.write_text(json.dumps(timed, indent=2, sort_keys=True) + "\n")
    return {"lmql": version("lmql"), "vocabulary": 32000, "model_sha256": P["assets"]["stories15M.bin"],
            "observations": observations}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

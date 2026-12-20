"""Measure per-case schema compilation separately from replayed routes."""

import argparse
import json
import os
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory
from time import CLOCK_MONOTONIC_RAW, clock_gettime_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]


def clock():
    return clock_gettime_ns(CLOCK_MONOTONIC_RAW)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    args = parser.parse_args()
    study = runpy.run_path(str(HERE / "run.py"))
    files = list(study["POLICY"]["inputs"])
    prior = runpy.run_path(str(ROOT / files[2]))
    for name, expected in prior["POLICY"]["assets"].items():
        assert study["digest"]((args.assets / name).read_bytes()) == expected
    tasks = json.loads(study["pinned"](files[0]))["tasks"]
    xgr = prior["xgr"]
    prior["torch"].set_num_threads(1)
    with TemporaryDirectory(prefix="llmlang-sglang-setup-") as directory:
        model = prior["Model"](Path(directory), args.assets.resolve())
        try:
            stops = prior["STOPS"]
            vocab = [model.piece(-1, token) if token not in stops else b"" for token in range(model.size)]
            tokenizer = xgr.TokenizerInfo(vocab, xgr.VocabType.RAW, stop_token_ids=list(stops), add_prefix_space=False)
            compiler = xgr.GrammarCompiler(tokenizer, max_threads=1, cache_enabled=False)
            samples = []
            for task in tasks:
                start = clock()
                schema = json.dumps(prior["schema"](task["id"]))
                compiler.compile_json_schema(schema, strict_mode=True)
                elapsed = clock() - start
                samples.append({"case": task["id"], "schema_sha256": study["digest"](schema.encode()), "compile_ns": elapsed})
        finally:
            model.close()
    print(json.dumps({"affinity": sorted(os.sched_getaffinity(0)), "samples": samples}, indent=2) + "\n", end="")


if __name__ == "__main__":
    main()

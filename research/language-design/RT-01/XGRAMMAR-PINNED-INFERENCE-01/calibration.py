"""Check known-good native tokenizer paths without supplying them to generation."""
import argparse
import ast
import json
from pathlib import Path
import runpy
import tempfile

import xgrammar as xgr

from run import CASES, ORACLE, STOPS, Model, initial_body, load_pinned, prompt, schema


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, required=True)
    args = parser.parse_args()
    data = json.loads(load_pinned(CASES))
    with tempfile.TemporaryDirectory(prefix="xgrammar-known-native-") as scratch:
        directory = Path(scratch)
        oracle = directory / "oracle.py"
        oracle.write_bytes(load_pinned(ORACLE))
        independent = runpy.run_path(str(oracle))
        model = Model(directory, args.assets.resolve())
        try:
            vocabulary = [model.piece(-1, token) if token not in STOPS else b"" for token in range(model.size)]
            tok = xgr.TokenizerInfo(vocabulary, xgr.VocabType.RAW, stop_token_ids=list(STOPS))
            compiler = xgr.GrammarCompiler(tok, max_threads=1, cache_enabled=False)
            results = {}
            for task in data["tasks"]:
                state = task["initial"]
                stages = []
                for step in task["steps"]:
                    state = state | step["changes"]
                    stages.append({"binding": state["binding"], "source": initial_body(state)})
                subject = task["id"]
                plain = {"task": subject, "profile": "infix/1", "stages": stages}
                alternatives = [plain, plain | {"stages": [
                    row | {"source": ast.unparse(ast.parse(row["source"], mode="eval"))} for row in stages
                ]}]
                variants = [json.dumps(row, separators=(",", ":")) for row in alternatives]
                body = min(variants, key=lambda text: len(model.encode(text)))
                available = min(144, model.context - len(model.encode(prompt(task))) + 1)
                path = model.encode(body)
                assert path[0] == 1
                decoded = b"".join(model.piece(previous, token)
                                   for previous, token in zip(path, path[1:]))
                assert decoded.decode() == body
                # The live reply's previous token is a real instruction token, not BOS.
                # Optional leading space in the encoded standalone path is legal.
                grammar = compiler.compile_json_schema(schema(subject), strict_mode=True)
                matcher = xgr.GrammarMatcher(grammar)
                proposed = list(path[1:])
                # Standalone llama2.c encoding inserts a SentencePiece dummy
                # prefix. In a continuation BOS does not strip that space.
                first = model.piece(-1, proposed[0])
                if first.startswith(b" "):
                    raw_ids = {}
                    for token, piece in enumerate(vocabulary):
                        if len(piece) == 1 and token not in STOPS:
                            raw_ids.setdefault(piece[0], token)
                    proposed = [raw_ids[byte] for byte in first[1:]] + proposed[1:]
                assert b"".join(model.piece(-1, token) for token in proposed) == body.encode()
                for position, token in enumerate([*proposed, 2]):
                    assert matcher.accept_token(token), (position, token, model.piece(-1, token))
                assert matcher.is_terminated()
                assert independent["semantic"](subject, independent["parse"](body), {subject: task},
                                                data["integer_inputs"]) == "accepted"
                results[subject] = {"known_good_native_path_admitted": True,
                                    "tokens_including_eos": len(proposed) + 1, "independent": "accepted",
                                    "effective_budget": available, "fits_budget": len(proposed) + 1 <= available}
            return results
        finally:
            model.close()


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))

"""Check a registered valid current plan can fit each actual LMQL query."""
import argparse
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

ROSTER = json.loads(Path(__file__).with_name("roster.json").read_bytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("ledgers", nargs="+", type=Path)
    args = parser.parse_args()
    sys.path.insert(0, str(args.source / "research/language-design/RT-01/LMQL-PINNED-ROSTER-01"))
    from native import Native, NativeTokenizer

    rows = {case["id"]: case for case in ROSTER["cases"]}
    results = []
    with TemporaryDirectory(prefix="lmql-known-fit-") as tmp:
        native = Native(Path(tmp), args.assets.resolve())
        tokenizer = NativeTokenizer(native)
        try:
            for ledger in args.ledgers:
                checked = {}
                model = json.loads(ledger.read_bytes())
                for out in model["attempts"]:
                    case = rows[out["context"]]
                    _, selection, revision, completion = out["query"].splitlines()
                    raw_prompt, raw_choices = selection.split(" where OP in ")
                    prompt = json.loads(raw_prompt).removesuffix("[OP]")
                    allowed = json.loads(raw_choices)
                    assert revision.endswith('where REV in ["r0", "r1"]') and completion == "return [OP, REV]"
                    known = next(op for op in case["roster"]["r1"] if op in allowed)
                    # Compose the same segments plus candidate first distinguishing byte,
                    # keeping BOS and one extra position for termination.
                    fragments = [prompt, known[:1], known[1:], " Revision: r", "1"]
                    tokens = [token for frag in fragments for token in tokenizer.encode(frag)]
                    bound = 1 + len(tokens) + 1
                    assert tokenizer.decode(tokens) == "".join(fragments)
                    assert bound <= 128
                    checked[f"{case['id']}-{out['arm']}"] = {"choice": [known, "r1"], "positions_with_termination": bound}
                assert len(checked) == 9
                results.append(checked)
        finally:
            native.api.research_close()
    print(json.dumps(results, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

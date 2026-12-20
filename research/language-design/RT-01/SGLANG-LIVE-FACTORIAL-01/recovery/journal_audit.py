"""Reconcile durable per-attempt journals with full factorial receipts."""
import argparse
from pathlib import Path
import json

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("journal", type=Path)
    args = parser.parse_args()

    captures = {}
    for line in args.journal.read_text().splitlines():
        item = json.loads(line)
        key = (item["case"], item["arm"], item["request"]["text"])
        assert key not in captures
        captures[key] = item
    evidence = json.loads(args.receipt.read_bytes())
    expected = set()
    for case, arms in evidence["records"].items():
        for arm, observation in arms.items():
            for request, row in zip(observation["issued"], observation["rows"], strict=True):
                key = (case, arm, request["text"])
                assert key not in expected
                expected.add(key)
                journal = captures[key]
                assert journal["request"] == request
                assert journal["row"] == {k: v for k, v in row.items() if k != "verdict"}
    assert expected == set(captures)
    print(json.dumps({"seed": evidence["seed"], "records_verified": len(expected),
                      "model_positions": sum(len(m["row"]["generated_ids_including_eos"])
                                             for m in captures.values())}, sort_keys=True))

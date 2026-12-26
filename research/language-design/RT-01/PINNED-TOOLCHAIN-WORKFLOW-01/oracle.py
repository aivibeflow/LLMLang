"""Out-of-process native ABI evaluation of a detached public pricing artifact."""
import argparse
import ctypes
from itertools import product
import json
from pathlib import Path


RULES = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


def expected(task, unit, quantity):
    rule = RULES[task]
    gross = unit * quantity
    if rule["kind"] == "line":
        return gross + rule["fee"]
    return gross - (rule["rebate"] if gross >= rule["from"] else 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task", choices=RULES)
    parser.add_argument("artifact", type=Path)
    args = parser.parse_args()
    loaded = ctypes.CDLL(str(args.artifact.resolve(strict=True)))
    quote = loaded.llmlang_c_quote
    quote.argtypes = ctypes.c_int64, ctypes.c_int64
    quote.restype = ctypes.c_int64
    calls, misses, first = 0, 0, None
    for u, q in product(range(2001), range(1, 21)):
        wanted, seen = expected(args.task, u, q), quote(u, q)
        calls += 1
        if seen != wanted:
            first = first or [u, q, wanted, seen]
            misses += 1
    print(json.dumps({"calls":calls, "mismatches":misses, "first_mismatch":first}, sort_keys=True))


if __name__ == "__main__":
    main()

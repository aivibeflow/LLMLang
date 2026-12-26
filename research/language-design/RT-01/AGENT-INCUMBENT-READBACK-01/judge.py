"""Isolated independent judge. Treat checked-in charged-index rows as literal oracle."""
import ctypes
import json
from pathlib import Path
import sys

def main():
    table, artifact, mode = sys.argv[1:]
    x = json.loads(table)
    image = ctypes.CDLL(str(Path(artifact).resolve()))
    quote = image.llmlang_c_quote
    quote.argtypes = [ctypes.c_int64]
    quote.restype = ctypes.c_int64
    paid = frozenset(x["charged"])
    expected = [i + (x[mode] if i in paid else 0) for i in range(21)]
    observed = [quote(i) for i in range(21)]
    print(json.dumps({"x":list(range(21)), "expected":expected, "observed":observed,
                      "mismatches":[i for i, (a, b) in enumerate(zip(expected, observed)) if a != b]}))

if __name__ == "__main__":
    main()

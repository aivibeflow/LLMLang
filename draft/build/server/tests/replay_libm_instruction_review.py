"""Check exported review queries with the independent Z3 CLI."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess


def claims(item):
    if isinstance(item, dict):
        if "smt_sha256" in item:
            yield item["smt_sha256"], item["negation"]
        for value in item.values():
            yield from claims(value)
    elif isinstance(item, list):
        for value in item:
            yield from claims(value)


def replay(directory):
    packet = Path(__file__).resolve().parents[3] / "reports/implementation-073-075-libm-instruction-review.json"
    checks = list(claims(json.loads(packet.read_text())))
    counts = Counter(answer for _, answer in checks)
    if counts != {"sat": 45, "unsat": 31}:
        raise ValueError(counts)
    seen = {}
    for digest, expected in checks:
        if digest not in seen:
            data = (directory / (digest + ".smt2")).read_bytes()
            if hashlib.sha256(data).hexdigest() != digest:
                raise ValueError("query digest mismatch " + digest)
            seen[digest] = subprocess.check_output(["z3", "-T:20", "-in"], input=data).decode().strip()
        if seen[digest] != expected:
            raise ValueError((digest, expected, seen[digest]))
    print(len(seen), "distinct queries matched", counts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    replay(parser.parse_args().directory)

"""Enforce the experimental three-axiom boundary after the exact historical comparison."""
import json
from pathlib import Path
import sys
from audit import STANDARD, PRIOR


def strict(rows):
    expected = list(json.loads(PRIOR.read_bytes())["theorems"])
    if [r["name"] for r in rows] != expected:
        raise ValueError("wrong subject roster")
    refused = {}
    for row in rows:
        names = row["axioms"]
        if not isinstance(names,list) or len(set(names)) != len(names):
            raise ValueError("invalid dependency roster")
        extra = set(names)-STANDARD
        if extra:
            refused[row["name"]] = len(extra)
    if refused:
        raise ValueError(f"unapproved dependencies by root {refused}")


if __name__=="__main__":
    strict([json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()])

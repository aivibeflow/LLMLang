"""Independent two-formula oracle. Never import the parser, runner or client."""

import copy
import hashlib
import json
from pathlib import Path
import re
import sys

from inputs import MODEL, PROOF, roster


def check(condition):
    if not condition:
        raise ValueError("observation mismatch")


def same(a, b):
    return json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True)


def oracle(case, route, request):
    name, variant = case.split("/")
    count = {"first": 2, "zip": 4}[name]
    wire = request["wire"]
    canonical = "\n".join(" ".join(line.split()) for line in
                          wire.split("\n", count.bit_length()-1))
    status = {"space": "invalid", "swap": "invalid", "missing": "invalid",
              "choice": "invalid", "short": "limit", "profile": "unsupported",
              "downgrade": "unsupported", "command": "unsupported", "oversize": "limit",
              "model": "sat", "wrong": "invalid", "partial": "invalid", "zero": "limit",
              "exact": "unsat"}.get(variant, "stale")
    if variant in ("command", "oversize"):
        canonical = canonical.split("\n(check-sat)")[0].removesuffix(" (check-sat)")
    pin = request["expected"]
    material = [PROOF, pin["language_version"], pin["language_component_registry_digest"], wire]
    key = hashlib.sha256(json.dumps(material, separators=(",", ":")).encode()).hexdigest()
    # The two original tails reduce to y & !y | !y & y and
    # !true | !(left = left) | left & right & false.
    if variant == "exact":
        check(request["payload"] == list(key.encode()) + [0]*count)
    if variant == "model":
        # Replacing only the first contradictory conjunct in first yields y.
        # Replacing the final false in zip yields left & right.
        check(request["payload"] == ({"yielded": True} if name == "first" else
                                     {"left_yields": True, "right_yields": True}))
    if route == "interrupt":
        status = "cancelled"
    result = {"status": status}
    if status in ("sat", "unsat"):
        result.update(key=key, canonical=canonical, rows=count if status == "unsat" else 1,
                      evidence=MODEL if status == "sat" else PROOF)
    if route == "cli":
        return dict(stdout=json.dumps(result)+"\n", stderr="", exit=int(len(result) == 1))
    polls = {"short": count, "choice": count, "model": 2, "wrong": 1,
             "zero": 1, "exact": count+1}.get(variant, 0)
    return dict(response=result, canonical=canonical, polls=2 if route == "interrupt" else polls)


def verify(records, sha):
    check(re.fullmatch("[a-f0-9]{40}", sha))
    expected = [(case, route, data) for case, data in roster()
                for route in (("cli", "typed", "interrupt") if case.endswith("/exact")
                              else ("cli", "typed"))]
    check(len(records) == len(expected) == 82)
    cap = records[0]["capability"]
    declared = {"profile": "sequence-bool/v1", "evidence": [PROOF, MODEL],
                "commands": ["declare-const", "assert"], "max_bytes": 8192,
                "max_variables": 8, "max_assertions": 256, "max_depth": 64, "max_rows": 256}
    check(type(cap["ns"]) is int and cap["ns"] > 0)
    check(same(cap, dict(stdout=json.dumps(declared)+"\n", stderr="", exit=0,
                         typed=declared, ns=cap["ns"])))
    for row, (case, route, data) in zip(records, expected):
        check(same(row["capability"], cap))
        check(set(row) == {"case", "capability", "route", "request", "sha", "python", "ns", "raw"})
        check((row["case"], row["route"], row["sha"]) == (case, route, sha))
        check(row["python"] == "3.12.16" and type(row["ns"]) is int and row["ns"] > 0)
        check(same(row["request"], data))
        check(same(row["raw"], oracle(case, route, data)))


def main(sha, path):
    records = [json.loads(line) for line in Path(path).read_text().splitlines()]
    verify(records, sha)
    changed = copy.deepcopy(records)
    changed[1]["raw"]["response"]["status"] = "sat"
    wrong = copy.deepcopy(records)
    wrong[0]["request"]["subject"]["run_id"] = "f"*64
    for attack in (records[1:], records[:1]+records, records[::-1], changed, wrong,
                   [dict(records[0], sha="0"*40)] + records[1:]):
        try:
            verify(attack, sha)
        except ValueError:
            continue
        raise ValueError("audit accepted altered evidence")
    print(len(records), "attempts,", records[0]["capability"]["ns"] + sum(row["ns"] for row in records), "ns")


if __name__ == "__main__":
    main(*sys.argv[1:])

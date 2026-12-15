"""Check a decreasing interval for two exact historical binary-search bodies."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess


PACKAGE = Path(__file__).resolve().parents[3] / "packages" / "bootstrap_spg_framing"
COMPARE = "9923e5d411d550274da51ad6103e2cfb84d7798761e446739cbd85813401cdda"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
SEARCHES = (
    ("39f16c96899a3bc4e62b6244e69dcf4cc3a2b264e86d516ed3d883c6cb0c23fa",
     "cf619bbbbd1365107a3ce1b5c8f751010bc801e1ae9e4c0cd720af6b4e5b9c8f", 64, 64),
    ("9e616d9252f2494f1b2561072b6d384566c9d45d00009c8f4485ffb5883c0eb8",
     "99f9c5d546618f8bd6c8b8a9f0cb3614f92e00abb6fd1b5475f183b7849ca490", 41, 32),
)


def prove(z3, stride, width):
    program = f"""
(set-logic QF_LIA)
(declare-const bytes Int)
(declare-const low Int)
(declare-const high Int)
(define-fun span () Int (- high low))
(define-fun mid () Int (+ low (div span 2)))
(define-fun base () Int (* mid {stride}))
(assert (and (<= 0 bytes) (<= bytes 18446744073709551615)
             (<= 0 low) (< low high) (<= high (div bytes {stride}))))
"""
    goals = {
        "midpoint": "(and (<= low mid) (< mid high))",
        "compared_slice": f"(and (<= 0 base) (<= (+ base {width}) bytes))",
        "whole_record": f"(<= (+ base {stride}) bytes)",
        "advance_low": "(and (<= low (+ mid 1)) (<= (+ mid 1) high) (< (- high (+ mid 1)) span))",
        "decrease_high": "(and (<= low mid) (<= mid high) (< (- mid low) span))",
    }
    for goal in goals.values():
        program += f"(push) (assert (not {goal})) (check-sat) (pop)\n"
    # The invariant must exclude out-of-buffer reads. Removing the bound
    # on high should produce a counterexample to that same goal.
    weak = program.replace(f" (<= high (div bytes {stride}))", "")
    for script, expected in ((program, ["unsat"] * len(goals)),
                             (weak.split("(push)", 1)[0] +
                              f"(assert (> (+ base {stride}) bytes)) (check-sat)\n", ["sat"])):
        checked = subprocess.run([z3, "-in"], input=script, capture_output=True, text=True, timeout=10, check=True)
        assert checked.stdout.splitlines() == expected and checked.stderr == "", checked
    return sorted(goals)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--z3", default=os.environ.get("Z3", "z3"))
    parser.add_argument("--package", type=Path, default=PACKAGE)
    args = parser.parse_args()
    rows = {row["implHash"]: row for row in json.loads((args.package / "functions.json").read_text())}
    io = {row["functionSignatureHash"]: row["functionSignatureContent"]
          for row in json.loads((args.package / "function_signatures.json").read_text())}
    assert io[rows[COMPARE]["functionSignatureHash"]] == "(left: ByteSlice, right: ByteSlice) -> I32"
    assert rows[COMPARE]["providedContractHash"] == CONTRACT
    evidence = {}
    for implementation, sha, stride, width in SEARCHES:
        row = rows[implementation]
        text = row["canonicalBody"]
        assert hashlib.sha256(text.encode()).hexdigest() == sha
        assert f'call("{COMPARE}", "{CONTRACT}"' in text
        assert row["providedContractHash"] == CONTRACT
        evidence[implementation] = {"source_sha256": sha, "stride": stride, "compared_bytes": width,
                                    "goals": prove(args.z3, stride, width)}
    print(json.dumps(evidence, sort_keys=True))


if __name__ == "__main__":
    main()

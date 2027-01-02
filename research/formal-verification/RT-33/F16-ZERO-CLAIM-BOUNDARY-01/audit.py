"""Check exact F16 term projections, zero countermodels and every native output word."""

import argparse
from gzip import decompress
import hashlib
import json
from pathlib import Path
import struct
import subprocess


WORDS = (0, 1, 2, 0x3ff, 0x400, 0x401, 0x3555, 0x3c00, 0x3c01, 0x4000,
         0x7bff, 0x7c00, 0x7c01, 0x7dff, 0x7e00, 0x7fff,
         0x8000, 0x8001, 0x83ff, 0x8400, 0xbc00, 0xfbff, 0xfc00, 0xfc01, 0xffff)
EXPECTED = {
    "reference": ("sat", "unsat", "sat", "unsat", "unsat"),
    "lost_sign": ("sat", "sat", "sat", "unsat", "unsat"),
    "restricted": ("sat", "unsat", "sat", "unsat", "unsat"),
    "broadened_public": ("sat", "unsat", "sat", "sat", "sat"),
}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def exact_binary64(word):
    """Construct the corresponding exact binary64 word from a binary16 encoding."""
    sign = (word >> 15) << 63
    exponent = (word >> 10) & 31
    fraction = word & 1023
    if exponent == 31:
        return sign | (0x7ff8_0000_0000_0000 if fraction else 0x7ff0_0000_0000_0000)
    if exponent:
        return sign | ((exponent + 1008) << 52) | (fraction << 42)
    if fraction:
        leading = fraction.bit_length() - 1
        return sign | ((999 + leading) << 52) | ((fraction - (1 << leading)) << (52 - leading))
    return sign


def query(z3, exact, extra=None):
    assert exact.endswith("(check-sat)\n")
    if extra:
        exact = exact.removesuffix("(check-sat)\n") + f"(assert {extra})\n(check-sat)\n"
    result = subprocess.run([z3, "-in", "-smt2"], text=True, input=exact,
                            capture_output=True, timeout=18, check=True)
    assert not result.stderr and result.stdout in ("sat\n", "unsat\n")
    return result.stdout.strip()


def pinned_terms(z3, exact, should_fail):
    assert "(declare-const v0 (_ BitVec 16))" in exact or "(define-fun v0 () (_ BitVec 16) (_ bv32768 16))" in exact
    base = exact.removesuffix("(check-sat)\n")
    controls = []
    for bits in WORDS:
        controls.append(f"(push 1)\n(assert (= v0 #x{bits:04x}))\n(check-sat)\n(pop 1)\n")
    reply = subprocess.run([z3, "-in", "-smt2"], text=True, input=base + "".join(controls),
                           capture_output=True, timeout=30, check=True)
    outcomes = reply.stdout.splitlines()
    assert not reply.stderr and outcomes == ["sat" if should_fail and bits == 0x8000 else "unsat" for bits in WORDS]
    return dict(zip((f"{bits:#06x}" for bits in WORDS), outcomes, strict=True))


def artifacts(label, rows, directory):
    allowed = [i for i in range(65536) if not (label == "restricted" and i == 0x8000)]
    decoded = []
    for row in rows:
        raw = decompress((directory / row["stream_file"]).read_bytes())
        assert len(raw) == 8*len(allowed) and sha(raw) == row["stream_sha256"]
        for word, (actual,) in zip(allowed, struct.iter_unpack("<Q", raw), strict=True):
            expected = exact_binary64(word)
            assert actual == expected, (label, row["optimization"], hex(word), hex(actual), hex(expected))
        decoded.append({"mode": row["optimization"], "verified_outputs": len(allowed), "stream_sha256": sha(raw)})
    if decoded:
        assert len(decoded) == 2 and decoded[0]["stream_sha256"] == decoded[1]["stream_sha256"]
    return decoded


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("raw", "z3", "streams"):
        cli.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    args = cli.parse_args()
    raw = args.raw.read_bytes()
    capture = json.loads(raw)
    assert sha(args.z3.read_bytes()) == capture["pins"]["z3"]
    cases = capture["cases"]
    scoped, broader = cases["restricted"], cases["broadened_public"]
    assert scoped["source"] == broader["source"]
    assert scoped["ids"]["widen"] == broader["ids"]["widen"] and scoped["ids"]["widen_api"] != broader["ids"]["widen_api"]
    assert scoped["queries"][:2] == broader["queries"][:2]
    assert scoped["obligations"][0]["status"] == broader["obligations"][0]["status"] == "VERIFIED"
    assert scoped["obligations"][0]["obligation"]["caller_impl_hash"] == broader["obligations"][0]["obligation"]["caller_impl_hash"]
    assert scoped["obligations"][0]["obligation"]["verification_context_hash"] != broader["obligations"][0]["obligation"]["verification_context_hash"]
    assert scoped["obligations"][1] != broader["obligations"][1]
    source_failure = cases["lost_sign"]["checks"]["body_conformance"]["counterexample"]
    assert source_failure == {"value": {"type": "F16", "bits": "0x8000"}, "result": {"type": "F64", "bits": "0x0000000000000000"}}
    public_failure = broader["checks"]["public_refinement"]["counterexample"]
    assert public_failure == {"value": {"type": "F16", "bits": "0x8000"}}
    assert exact_binary64(0x8000) == 0x8000_0000_0000_0000
    assert exact_binary64(0x0000) == 0 and -0.0 == 0.0

    result = {}
    for label, case in cases.items():
        wires = case["queries"]
        assert tuple(query(args.z3, wire) for wire in wires) == EXPECTED[label]
        body = pinned_terms(args.z3, wires[1], label == "lost_sign")
        precondition = pinned_terms(args.z3, wires[4], True) if label == "broadened_public" else None
        if label in ("restricted", "broadened_public"):
            assert query(args.z3, wires[2], "(= v0 #x8000)") == "unsat"
        if label in ("lost_sign", "broadened_public"):
            target = wires[1 if label == "lost_sign" else 4]
            assert query(args.z3, target, "(not (= v0 #x8000))") == "unsat"
        result[label] = {"query_sha256": [sha(wire.encode()) for wire in wires], "verdicts": EXPECTED[label],
                         "body_probe": body, "refinement_precondition_probe": precondition,
                         "unsigned_word_oracle": artifacts(label, case["observations"], args.streams),
                         "excluding_negative_zero_in_failing_query": "unsat" if label in ("lost_sign", "broadened_public") else None}
    print(json.dumps({"capture_sha256": sha(raw), "audit_sha256": sha(Path(__file__).read_bytes()), "cases": result},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

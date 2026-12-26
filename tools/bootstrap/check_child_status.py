"""Independent bit-vector check of 0007's status decode and conditional load."""

import hashlib
import re


import z3 as z

from check_child_frame import CHECKS
from check_child_image import DRAFT


def check():
    path = DRAFT / "examples/0007-syscall-child/functions.json"
    assert (
        hashlib.sha256(path.read_bytes()).hexdigest()
        == "62ca6d07e4f42e1e6b1a62e3b3340bc9b382ce81cb5c5522e74bb6a89e225ab7"
    )
    contract = CHECKS["decode_status"][2]
    assert (
        hashlib.sha256(contract.encode()).hexdigest()
        == "b1203221b3ac8d1cc3d284feb4f0727092402567c7f8e357950c315f216465bd"
    )
    mask, shift, out = map(
        lambda s: int(s, 0),
        re.search(
            r"status & (0x\w+) != 0 .*?return \(\(status >> (\d+)\) & (0x\w+)\)", path.read_text()
        ).groups(),
    )
    status = z.BitVec("status", 32)

    # Positive matched pid. Lift the source to I64 before comparing.
    def source(bits):
        return z.If(status & mask != 0, z.BitVecVal(1, 64), z.SignExt(32, (status >> bits) & out))

    # From the pinned ensures. The signed extension plus 2^32 is in
    # [2^31,3*2^31-1], so division on this arm is unsigned and exact
    # integer quotient. None of the intermediate products overflow I64.
    word = z.SignExt(32, status) + 2**32
    decoded = z.If(
        word != z.UDiv(word, 128) * 128, z.BitVecVal(1, 64), z.UDiv(word, 256) - z.UDiv(word, 65536) * 256
    )

    def query(expect, *constraints):
        s = z.Solver()
        s.set(timeout=10000)
        s.add(*constraints)
        actual = s.check()
        assert actual == expect, (actual, constraints)

    query(z.unsat, z.Or(decoded != source(shift), decoded < 0, decoded > 255))
    query(z.sat, decoded != source(shift - 1))

    # One iteration with arbitrary prior storage. The caller consults
    # status only after a match. Retry must re-establish the wait invariant.
    pid, raw, attempt, reported, produced = z.Ints("pid raw attempt reported produced")
    released, same, pending = z.Bools("released same pending")
    domain = z.And(pid > 0, pid <= 2147483647, raw >= -4095, raw <= 2147483647, attempt >= 0)
    retry = raw == -4
    load = z.And(z.Not(retry), raw == pid)
    valid = z.And(produced == 4, reported == attempt, same)
    # Candidate obligations, never facts inferred from the catalog.
    match_post = z.Implies(raw == pid, valid)
    retry_post = z.Implies(retry, pending)
    query(z.unsat, domain, match_post, load, z.Not(valid))
    query(z.unsat, domain, released, retry_post, retry, z.Or(load, z.Not(pending), z.Not(released)))
    # Without each premise, demonstrate the gap at the exact edge.
    query(z.sat, domain, load, produced == 0)
    query(z.sat, domain, load, produced == 4, same, reported == attempt - 1, attempt > 0)
    query(z.sat, domain, retry, z.Not(pending))
    query(z.sat, domain, raw == -14, z.Not(load), z.Not(pending))
    query(z.sat, domain, raw == -14, z.Not(load), pending)
    print("I32 decode and conditional wait guards checked. Six counterexample controls passed.")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    check()

"""Interpret the frozen calculator source shape and independently evaluate its public process contract."""

from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import product
import json
import re

LOW, HIGH = -(1 << 63), (1 << 63) - 1
HASH = "ea11f36438314ad19f5d00dd3e82e19c65682cd277c42a623f1e6be1a00c21d8"
EXTERNAL = ("stdlib :: io :: stdin", "stdlib :: io :: read", "stdlib::position(chunk",
            "stdlib::checked_mul", "stdlib::checked_sub", "stdlib::checked_add",
            "stdlib::unsigned_abs", "stdlib :: io :: stdout", "stdlib :: io :: stderr", "stdlib :: io :: write_all")


def checked_result(op, a, b, truncate):
    """Apply the checked helper semantics using the supplied truncation interpreter."""
    if op == b"+":
        value = a + b
    elif op == b"-":
        value = a - b
    elif op == b"*":
        value = a * b
    elif b:
        value = truncate(a, b)
    else:
        return "DivisionByZero", None
    return ("Ok", value) if LOW <= value <= HIGH else ("ArithmeticOverflow", None)


def public_number(raw):
    """Decode an ASCII I64 token without a cap on redundant leading zeros."""
    if re.fullmatch(rb"[+-]?[0-9]+", raw) is None:
        return None
    negative = raw.startswith(b"-")
    digits = raw.lstrip(b"+-").lstrip(b"0")
    if len(digits) > 19:
        return None
    value = int(digits or b"0")
    value = -value if negative else value
    return value if LOW <= value <= HIGH else None


def prefix_number(raw):
    """Model the stored entry's checked signed digit accumulation."""
    negative = raw.startswith(b"-")
    digits = raw[1:] if raw[:1] in (b"-", b"+") else raw
    if not digits:
        return None
    value = 0
    for byte in digits:
        if not 48 <= byte <= 57:
            return None
        prefix = 10 * value
        value = prefix - (byte - 48) if negative else prefix + (byte - 48)
        if not LOW <= prefix <= HIGH or not LOW <= value <= HIGH:
            return None
    return value


def public_helper(op, a, b):
    """Compute exact mathematical results with a rational reference quotient."""
    return checked_result(op, a, b, lambda x, y: int(Fraction(x, y)))


def decoded_helper(op, a, b):
    """Use the source-profile sign rule for checked signed division."""
    return checked_result(op, a, b, lambda x, y: (abs(x) // abs(y)) * (-1 if (x < 0) != (y < 0) else 1))


def output(kind, value=None):
    """Represent process bytes exactly with JSON-compatible ASCII values."""
    if kind == "Ok":
        return 0, f"{value}\n", ""
    errors = {"Malformed": "invalid input", "ArithmeticOverflow": "arithmetic overflow",
              "DivisionByZero": "division by zero"}
    return 1, "", errors[kind] + "\n"


def public(stream):
    """Observe the public first-record parser independently of how it is delivered."""
    record = stream.split(b"\n", 1)[0].strip(b" \t\r")
    tokens = re.split(rb"[ \t\r]+", record)
    if len(tokens) != 3 or tokens[1] not in (b"+", b"-", b"*", b"/"):
        return output("Malformed")
    a, b = public_number(tokens[0]), public_number(tokens[2])
    if a is None or b is None:
        return output("Malformed")
    return output(*public_helper(tokens[1], a, b))


def interpreted(chunks):
    """Interpret the stored read loop and signed parser under the declared successful I/O profile."""
    saved = b""
    for fragment in chunks:
        if fragment is None:
            continue
        end = fragment.find(b"\n")
        saved += fragment if end < 0 else fragment[:end]
        if end >= 0:
            break
    words, current = [], bytearray()
    for byte in saved + b" ":
        if byte in (32, 9, 13):
            if current:
                words.append(bytes(current))
                current.clear()
        else:
            current.append(byte)
    if len(words) != 3:
        return output("Malformed")
    left, op, right = words
    a, b = prefix_number(left), prefix_number(right)
    if a is None or b is None or op not in (b"+", b"-", b"*", b"/"):
        return output("Malformed")
    return output(*decoded_helper(op, a, b))


def calculator(path):
    """Check opaque call identities, direct arithmetic and exact process-level alternatives."""
    raw = path.read_bytes()
    assert sha256(raw).hexdigest() == HASH
    rows = json.loads(raw)
    entry = max(rows, key=lambda row: len(row["canonicalBody"]))
    code = entry["canonicalBody"]
    assert len(rows) == 5 and all(fragment in code for fragment in EXTERNAL)
    roster = {row["implHash"]: row for row in rows if row != entry}
    calls = {}
    for op, identifier, provision in re.findall(r'b"([+*/-])" => call \("([0-9a-f]{64})" , "([0-9a-f]{64})"', code):
        row = roster[identifier]
        assert row["providedContractHash"] == provision and row["canonicalBody"] == f"{{ return left {op} right; }}"
        calls[op] = {"implementation": identifier, "required_contract": provision,
                     "signature": row["functionSignatureHash"]}
    assert set(calls) == {"+", "-", "*", "/"} and len(roster) == 4
    arithmetic = (LOW, LOW + 1, -(1 << 32), -19, -3, -1, 0, 1, 2, 3, 19, 1 << 32, HIGH - 1, HIGH)
    counts = Counter()
    for op, a, b in product((b"+", b"-", b"*", b"/"), arithmetic, arithmetic):
        observation = public_helper(op, a, b)
        assert observation == decoded_helper(op, a, b)
        counts["helper_" + observation[0]] += 1
    tokens = (b"0", b"+0", b"-0", b"07", b"+27", b"-27", str(LOW).encode(),
              str(HIGH).encode(), str(LOW - 1).encode(), str(HIGH + 1).encode(), b"0" * 40 + b"3",
              b"--1", b"xyz", b"", b"1\v2", b"\xff")
    operators = (b"+", b"-", b"*", b"/", b"//", b"+1", b"")
    separators = (b" ", b"\t", b" \r\t ")
    for left, op, right, sep in product(tokens, operators, tokens, separators):
        stream = sep.join((left, op, right))
        for terminal in (b"", b"\n27 / 4\n"):
            supplied = b"\r " + stream + b"\t" + terminal
            expected = public(supplied)
            counts["streams"] += 1
            at = len(supplied) // 2
            cuts = ((supplied,), (supplied[:at], None, supplied[at:]), tuple(bytes([value]) for value in supplied))
            for partition in cuts:
                assert interpreted(partition) == expected
                counts["partitioned_observations"] += 1
    many_zeros = b"0" * 40 + b"3 + 1"
    negative_division = b"-27 / 4"
    assert public(many_zeros) == (0, "4\n", "") and public(negative_division) == (0, "-6\n", "")
    assert public(b"xyz / 0") == (1, "", "invalid input\n")
    return {"frozen_sha256": HASH, "calls": calls, "counts": counts,
            "witnesses": {"C1_leading_zeros": {"input": many_zeros.decode(), "required": public(many_zeros)},
                          "C3_floor": {"input": negative_division.decode(), "required": public(negative_division),
                                       "supplied": [0, "-7\n", ""]},
                          "C4_failure_stdout": {"input": "1 / 0", "required": public(b"1 / 0"),
                                                "permitted": [1, "unrelated text\n", "division by zero\n"]}},
            "supplied_clauses": {"C1": "unjustified digit cap", "C2": "aligned",
                                 "C3": "wrong negative rounding", "C4": "unconstrained failure stdout",
                                 "C5": "inherits incomplete output frame"}}

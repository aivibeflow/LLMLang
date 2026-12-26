#!/usr/bin/env python3
"""Generate the core float equivalence vectors for task 018 increment 1.

The script computes every expected value with exact rational arithmetic
(`fractions.Fraction`) and an independent round-to-nearest-even engine, so
the expectations share no code with the Rust oracle, the canonical AST
library or the native runtime. The generated JSON is committed and read by
the server's float oracle tests:

    python3 draft/build/server/tests/float_equivalence_vectors.py
    # writes draft/build/server/tests/fixtures/float_equivalence_core.json

Vector coverage: signed zeros, subnormals and their boundaries, one-ulp
neighbors, powers of two, exact rounding midpoints (including the F16 65520,
F8E5M2 61440 and F8E4M3FN 448/464 overflow ties), signed infinities,
canonical and payload NaNs, F80 canonical word pairs with the integer-bit
rule, and the word/bit operation families. The expected values carry the
lang.md observation classes: computed F32/F64 NaNs are recorded as the
quiet-NaN class, every other NaN is the format's canonical pattern.
"""

import datetime
import json
import subprocess
from fractions import Fraction
from pathlib import Path

# The independent format table: fraction+1 precision, exponent widths, the
# normal exponent range and the overflow rule.
FORMATS = {
    "F16": dict(precision=11, exponent_bits=5, emin=-14, emax=15, bias=15, overflow_nan=False, width=16),
    "F32": dict(precision=24, exponent_bits=8, emin=-126, emax=127, bias=127, overflow_nan=False, width=32),
    "F64": dict(precision=53, exponent_bits=11, emin=-1022, emax=1023, bias=1023, overflow_nan=False, width=64),
    "F80": dict(precision=64, exponent_bits=15, emin=-16382, emax=16383, bias=16383, overflow_nan=False, width=80),
    "F8E4M3FN": dict(precision=4, exponent_bits=4, emin=-6, emax=8, bias=7, overflow_nan=True, width=8),
    "F8E5M2": dict(precision=3, exponent_bits=5, emin=-14, emax=15, bias=15, overflow_nan=False, width=8),
}

CANONICAL_NAN = {
    "F16": 0x7E00,
    "F32": 0x7FC00000,
    "F64": 0x7FF8000000000000,
    "F8E4M3FN": 0x7F,
    "F8E5M2": 0x7E,
}

WORDS_PER_FLOAT = {"F16": "U16", "F32": "U32", "F64": "U64", "F8E4M3FN": "U8", "F8E5M2": "U8"}
WORD_WIDTHS = {"U8": 8, "U16": 16, "U32": 32, "U64": 64, "I8": 8, "I16": 16, "I32": 32, "I64": 64, "U128": 128}

# ---------------------------------------------------------------------------
# Exact decode / encode
# ---------------------------------------------------------------------------


def decode(fmt, word):
    """Decode compact-format bits into (class, sign, exact Fraction)."""
    f = FORMATS[fmt]
    width = f["width"]
    sign = bool(word >> (width - 1))
    exp_mask = (1 << f["exponent_bits"]) - 1
    frac_mask = (1 << (f["precision"] - 1)) - 1
    exponent = (word >> (f["precision"] - 1)) & exp_mask
    fraction = word & frac_mask
    if exponent == 0:
        if fraction == 0:
            return ("zero", sign, Fraction(0))
        return ("finite", sign, Fraction(fraction, 1) * power_of_two(f["emin"] - (f["precision"] - 1)))
    if exponent == exp_mask:
        if fmt == "F8E4M3FN":
            if fraction == frac_mask:
                return ("nan", sign, None)
            return ("finite", sign, Fraction(fraction | frac_mask + 1, 1) * power_of_two(f["emax"] - (f["precision"] - 1)))
        if fraction == 0:
            return ("inf", sign, None)
        return ("nan", sign, None)
    significand = fraction | (frac_mask + 1)
    return ("finite", sign, Fraction(significand, 1) * power_of_two(exponent - f["bias"] - (f["precision"] - 1)))


def power_of_two(exponent):
    result = Fraction(1)
    if exponent >= 0:
        return result * (1 << exponent)
    return result / (1 << -exponent)


def f80_decode(sign_exponent, significand):
    sign = bool(sign_exponent & 0x8000)
    biased = sign_exponent & 0x7FFF
    integer_bit = 1 << 63
    assert ((biased != 0) == bool(significand & integer_bit)), "vector F80 operands stay canonical"
    if biased == 0:
        if significand == 0:
            return ("zero", sign, Fraction(0))
        return ("finite", sign, Fraction(significand, 1) * power_of_two(1 - 16383 - 63))
    if biased == 0x7FFF:
        if significand == integer_bit:
            return ("inf", sign, None)
        return ("nan", sign, None)
    return ("finite", sign, Fraction(significand, 1) * power_of_two(biased - 16383 - 63))


def f80_encode(sign, value):
    if value == 0:
        return (0x8000 if sign else 0, 0)
    e = floor_log2(value)
    if e > 16383:
        raise OverflowError("F80 overflow is outside defined cast semantics")
    e = max(e, -16382)
    scaled = value * power_of_two(63 - e)
    k, remainder = rounded_integer(scaled)
    if k >> 64:
        # The rounding crossed into the next binade.
        e += 1
        k >>= 1
    if e > 16383:
        raise OverflowError("F80 overflow is outside defined cast semantics")
    field = 0 if k < (1 << 63) else e + 16383
    return ((0x8000 if sign else 0) | field, k)


def floor_log2(value):
    """Exact floor of log2 of a positive Fraction; the bit-length estimate
    sits within one step of the answer, so a bounded correction follows."""
    e = value.numerator.bit_length() - value.denominator.bit_length()
    if shifted_two(e) > value:
        e -= 1
    elif shifted_two(e + 1) <= value:
        e += 1
    return e


def shifted_two(exponent):
    return Fraction(1 << exponent) if exponent >= 0 else Fraction(1, 1 << -exponent)


def rounded_integer(value):
    """Round a Fraction to an integer, ties to even; returns (k, fraction)."""
    k = value.numerator // value.denominator
    remainder = value - k
    twice = remainder * 2
    if twice > 1 or (twice == 1 and k % 2 == 1):
        k += 1
        remainder = value - k
    return k, remainder


def round_to_grid(fmt, value):
    """Exact round-to-nearest-even of one positive magnitude; returns
    ('value', exponent, significand) | 'inf' | 'nan'."""
    e = floor_log2(value)
    f = FORMATS[fmt]
    if e > f["emax"]:
        return ("nan" if f["overflow_nan"] else "inf", None, None)
    e = max(e, f["emin"])
    scaled = value * power_of_two(f["precision"] - 1 - e)
    k, _ = rounded_integer(scaled)
    if k >> f["precision"]:
        e += 1
        k >>= 1
    if e > f["emax"]:
        return ("nan" if f["overflow_nan"] else "inf", None, None)
    if f["overflow_nan"] and e == f["emax"] and k == (1 << f["precision"]) - 1:
        return ("nan", None, None)
    return ("value", e, k)


def encode_compact(fmt, sign, value):
    """Encode one exact signed magnitude into canonical compact bits."""
    f = FORMATS[fmt]
    if value == 0:
        return (1 << (f["width"] - 1)) if sign else 0
    kind, e, k = round_to_grid(fmt, abs(value))
    if kind == "nan":
        return CANONICAL_NAN[fmt]
    if kind == "inf":
        bits = ((1 << f["exponent_bits"]) - 1) << (f["precision"] - 1)
        return bits | ((1 << (f["width"] - 1)) if sign else 0)
    if k < (1 << (f["precision"] - 1)):
        field, fraction = 0, k
    else:
        field, fraction = e + f["bias"], k - (1 << (f["precision"] - 1))
    bits = (field << (f["precision"] - 1)) | fraction
    return bits | ((1 << (f["width"] - 1)) if sign else 0)


# ---------------------------------------------------------------------------
# Operations
# ---------------------------------------------------------------------------


def combine_exact(operator, a, b):
    """Exact real result of the operation on exact rationals; raises
    ValueError for the invalid operations that produce NaN."""
    if operator == "add":
        return a + b
    if operator == "subtract":
        return a - b
    if operator == "multiply":
        return a * b
    if b == 0:
        raise ValueError("zero divisor")
    return a / b


def evaluate_compact(fmt, operator, a, b):
    """Evaluate one compact-format arithmetic vector; returns an expected
    dict (bits / nan / infinity)."""
    class_a, sign_a, value_a = decode(fmt, a)
    class_b, sign_b, value_b = decode(fmt, b)
    if class_a == "nan" or class_b == "nan":
        return nan_expected(fmt)
    negative = sign_a != sign_b
    if operator in ("add", "subtract"):
        if class_a == "inf" or class_b == "inf":
            left_sign = sign_a
            right_sign = (not sign_b) if (operator == "subtract" and class_b == "inf") else sign_b
            if class_a == "inf" and class_b == "inf" and left_sign != right_sign:
                return nan_expected(fmt)
            result_sign = left_sign if class_a == "inf" else right_sign
            return infinity_expected(fmt, result_sign)
        signed_a = -value_a if sign_a else value_a
        signed_b = -value_b if sign_b else value_b
        right = -signed_b if (operator == "subtract") else signed_b
        exact = signed_a + right
        if exact == 0:
            zero_operands = class_a == "zero" and class_b == "zero"
            result_sign = zero_operands and sign_a and sign_b
            if operator == "subtract" and zero_operands:
                result_sign = sign_a and not sign_b
            return zero_expected(fmt, result_sign)
        # The exact value carries its own sign once cancellation happened.
        return bits_expected(fmt, encode_compact(fmt, exact < 0, exact))
    if operator == "multiply":
        if class_a == "inf" or class_b == "inf":
            if class_a == "zero" or class_b == "zero":
                return nan_expected(fmt)
            return infinity_expected(fmt, negative)
        exact = value_a * value_b
        return bits_expected(fmt, encode_compact(fmt, negative, exact))
    assert operator == "divide"
    if class_a == "inf" and class_b == "inf":
        return nan_expected(fmt)
    if class_b == "inf":
        return zero_expected(fmt, negative)
    if class_a == "inf":
        return infinity_expected(fmt, negative)
    if value_b == 0:
        if value_a == 0:
            return nan_expected(fmt)
        return infinity_expected(fmt, negative)
    exact = value_a / value_b
    if exact == 0:
        return zero_expected(fmt, negative)
    return bits_expected(fmt, encode_compact(fmt, negative, exact))


def evaluate_f80(operator, a, b):
    class_a, sign_a, value_a = f80_decode(*a)
    class_b, sign_b, value_b = f80_decode(*b)
    if class_a == "nan" or class_b == "nan":
        return nan_expected("F80")
    negative = sign_a != sign_b
    if operator in ("add", "subtract"):
        if class_a == "inf" or class_b == "inf":
            right_sign = (not sign_b) if (operator == "subtract" and class_b == "inf") else sign_b
            if class_a == "inf" and class_b == "inf" and sign_a != right_sign:
                return nan_expected("F80")
            result_sign = sign_a if class_a == "inf" else right_sign
            return infinity_expected("F80", result_sign)
        signed_a = -value_a if sign_a else value_a
        signed_b = -value_b if sign_b else value_b
        right = -signed_b if operator == "subtract" else signed_b
        exact = signed_a + right
        if exact == 0:
            zero_operands = class_a == "zero" and class_b == "zero"
            result_sign = zero_operands and sign_a and sign_b
            if operator == "subtract" and zero_operands:
                result_sign = sign_a and not sign_b
            se, sig = f80_encode(False, Fraction(0))
            return bits_expected_f80(se | (0x8000 if result_sign else 0), sig)
        try:
            se, sig = f80_encode(exact < 0, abs(exact))
        except OverflowError:
            return infinity_expected("F80", exact < 0)
        return bits_expected_f80(se, sig)
    if operator == "multiply":
        if class_a == "inf" or class_b == "inf":
            if class_a == "zero" or class_b == "zero":
                return nan_expected("F80")
            return infinity_expected("F80", negative)
        exact = value_a * value_b
        try:
            se, sig = f80_encode(negative, abs(exact))
        except OverflowError:
            return infinity_expected("F80", negative)
        return bits_expected_f80(se, sig)
    assert operator == "divide"
    if class_a == "inf" and class_b == "inf":
        return nan_expected("F80")
    if class_b == "inf":
        se, sig = f80_encode(False, Fraction(0))
        return bits_expected_f80(se | (0x8000 if negative else 0), sig)
    if class_a == "inf":
        return infinity_expected("F80", negative)
    if value_b == 0:
        if value_a == 0:
            return nan_expected("F80")
        return infinity_expected("F80", negative)
    exact = value_a / value_b
    if exact == 0:
        se, sig = f80_encode(False, Fraction(0))
        return bits_expected_f80(se | (0x8000 if negative else 0), sig)
    try:
        se, sig = f80_encode(negative, abs(exact))
    except OverflowError:
        return infinity_expected("F80", negative)
    return bits_expected_f80(se, sig)


def nan_expected(fmt):
    if fmt in ("F32", "F64"):
        return {"kind": "nan", "class": "computed"}
    if fmt == "F80":
        return {"kind": "nan", "class": "canonical", "sign_exponent": "7fff",
                "significand": "c000000000000000"}
    return {"kind": "nan", "class": "canonical", "bits": hex_of(fmt, CANONICAL_NAN[fmt])}


def infinity_expected(fmt, sign):
    if fmt == "F80":
        return bits_expected_f80((0x8000 if sign else 0) | 0x7FFF, 1 << 63)
    f = FORMATS[fmt]
    bits = ((1 << f["exponent_bits"]) - 1) << (f["precision"] - 1)
    return {"kind": "infinity", "sign": "negative" if sign else "positive", "bits": hex_of(fmt, bits | ((1 << (f["width"] - 1)) if sign else 0))}


def zero_expected(fmt, sign):
    if fmt == "F80":
        return bits_expected_f80((0x8000 if sign else 0), 0)
    return bits_expected(fmt, (1 << (FORMATS[fmt]["width"] - 1)) if sign else 0)


def bits_expected(fmt, bits):
    return {"kind": "bits", "bits": hex_of(fmt, bits)}


def bits_expected_f80(se, sig):
    return {"kind": "bits", "sign_exponent": f"{se:04x}", "significand": f"{sig:016x}"}


def hex_of(fmt, bits):
    return f"{bits:0{(FORMATS[fmt]['width'] + 3) // 4}x}"


def cast_expected(source, target, bits):
    if source == "F80":
        class_, sign, value = f80_decode(*bits)
    else:
        class_, sign, value = decode(source, bits)
    if class_ == "nan":
        return nan_expected(target)
    if class_ == "inf":
        if FORMATS[target]["overflow_nan"]:
            return nan_expected(target)
        return infinity_expected(target, sign)
    if class_ == "zero":
        if target == "F80":
            se, sig = f80_encode(sign, Fraction(0))
            return bits_expected_f80(se, sig)
        return zero_expected(target, sign)
    if target == "F80":
        se, sig = f80_encode(sign, abs(value))
        return bits_expected_f80(se, sig)
    return bits_expected(target, encode_compact(target, sign, abs(value)))


POSITIVE_INFINITY = power_of_two(16384)
NEGATIVE_INFINITY = -POSITIVE_INFINITY


def compare_expected(fmt, operator, a, b):
    if fmt == "F80":
        class_a, sign_a, value_a = f80_decode(*a)
        class_b, sign_b, value_b = f80_decode(*b)
    else:
        class_a, sign_a, value_a = decode(fmt, a)
        class_b, sign_b, value_b = decode(fmt, b)
    if class_a == "nan" or class_b == "nan":
        result = operator == "ne"
    elif class_a == "zero" and class_b == "zero":
        result = {"eq": True, "ne": False, "lt": False, "gt": False}[operator]
    else:
        left = NEGATIVE_INFINITY if class_a == "inf" and sign_a else (
            POSITIVE_INFINITY if class_a == "inf" else (-value_a if sign_a else value_a)
        )
        right = NEGATIVE_INFINITY if class_b == "inf" and sign_b else (
            POSITIVE_INFINITY if class_b == "inf" else (-value_b if sign_b else value_b)
        )
        result = {"eq": left == right, "ne": left != right, "lt": left < right, "gt": left > right}[operator]
    return {"kind": "boolean", "value": bool(result)}


def negate_expected(fmt, bits):
    sign_bit = 1 << (FORMATS[fmt]["width"] - 1)
    if fmt == "F80":
        se, sig = bits
        return bits_expected_f80(se ^ 0x8000, sig)
    return bits_expected(fmt, bits ^ sign_bit)


# ---------------------------------------------------------------------------
# Vector assembly
# ---------------------------------------------------------------------------

vectors = []


def add(vector):
    vectors.append(vector)


def f80(se, sig):
    return (se, sig)


F16_VALUES = [
    0x0000, 0x8000, 0x0001, 0x0002, 0x03FF, 0x0400, 0x0401, 0x3800, 0x3BFF,
    0x3C00, 0x3C01, 0x3E00, 0x4000, 0x4200, 0x4E00, 0x5C00, 0x7BFF, 0x7C00,
    0xFC00, 0x7E00, 0x7E01, 0x3555, 0xC000, 0xBC00,
]

F16_PAIRS = [
    (0x3C00, 0x3C00), (0x3BFF, 0x3C01), (0x7BFF, 0x4E00), (0x7BFF, 0xFC00),
    (0x7C00, 0xFC00), (0x7C00, 0x7C00), (0x7E00, 0x3C00), (0x7E01, 0x3C00),
    (0x0000, 0x8000), (0x8000, 0x8000), (0x0000, 0x0000), (0x8000, 0x0000),
    (0x0000, 0x8000), (0x3C00, 0xBC00), (0x3C00, 0x0000), (0x8000, 0x0000),
    (0x0000, 0x0000), (0x7C00, 0x7C00), (0x0000, 0x7C00), (0x8000, 0x3C00),
    (0x3C01, 0x4000), (0x3C03, 0x4000), (0x03FF, 0x0001), (0x0400, 0x0001),
    (0x03FF, 0x4000), (0x4000, 0x4E00), (0x0001, 0x0001), (0x0001, 0x0002),
    (0x3C00, 0x1600), (0x3C00, 0x1000), (0x0001, 0x4000), (0x0400, 0x3800),
]

F32_VALUES = [
    0x00000000, 0x80000000, 0x00000001, 0x007FFFFF, 0x00800000, 0x3F000000,
    0x3F7FFFFF, 0x3F800000, 0x3F800001, 0x40000000, 0x42C80000, 0x4F000000,
    0x5F800000, 0x7F7FFFFF, 0x7F800000, 0xFF800000, 0x7FC00000, 0x7FC0E000,
    0xBF800000, 0xC0000000,
]

F32_PAIRS = [
    (0x3F800000, 0x3F800000), (0x3F7FFFFF, 0x3F800001), (0x7F7FFFFF, 0x3F800000),
    (0x7F7FFFFF, 0x3F800001), (0x7F800000, 0xFF800000), (0x7FC00000, 0x3F800000),
    (0x7FC0E000, 0x40000000), (0x00000000, 0x80000000), (0x80000000, 0x80000000),
    (0x3F800000, 0xBF800000), (0x3F800000, 0x00000000), (0x00000000, 0x00000000),
    (0x00000000, 0x7F800000), (0x3F800001, 0x40000000), (0x007FFFFF, 0x00000001),
    (0x00800000, 0x3F000000), (0x5F800000, 0x3F800000), (0x4F000000, 0x40000000),
    (0x7F800000, 0x7F800000), (0x00000001, 0x00000001),
]

F64_VALUES = [
    0x0000000000000000, 0x8000000000000000, 0x0000000000000001,
    0x000FFFFFFFFFFFFF, 0x0010000000000000, 0x3FE0000000000000,
    0x3FEFFFFFFFFFFFFF, 0x3FF0000000000000, 0x3FF0000000000001,
    0x4000000000000000, 0x4190000000000000, 0x4330000000000000,
    0x7FEFFFFFFFFFFFFF, 0x7FF0000000000000, 0xFFF0000000000000,
    0x7FF8000000000000, 0x7FF800DEAD000000, 0xBFF0000000000000,
    0xC000000000000000, 0x3FB999999999999A,
]

F64_PAIRS = [
    (0x3FF0000000000000, 0x3FF0000000000000), (0x3FEFFFFFFFFFFFFF, 0x3FF0000000000001),
    (0x7FEFFFFFFFFFFFFF, 0x3FF0000000000000), (0x7FF0000000000000, 0xFFF0000000000000),
    (0x7FF8000000000000, 0x3FF0000000000000), (0x7FF800DEAD000000, 0x4000000000000000),
    (0x0000000000000000, 0x8000000000000000), (0x3FF0000000000000, 0xBFF0000000000000),
    (0x3FF0000000000001, 0x4000000000000000), (0x000FFFFFFFFFFFFF, 0x0000000000000001),
    (0x0010000000000000, 0x3FE0000000000000), (0x4330000000000000, 0x4000000000000000),
    (0x7FF0000000000000, 0x7FF0000000000000), (0x0000000000000001, 0x0000000000000001),
    (0x3FB999999999999A, 0x3FF0000000000000), (0x3FE0000000000000, 0x4000000000000000),
]

F80_ONE = (0x3FFF, 0x8000000000000000)
F80_ZERO = (0x0000, 0x0000000000000000)
F80_NEG_ZERO = (0x8000, 0x0000000000000000)
F80_NEG_ONE = (0xBFFF, 0x8000000000000000)
F80_TWO = (0x4000, 0x8000000000000000)
F80_INF = (0x7FFF, 0x8000000000000000)
F80_NEG_INF = (0xFFFF, 0x8000000000000000)
F80_NAN = (0x7FFF, 0xC000000000000000)
F80_NAN_PAYLOAD = (0x7FFF, 0xFFFFFFFFFFFFFFFF)
F80_ONE_MINUS_ULP = (0x3FFE, 0xFFFFFFFFFFFFFFFF)
F80_ONE_PLUS_ULP = (0x3FFF, 0x8000000000000001)
F80_MIN_NORMAL = (0x0001, 0x8000000000000000)
F80_MIN_SUBNORMAL = (0x0000, 0x0000000000000001)
F80_MAX_SUBNORMAL = (0x0000, 0x7FFFFFFFFFFFFFFF)
F80_MAX = (0x7FFE, 0xFFFFFFFFFFFFFFFF)
F80_NEG_TWO = (0xC000, 0x8000000000000000)
F80_HALF = (0x3FFE, 0x8000000000000000)

F80_VALUES = [
    F80_ZERO, F80_NEG_ZERO, F80_MIN_SUBNORMAL, F80_MAX_SUBNORMAL,
    F80_MIN_NORMAL, F80_HALF, F80_ONE_MINUS_ULP, F80_ONE, F80_ONE_PLUS_ULP,
    F80_TWO, F80_NEG_ONE, F80_NEG_TWO, F80_MAX, F80_INF, F80_NEG_INF,
    F80_NAN, F80_NAN_PAYLOAD,
]

F80_PAIRS = [
    (F80_ONE, F80_ONE), (F80_ONE_MINUS_ULP, F80_ONE_PLUS_ULP), (F80_MAX, F80_ONE),
    (F80_INF, F80_NEG_INF), (F80_NAN, F80_ONE), (F80_NAN_PAYLOAD, F80_TWO),
    (F80_ZERO, F80_NEG_ZERO), (F80_NEG_ZERO, F80_NEG_ZERO), (F80_ONE, F80_NEG_ONE),
    (F80_ONE, F80_ZERO), (F80_ZERO, F80_ZERO), (F80_INF, F80_INF),
    (F80_ZERO, F80_INF), (F80_ONE_PLUS_ULP, F80_TWO), (F80_MIN_SUBNORMAL, F80_MIN_SUBNORMAL),
    (F80_MAX_SUBNORMAL, F80_MIN_SUBNORMAL), (F80_MIN_NORMAL, F80_HALF),
]

E4_VALUES = [0x00, 0x80, 0x01, 0x02, 0x07, 0x08, 0x38, 0x39, 0x46, 0x58,
             0x59, 0x5A, 0x77, 0x7E, 0x7F, 0xFF]

E4_PAIRS = [
    (0x7E, 0x58), (0x7E, 0x59), (0x7E, 0x5A), (0x38, 0x38), (0x00, 0x80),
    (0x80, 0x80), (0x7F, 0x38), (0xFF, 0x01), (0x01, 0x07), (0x08, 0x38),
    (0x7E, 0x38), (0x46, 0x38), (0x01, 0x01), (0x7E, 0xFF),
]

E5_VALUES = [0x00, 0x80, 0x01, 0x02, 0x07, 0x08, 0x3F, 0x40, 0x7B, 0x7C,
             0x7D, 0x7E, 0x7F, 0x6C, 0xFD, 0xBF]

E5_PAIRS = [
    (0x7B, 0x6C), (0x7B, 0x6D), (0x3F, 0x3F), (0x00, 0x80), (0x80, 0x80),
    (0x7E, 0x3F), (0x7F, 0x01), (0x01, 0x07), (0x08, 0x3F), (0x7B, 0x3F),
    (0x40, 0x40), (0x01, 0x01), (0x7B, 0x7C), (0x7C, 0x3F),
]

OPERATORS = ["add", "subtract", "multiply", "divide"]


def build_arithmetic():
    plan = [
        ("F16", F16_PAIRS), ("F32", F32_PAIRS), ("F64", F64_PAIRS),
        ("F8E4M3FN", E4_PAIRS), ("F8E5M2", E5_PAIRS),
    ]
    for fmt, pairs in plan:
        for index, (a, b) in enumerate(pairs):
            for operator in OPERATORS:
                add({
                    "id": f"arith-{fmt.lower()}-{operator}-{index:03d}",
                    "kind": "arithmetic", "format": fmt, "operator": operator,
                    "operands": [hex_of(fmt, a), hex_of(fmt, b)],
                    "expected": evaluate_compact(fmt, operator, a, b),
                })
    for index, (a, b) in enumerate(F80_PAIRS):
        for operator in OPERATORS:
            add({
                "id": f"arith-f80-{operator}-{index:03d}",
                "kind": "arithmetic", "format": "F80", "operator": operator,
                "operands": [
                    {"sign_exponent": f"{a[0]:04x}", "significand": f"{a[1]:016x}"},
                    {"sign_exponent": f"{b[0]:04x}", "significand": f"{b[1]:016x}"},
                ],
                "expected": evaluate_f80(operator, a, b),
            })


def build_negate():
    # The cast value sets span signed zeros, subnormals, one, the largest
    # finite magnitude, signed infinities and payload NaNs — exactly the
    # patterns whose sign flip must preserve every other bit.
    plan = [(fmt, CAST_VALUES[fmt]) for fmt in ["F16", "F32", "F64", "F8E4M3FN", "F8E5M2"]]
    for fmt, values in plan:
        for value in values:
            add({
                "id": f"neg-{fmt.lower()}-{value:04x}",
                "kind": "negate", "format": fmt,
                "operands": [hex_of(fmt, value)],
                "expected": negate_expected(fmt, value),
            })
    for se, sig in [F80_ONE, F80_ZERO, F80_NEG_ZERO, F80_INF, F80_NAN,
                    F80_NAN_PAYLOAD, F80_MIN_SUBNORMAL, F80_MAX, F80_HALF,
                    F80_NEG_ONE]:
        add({
            "id": f"neg-f80-{se:04x}{sig:016x}",
            "kind": "negate", "format": "F80",
            "operands": [{"sign_exponent": f"{se:04x}", "significand": f"{sig:016x}"}],
            "expected": negate_expected("F80", (se, sig)),
        })


CAST_VALUES = {
    "F16": [0x0000, 0x8000, 0x0001, 0x3C00, 0x67FF, 0x7C00, 0xFC00, 0x7E01],
    "F32": [0x00000000, 0x80000000, 0x00000001, 0x3F800000, 0x7F7FFFFF,
            0x7F800000, 0xFF800000, 0x7FC0E000],
    "F64": [0x0000000000000000, 0x8000000000000000, 0x0000000000000001,
            0x3FF0000000000000, 0x7FEFFFFFFFFFFFFF, 0x7FF0000000000000,
            0xFFF0000000000000, 0x7FF800DEAD000000],
    "F8E4M3FN": [0x00, 0x80, 0x01, 0x38, 0x7E, 0x7F, 0x08, 0xFF],
    "F8E5M2": [0x00, 0x80, 0x01, 0x3F, 0x7B, 0x7C, 0x7D, 0xFD],
}

F80_CAST_VALUES = [F80_ZERO, F80_NEG_ZERO, F80_MIN_SUBNORMAL, F80_ONE,
                   F80_MAX, F80_INF, F80_NEG_INF, F80_NAN_PAYLOAD]


def operand_json(fmt, bits):
    if fmt == "F80":
        return {"sign_exponent": f"{bits[0]:04x}", "significand": f"{bits[1]:016x}"}
    return hex_of(fmt, bits)


def build_casts():
    compact = [name for name in FORMATS if name != "F80"]
    for source in compact:
        for target in compact:
            if source == target:
                continue
            for value in CAST_VALUES[source]:
                add({
                    "id": f"cast-{source.lower()}-to-{target.lower()}-{value:016x}",
                    "kind": "cast", "source": source, "target": target,
                    "operands": [hex_of(source, value)],
                    "expected": cast_expected(source, target, value),
                })
    for source in compact:
        for value in CAST_VALUES[source]:
            add({
                "id": f"cast-{source.lower()}-to-f80-{value:016x}",
                "kind": "cast", "source": source, "target": "F80",
                "operands": [hex_of(source, value)],
                "expected": cast_expected(source, "F80", value),
            })
    for value in [F80_ZERO, F80_NEG_ZERO, F80_MIN_SUBNORMAL, F80_ONE,
                  F80_HALF, F80_INF, F80_NEG_INF, F80_NAN_PAYLOAD]:
        for target in compact:
            add({
                "id": f"cast-f80-to-{target.lower()}-{value[0]:04x}{value[1]:016x}",
                "kind": "cast", "source": "F80", "target": target,
                "operands": [operand_json("F80", value)],
                "expected": cast_expected("F80", target, value),
            })


COMPARE_PAIRS = {
    "one_two": ("one", "two"),
    "two_one": ("two", "one"),
    "one_one": ("one", "one"),
    "zeros": ("zero_plus", "zero_minus"),
    "inf_one": ("inf", "one"),
    "one_inf": ("one", "inf"),
    "nan_one": ("nan", "one"),
    "one_neg_inf": ("one", "neg_inf"),
}

ONE_BITS = {
    "F16": 0x3C00, "F32": 0x3F800000, "F64": 0x3FF0000000000000,
    "F8E4M3FN": 0x38, "F8E5M2": 0x3C,
}
TWO_BITS = {
    "F16": 0x4000, "F32": 0x40000000, "F64": 0x4000000000000000,
    "F8E4M3FN": 0x40, "F8E5M2": 0x40,
}


def compare_bits(fmt, token):
    if token == "zero_plus":
        return 0
    if token == "zero_minus":
        return 1 << (FORMATS[fmt]["width"] - 1)
    if token == "inf":
        return ((1 << FORMATS[fmt]["exponent_bits"]) - 1) << (FORMATS[fmt]["precision"] - 1)
    if token == "neg_inf":
        return (((1 << FORMATS[fmt]["exponent_bits"]) - 1) << (FORMATS[fmt]["precision"] - 1)) | (
            1 << (FORMATS[fmt]["width"] - 1)
        )
    if token == "nan":
        return CANONICAL_NAN[fmt]
    if token == "one":
        return ONE_BITS[fmt]
    if token == "two":
        return TWO_BITS[fmt]
    raise AssertionError(f"unknown compare token {token}")


def build_compares():
    # F8E4M3FN has no infinities: the infinity compare pairs would encode
    # finite magnitudes there, so only the finite and NaN pairs run.
    for fmt in ["F16", "F32", "F64", "F8E4M3FN", "F8E5M2"]:
        for name, (a, b) in COMPARE_PAIRS.items():
            if fmt == "F8E4M3FN" and name in ("inf_one", "one_neg_inf"):
                continue
            bits_a = compare_bits(fmt, a)
            bits_b = compare_bits(fmt, b)
            for operator in ["eq", "ne", "lt", "gt"]:
                add({
                    "id": f"cmp-{fmt.lower()}-{name}-{operator}",
                    "kind": "compare", "format": fmt, "operator": operator,
                    "operands": [hex_of(fmt, bits_a), hex_of(fmt, bits_b)],
                    "expected": compare_expected(fmt, operator, bits_a, bits_b),
                })
    f80_compare = [
        ("one_two", F80_ONE, F80_TWO), ("two_one", F80_TWO, F80_ONE),
        ("one_one", F80_ONE, F80_ONE), ("zeros", F80_ZERO, F80_NEG_ZERO),
        ("inf_one", F80_INF, F80_ONE), ("one_neg_inf", F80_ONE, F80_NEG_INF),
        ("nan_one", F80_NAN, F80_ONE),
    ]
    for name, a, b in f80_compare:
        for operator in ["eq", "ne", "lt", "gt"]:
            add({
                "id": f"cmp-f80-{name}-{operator}",
                "kind": "compare", "format": "F80", "operator": operator,
                "operands": [operand_json("F80", a), operand_json("F80", b)],
                "expected": compare_expected("F80", operator, a, b),
            })


def build_bits_roundtrip():
    plan = [(fmt, CAST_VALUES[fmt]) for fmt in ["F16", "F32", "F64", "F8E4M3FN", "F8E5M2"]]
    for fmt, values in plan:
        for value in values:
            word_ty = WORDS_PER_FLOAT[fmt]
            add({
                "id": f"tobits-{fmt.lower()}-{value:016x}",
                "kind": "to_bits", "format": fmt,
                "operands": [hex_of(fmt, value)],
                "expected": {"kind": "word", "ty": word_ty, "bits": f"{value:x}"},
            })
            add({
                "id": f"frombits-{fmt.lower()}-{value:016x}",
                "kind": "from_bits", "format": fmt,
                "operands": [f"{value:x}"],
                "expected": bits_expected(fmt, value),
            })


def build_f80_words():
    canonical = [
        F80_ZERO, F80_NEG_ZERO, F80_MIN_SUBNORMAL, F80_MAX_SUBNORMAL,
        F80_MIN_NORMAL, F80_ONE, F80_MAX, F80_INF, F80_NEG_INF, F80_NAN,
        F80_NAN_PAYLOAD, F80_HALF,
    ]
    for se, sig in canonical:
        add({
            "id": f"f80words-canonical-{se:04x}-{sig:016x}",
            "kind": "f80_words",
            "operands": [{"sign_exponent": f"{se:04x}", "significand": f"{sig:016x}"}],
            "expected": bits_expected_f80(se, sig),
        })
    for se, sig in [(0x0000, 0x8000000000000000), (0x0001, 0x4000000000000000),
                    (0x7FFE, 0x0000000000000001)]:
        add({
            "id": f"f80words-mismatch-{se:04x}-{sig:016x}",
            "kind": "f80_words",
            "operands": [{"sign_exponent": f"{se:04x}", "significand": f"{sig:016x}"}],
            "expected": bits_expected_f80(0x7FFF, 0xC000000000000000),
        })
    for se, sig in [F80_ONE, F80_NEG_TWO, F80_MAX, F80_MIN_SUBNORMAL, F80_NAN_PAYLOAD, F80_INF]:
        add({
            "id": f"f80se-{se:04x}-{sig:016x}",
            "kind": "f80_extract", "field": "sign_exponent",
            "operands": [operand_json("F80", (se, sig))],
            "expected": {"kind": "word", "ty": "U16", "bits": f"{se:x}"},
        })
        add({
            "id": f"f80sig-{se:04x}-{sig:016x}",
            "kind": "f80_extract", "field": "significand",
            "operands": [operand_json("F80", (se, sig))],
            "expected": {"kind": "word", "ty": "U64", "bits": f"{sig:x}"},
        })


F80_INTEGER_CASES = [
    ("I8", -128), ("I8", 127), ("I16", -32768), ("I16", 32767),
    ("I32", -2147483648), ("I32", 2147483647), ("I64", -9223372036854775808),
    ("I64", 9223372036854775807), ("U8", 255), ("U16", 65535),
    ("U32", 4294967295), ("U64", 18446744073709551615), ("Usize", 1),
    ("I32", 0), ("U64", 0), ("I64", -1),
]

INTEGER_TO_F80 = {}


def integer_to_f80(payload, value):
    """Exact F80 word pair of an in-range integer."""
    if value == 0:
        return (0, 0)
    sign = value < 0
    magnitude = abs(value)
    e = magnitude.bit_length() - 1
    significand = (magnitude << (63 - e)) & ((1 << 64) - 1)
    assert magnitude << (63 - e) < (1 << 64), "in-range integers widen exactly"
    field = e + 16383
    return ((0x8000 if sign else 0) | field, significand)


def build_f80_integers():
    for payload, value in F80_INTEGER_CASES:
        se, sig = integer_to_f80(payload, value)
        add({
            "id": f"f80fromint-{payload.lower()}-{value}",
            "kind": "f80_from_integer", "payload": payload,
            "operands": [{"ty": payload, "value": str(value)}],
            "expected": bits_expected_f80(se, sig),
        })
    checked_cases = [
        ("I32", F80_HALF, None), ("I32", F80_ONE, 1), ("I32", F80_NEG_ONE, -1),
        ("I32", F80_NAN, None), ("I32", F80_INF, None), ("I32", (0x4000, 0xA000000000000000), None),
        ("U64", F80_TWO, 2), ("U64", F80_NEG_ONE, None), ("U64", F80_MAX, None),
        ("I64", (0x403E, 0x8000000000000000), None),
        ("I64", (0x403D, 0x8000000000000000), 4611686018427387904),
        ("I32", F80_MIN_SUBNORMAL, None),
    ]
    for index, (payload, value, expected) in enumerate(checked_cases):
        option = None if expected is None else {"ty": payload, "value": str(expected)}
        add({
            "id": f"f80toint-checked-{payload.lower()}-{index:02d}",
            "kind": "f80_to_integer_checked", "payload": payload,
            "operands": [operand_json("F80", value)],
            "expected": {"kind": "option", "value": option},
        })
    proof_cases = [
        ("I32", F80_ONE, 1), ("I32", F80_NEG_ONE, -1), ("U64", F80_TWO, 2),
        ("I32", F80_ZERO, 0), ("I8", F80_NEG_TWO, -2),
        ("I64", (0x4005, 0x8000000000000000), 64),
    ]
    for index, (payload, value, expected) in enumerate(proof_cases):
        add({
            "id": f"f80toint-proof-{payload.lower()}-{index:02d}",
            "kind": "f80_to_integer_proof", "payload": payload,
            "operands": [operand_json("F80", value)],
            "expected": {"kind": "integer", "ty": payload, "value": str(expected)},
        })


def build_word_operations():
    word_cast_cases = [
        ("U32", "U16", 0x12345678, 0x5678), ("U16", "U32", 0x8123, 0x00008123),
        ("I16", "I32", 0xFFFF8123 & 0xFFFF, 0xFFFF8123), ("I8", "U8", 0x80, 0x80),
        ("U8", "I8", 0xFF, 0xFF), ("U64", "U8", 0xABCDEF000000005A, 0x5A),
        ("I32", "I64", 0x80000000, 0xFFFFFFFF80000000),
        ("U16", "U16", 0xABCD, 0xABCD), ("U128", "U64", (1 << 128) - 1, 0xFFFFFFFFFFFFFFFF),
        ("U64", "U128", 0xDEADBEEFCAFEBABE, 0xDEADBEEFCAFEBABE),
    ]
    for source, target, value, expected in word_cast_cases:
        add({
            "id": f"wordcast-{source.lower()}-to-{target.lower()}-{value:032x}",
            "kind": "word_cast", "source": source, "target": target,
            "operands": [f"{value & ((1 << WORD_WIDTHS[source]) - 1):x}"],
            "expected": {"kind": "word", "ty": target, "bits": f"{expected:x}"},
        })
    shift_cases = [
        ("U64", True, 63, 1, 0x8000000000000000),         ("U64", False, 8, 0x123456789ABCDEF0, 0x123456789ABCDE),
        ("I8", False, 1, 0xFC, 0xFE), ("U8", False, 7, 0x80, 0x01),
        ("I16", False, 3, 0x8010, 0xF002), ("U32", True, 1, 0x7FFFFFFF, 0xFFFFFFFE),
        ("U128", True, 100, 1, 1 << 100), ("U128", False, 127, 1 << 127, 1),
        ("U128", True, 64, 0x123456789, 0x123456789 << 64),
        ("I32", True, 5, 0x00000011, 0x220),
    ]
    for fmt, left, count, value, expected in shift_cases:
        add({
            "id": f"shift-{fmt.lower()}-{'l' if left else 'r'}-{count}",
            "kind": "word_shift", "format": fmt, "left": left, "count": count,
            "operands": [f"{value:x}"],
            "expected": {"kind": "word", "ty": fmt, "bits": f"{expected:x}"},
        })
    bitwise_cases = [
        ("U64", "and", 0xF0F0F0F0F0F0F0F0, 0x0F0F0F0F0F0F0F0F),
        ("U64", "or", 0xF0F0000000000000, 0x000F0F0F0F0F0F0F),
        ("U64", "xor", 0xAAAAAAAAAAAAAAAA, 0xFFFFFFFFFFFFFFFF),
        ("I16", "and", 0x8010, 0x0FF0), ("I16", "or", 0x8010, 0x7000),
        ("I16", "xor", 0x8010, 0x8010),
        ("U128", "and", (1 << 128) - 1, 0x0123456789ABCDEF0123456789ABCDEF),
        ("U128", "or", 0x80000000000000000000000000000000, 1),
    ]
    for fmt, operator, a, b in bitwise_cases:
        expected = {"and": a & b, "or": a | b, "xor": a ^ b}[operator]
        add({
            "id": f"bitwise-{fmt.lower()}-{operator}",
            "kind": "bitwise", "format": fmt, "operator": operator,
            "operands": [f"{a:x}", f"{b:x}"],
            "expected": {"kind": "word", "ty": fmt, "bits": f"{expected:x}"},
        })


def main():
    build_arithmetic()
    build_negate()
    build_casts()
    build_compares()
    build_bits_roundtrip()
    build_f80_words()
    build_f80_integers()
    build_word_operations()

    ids = [vector["id"] for vector in vectors]
    assert len(ids) == len(set(ids)), "vector identifiers stay unique"
    revision = subprocess.run(
        ["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=True,
    ).stdout.strip()
    document = {
        "meta": {
            "generator": "draft/build/server/tests/float_equivalence_vectors.py",
            "generated": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
            "source_revision": revision,
            "channel": "T1 exact-rational core vectors",
            "count": len(vectors),
            "semantics": (
                "Expected values are computed with exact rational arithmetic and an "
                "independent round-to-nearest-even engine. Computed F32/F64 NaN results "
                "carry only the quiet-NaN observation class; every other NaN is the "
                "format's canonical pattern. F80 vectors keep canonical word pairs and "
                "the integer-bit rule."
            ),
        },
        "vectors": vectors,
    }
    output = Path(__file__).resolve().parent / "fixtures" / "float_equivalence_core.json"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(document, indent=1, sort_keys=False) + "\n", encoding="utf-8")
    print(f"wrote {len(vectors)} vectors to {output}")


if __name__ == "__main__":
    main()

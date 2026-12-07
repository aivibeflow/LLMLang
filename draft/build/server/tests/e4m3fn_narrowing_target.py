"""Prove binary64 to E4M3FN rounding over the exact dyadic midpoint intervals."""

from fractions import Fraction

from e5m2_narrowing_target import SOURCE_INFINITY, SOURCE_SIGN, check_narrowing, exact_bits, signed_rounding_intervals
from e5m2_sqrt_target import finite_value
from mcp_e2e import DRAFT


TARGET_NAN = 0x7f
SOURCE = DRAFT / "src/server/upgrade/e4m3fn_from_f64.llm"


def midpoint_bits():
    finite = [finite_value(encoding, 3, 7) for encoding in range(TARGET_NAN)]
    # The unreserved grid would have 480 next to 448. At the midpoint
    # the even finite neighbor wins. Strictly greater inputs map to NaN.
    finite.append(Fraction(480))
    midpoints = tuple(exact_bits((lower + upper) / 2) for lower, upper in zip(finite, finite[1:]))
    assert midpoints[0] == exact_bits(Fraction(1, 1 << 10))
    assert midpoints[-1] == exact_bits(Fraction(464))
    return midpoints


def oracle_predicate(midpoints):
    signed = signed_rounding_intervals(midpoints)
    overflow = f"(bits(value) & {SOURCE_SIGN - 1:#x}) > {midpoints[-1]:#x}"
    return f"{signed} or ({overflow} and bits(result) == {TARGET_NAN:#x})"


def check_e4m3fn_narrowing(client):
    midpoints = midpoint_bits()
    cases = (
        ("wrong_nan_sign", "        0x7fu8\n", "        0xffu8\n", SOURCE_SIGN | SOURCE_INFINITY | 1),
        ("wrong_infinity", "        0x7fu8\n", "        0x7eu8\n", SOURCE_INFINITY),
        ("wrong_zero_sign", "else { 0x80u8 };", "else { 0u8 };", SOURCE_SIGN),
        ("wrong_underflow_tie", "absolute <= 0x3f50", "absolute < 0x3f50", SOURCE_SIGN | midpoints[0]),
        ("wrong_promotion_tie", "absolute < 0x3f8e", "absolute <= 0x3f8e", midpoints[7]),
        ("wrong_fraction_tie", "fraction < 0x0003", "fraction <= 0x0003", exact_bits(Fraction(19, 16))),
        ("wrong_exponent_tie", "fraction < 0x000f", "fraction <= 0x000f", exact_bits(Fraction(31, 16))),
        ("wrong_overflow_tie", "let overflow = absolute >", "let overflow = absolute >=", midpoints[-1]),
    )
    check_narrowing(client, "e4m3fn", "F8E4M3FN", SOURCE, oracle_predicate(midpoints), cases)

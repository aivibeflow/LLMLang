"""Check the floating-point encoding and arithmetic used by the verifier."""

import math
import unittest

import z3

from . import floating


class FloatingEncodingTests(unittest.TestCase):
    def test_square_root_of_every_fp8_encoding(self):
        for kind, fraction_bits, bias, maximum, nan in (
            ("F8E4M3FN", 3, 7, 0x7e, 0x7f),
            ("F8E5M2", 2, 15, 0x7b, 0x7e),
        ):
            def number(bits):
                exponent, fraction = divmod(bits, 1 << fraction_bits)
                if exponent == 0:
                    return math.ldexp(fraction, 1 - bias - fraction_bits)
                return math.ldexp((1 << fraction_bits) + fraction, exponent - bias - fraction_bits)

            finite = tuple(map(number, range(maximum + 1)))
            for bits in range(256):
                with self.subTest(kind=kind, bits=bits):
                    value = floating.Value(kind, z3.BitVecVal(bits, 8))
                    actual = z3.simplify(floating.square_root(value).bits).as_long()
                    if bits in (0, 0x80) or (kind == "F8E5M2" and bits == 0x7c):
                        expected = bits
                    elif bits > maximum:
                        expected = nan
                    else:
                        root = math.sqrt(finite[bits])
                        expected = min(range(maximum + 1), key=lambda code: (abs(finite[code] - root), code % 2))
                    self.assertEqual(actual, expected)

    def test_arithmetic_rounds_before_using_the_value_again(self):
        for kind, above_one, below_one, one in (
            ("F16", 0x3c01, 0x3bfe, 0x3c00),
            ("F8E4M3FN", 0x39, 0x36, 0x38),
            ("F8E5M2", 0x3d, 0x3a, 0x3c),
        ):
            with self.subTest(kind=kind):
                width = floating.WIDTHS[kind]
                a, b, c = (floating.Value(kind, z3.BitVecVal(word, width))
                           for word in (above_one, below_one, one))
                product = floating.arithmetic("*", a, b)
                result = floating.arithmetic("-", product, c)
                self.assertEqual(z3.simplify(product.bits).as_long(), one)
                self.assertEqual(z3.simplify(result.bits).as_long(), 0)

    def test_zero_division_uses_the_result_formats_special_values(self):
        for kind, one, minus_infinity_or_nan in (
            ("F16", 0x3c00, 0xfc00),
            ("F8E4M3FN", 0x38, 0x7f),
            ("F8E5M2", 0x3c, 0xfc),
        ):
            with self.subTest(kind=kind):
                width = floating.WIDTHS[kind]
                numerator = floating.Value(kind, z3.BitVecVal(one, width))
                denominator = floating.Value(kind, z3.BitVecVal(1 << (width - 1), width))
                result = floating.arithmetic("/", numerator, denominator)
                self.assertEqual(z3.simplify(result.bits).as_long(), minus_infinity_or_nan)

    def test_e4m3_rounding_at_each_extended_exponent_boundary(self):
        boundaries = (
            (248, 0x77, 0x78, 0x78),
            (272, 0x78, 0x78, 0x79),
            (304, 0x79, 0x7a, 0x7a),
            (336, 0x7a, 0x7a, 0x7b),
            (368, 0x7b, 0x7c, 0x7c),
            (400, 0x7c, 0x7c, 0x7d),
            (432, 0x7d, 0x7e, 0x7e),
            (464, 0x7e, 0x7e, 0x7f),
        )
        for midpoint, below, exact, above in boundaries:
            for value, magnitude in (
                (math.nextafter(midpoint, 0.0), below),
                (float(midpoint), exact),
                (math.nextafter(midpoint, math.inf), above),
            ):
                for sign in (1, -1):
                    with self.subTest(value=sign * value):
                        number = z3.FPVal(sign * value, z3.Float64())
                        expected = magnitude | (0x80 if sign < 0 and magnitude != 0x7f else 0)
                        self.assertEqual(z3.simplify(floating.encode_e4m3(number)).as_long(), expected)

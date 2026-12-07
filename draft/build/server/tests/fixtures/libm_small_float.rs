// The MCP test appends this harness after importing the generated export symbols.
use llmlang_native::{F16, F8E4M3FN, F8E5M2};

struct Reference {
    finite: Vec<f64>,
    sign_bit: u16,
    nan: u16,
    overflow_at: f64,
}

impl Reference {
    fn new(exponent_bits: u32, fraction_bits: u32, max: u16, nan: u16, overflow_at: f64) -> Self {
        let bias = (1 << (exponent_bits - 1)) - 1;
        let fraction_scale = f64::from(1 << fraction_bits);
        let finite = (0..=max)
            .map(|bits| {
                let exponent = i32::from(bits >> fraction_bits);
                let mantissa = f64::from(bits % (1 << fraction_bits)) / fraction_scale;
                if exponent == 0 {
                    mantissa * 2f64.powi(1 - bias)
                } else {
                    (1.0 + mantissa) * 2f64.powi(exponent - bias)
                }
            })
            .collect();
        Self {
            finite,
            sign_bit: 1 << (exponent_bits + fraction_bits),
            nan,
            overflow_at,
        }
    }

    fn decode(&self, bits: u16) -> f64 {
        let magnitude = usize::from(bits & (self.sign_bit - 1));
        let value = if let Some(&finite) = self.finite.get(magnitude) {
            finite
        } else if magnitude == self.finite.len() && magnitude != usize::from(self.nan) {
            f64::INFINITY
        } else {
            f64::NAN
        };
        if bits & self.sign_bit != 0 {
            -value
        } else {
            value
        }
    }

    fn encode(&self, value: f64) -> u16 {
        if value.is_nan() {
            return self.nan;
        }
        let sign = if value.is_sign_negative() {
            self.sign_bit
        } else {
            0
        };
        let value = value.abs();
        let overflow = self.finite.len() as u16;
        if value > self.overflow_at || (value == self.overflow_at && overflow & 1 == 0) {
            return if overflow == self.nan {
                self.nan
            } else {
                sign | overflow
            };
        }
        let upper = self.finite.partition_point(|candidate| *candidate < value);
        if upper == 0 {
            return sign;
        }
        if upper == self.finite.len() {
            return sign | (overflow - 1);
        }
        let lower = upper - 1;
        let lower_distance = value - self.finite[lower];
        let upper_distance = self.finite[upper] - value;
        let best = if lower_distance < upper_distance
            || (lower_distance == upper_distance && lower & 1 == 0)
        {
            lower
        } else {
            upper
        };
        sign | best as u16
    }
}

macro_rules! exercise_small_float {
    ($type:ident, $storage:ty, $reference:expr, $all_pairs:expr,
     $abs:ident, $copy:ident, $trunc:ident, $floor:ident, $ceil:ident,
     $nearest:ident, $from_f32:ident, $to_f32:ident $(, $sqrt:ident)?) => {{
        let reference = $reference;
        let sign_bit = reference.sign_bit;
        let all_bits = sign_bit | (sign_bit - 1);
        assert_eq!(
            std::mem::size_of::<$type>(),
            std::mem::size_of::<$storage>()
        );

        let rounding: [(fn($type) -> $type, fn(f64) -> f64); 4] = [
            ($trunc, f64::trunc),
            ($floor, f64::floor),
            ($ceil, f64::ceil),
            ($nearest, f64::round_ties_even),
        ];
        let mut random = 123456789u32;
        for bits in 0..=all_bits {
            let value = $type::from_bits(bits as $storage);
            assert_eq!(u16::from(value.to_bits()), bits);
            let numeric = reference.decode(bits);
            if numeric.is_nan() {
                assert!(value.to_f64().is_nan());
                assert!($to_f32(value).is_nan());
            } else {
                assert_eq!(value.to_f64().to_bits(), numeric.to_bits());
                assert_eq!($to_f32(value).to_bits(), (numeric as f32).to_bits());
                assert_eq!($from_f32(numeric as f32).to_bits(), value.to_bits());
            }

            assert_eq!(u16::from($abs(value).to_bits()), bits & !sign_bit);
            assert_eq!(u16::from((-value).to_bits()), bits ^ sign_bit);
            $(
                assert_eq!(
                    u16::from($sqrt(value).to_bits()),
                    reference.encode(numeric.sqrt())
                );
            )?
            for (actual, expected) in rounding {
                let expected = if numeric.is_nan() {
                    bits
                } else {
                    reference.encode(expected(numeric))
                };
                assert_eq!(
                    u16::from(actual(value).to_bits()),
                    expected,
                    "input {bits:x}"
                );
            }
            assert_eq!(
                u16::from($type::from_f64(numeric).to_bits()),
                reference.encode(numeric)
            );

            let check_pair = |other_bits: u16| {
                let other = $type::from_bits(other_bits as $storage);
                let other_numeric = reference.decode(other_bits);
                assert_eq!(
                    u16::from($copy(value, other).to_bits()),
                    (bits & !sign_bit) | (other_bits & sign_bit)
                );
                assert_eq!(value == other, numeric == other_numeric);
                assert_eq!(
                    value.partial_cmp(&other),
                    numeric.partial_cmp(&other_numeric)
                );
                for (actual, expected) in [
                    (value + other, numeric + other_numeric),
                    (value - other, numeric - other_numeric),
                    (value * other, numeric * other_numeric),
                    (value / other, numeric / other_numeric),
                ] {
                    assert_eq!(
                        u16::from(actual.to_bits()),
                        reference.encode(expected),
                        "input pair {bits:x}, {other_bits:x}"
                    );
                }
            };
            if $all_pairs {
                for other_bits in 0..=all_bits {
                    check_pair(other_bits);
                }
            } else {
                random ^= random << 13;
                random ^= random >> 17;
                random ^= random << 5;
                check_pair(random as u16);
                assert_eq!(
                    u16::from($copy(value, $type::from_bits(0)).to_bits()),
                    bits & !sign_bit
                );
                assert_eq!(
                    u16::from($copy(value, $type::from_bits(sign_bit as $storage)).to_bits()),
                    bits | sign_bit
                );
            }
        }

        for bits in [0x7f80_0001, 0x7fc0_0000, 0xff80_0001, 0xffc0_0000] {
            let value = f32::from_bits(bits);
            assert_eq!(u16::from($from_f32(value).to_bits()), reference.encode(f64::from(value)));
        }
        let midpoints = reference.finite.windows(2).map(|pair| ((pair[0] + pair[1]) * 0.5) as f32);
        for midpoint in midpoints.chain([reference.overflow_at as f32]) {
            let bits = midpoint.to_bits();
            for magnitude in [f32::from_bits(bits - 1), midpoint, f32::from_bits(bits + 1)] {
                for value in [magnitude, -magnitude] {
                    assert_eq!(u16::from($from_f32(value).to_bits()), reference.encode(f64::from(value)));
                }
            }
        }

        // Test both adjacent binary64 inputs and the exact midpoint for every
        // destination interval, including underflow and the overflow boundary.
        let midpoints = reference
            .finite
            .windows(2)
            .map(|pair| (pair[0] + pair[1]) * 0.5);
        for midpoint in midpoints.chain([reference.overflow_at]) {
            let bits = midpoint.to_bits();
            for magnitude in [f64::from_bits(bits - 1), midpoint, f64::from_bits(bits + 1)] {
                for value in [magnitude, -magnitude] {
                    assert_eq!(
                        u16::from($type::from_f64(value).to_bits()),
                        reference.encode(value),
                        "numeric conversion from {value:?}"
                    );
                }
            }
        }
    }};
}

fn check_small_floats() {
    exercise_small_float!(
        F16,
        u16,
        Reference::new(5, 10, 0x7bff, 0x7e00, 65520.0),
        false,
        abs_f16,
        copysign_f16,
        trunc_f16,
        floor_f16,
        ceil_f16,
        round_ties_even_f16,
        from_f32_f16,
        to_f32_f16,
        sqrt_f16
    );
    exercise_small_float!(
        F8E4M3FN,
        u8,
        Reference::new(4, 3, 0x7e, 0x7f, 464.0),
        true,
        abs_e4m3fn,
        copysign_e4m3fn,
        trunc_e4m3fn,
        floor_e4m3fn,
        ceil_e4m3fn,
        round_ties_even_e4m3fn,
        from_f32_e4m3fn,
        to_f32_e4m3fn
    );
    exercise_small_float!(
        F8E5M2,
        u8,
        Reference::new(5, 2, 0x7b, 0x7e, 61440.0),
        true,
        abs_e5m2,
        copysign_e5m2,
        trunc_e5m2,
        floor_e5m2,
        ceil_e5m2,
        round_ties_even_e5m2,
        from_f32_e5m2,
        to_f32_e5m2
    );
}

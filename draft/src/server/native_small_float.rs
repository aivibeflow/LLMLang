// Included in the native translation unit for the small-float language version.
mod llmlang_small_float {
    use core::cmp::Ordering;
    use core::ops::{Add, Div, Mul, Neg, Sub};

    #[derive(Clone, Copy)]
    struct Format {
        exponent_bits: u32,
        fraction_bits: u32,
        finite_only: bool,
    }

    enum Rounding {
        Trunc,
        Floor,
        Ceil,
        NearestEven,
    }

    impl Format {
        fn exponent_mask(self) -> u16 {
            (1 << self.exponent_bits) - 1
        }

        fn fraction_mask(self) -> u16 {
            (1 << self.fraction_bits) - 1
        }

        fn sign_bit(self) -> u16 {
            1 << (self.exponent_bits + self.fraction_bits)
        }

        fn exponent_bias(self) -> i32 {
            i32::from(self.exponent_mask() >> 1)
        }

        fn canonical_nan(self) -> u16 {
            let exponent = self.exponent_mask() << self.fraction_bits;
            if self.finite_only {
                exponent | self.fraction_mask()
            } else {
                exponent | (1 << (self.fraction_bits - 1))
            }
        }

        fn max_finite(self) -> u16 {
            if self.finite_only {
                self.canonical_nan() - 1
            } else {
                (self.exponent_mask() << self.fraction_bits) - 1
            }
        }

        fn decode(self, bits: u16) -> f64 {
            let magnitude = bits & (self.sign_bit() - 1);
            let exponent = magnitude >> self.fraction_bits;
            let fraction = magnitude & self.fraction_mask();
            let value = if magnitude > self.max_finite() {
                if !self.finite_only && fraction == 0 {
                    f64::INFINITY
                } else {
                    f64::NAN
                }
            } else {
                let (significand, exponent) = if exponent == 0 {
                    (fraction, 1)
                } else {
                    ((1 << self.fraction_bits) | fraction, i32::from(exponent))
                };
                let power = exponent - self.exponent_bias() - self.fraction_bits as i32;
                let scale = f64::from_bits(((1023 + power) as u64) << 52);
                f64::from(significand) * scale
            };
            if bits & self.sign_bit() == 0 {
                value
            } else {
                -value
            }
        }

        // Positive encodings are ordered by value up to the largest finite encoding.
        fn lower_bound(self, too_small: impl Fn(f64) -> bool) -> u16 {
            let mut low = 0;
            let mut high = self.max_finite();
            while low < high {
                let middle = low + (high - low) / 2;
                if too_small(self.decode(middle)) {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            low
        }

        // The value is at or below the upper endpoint. Compare its midpoint to
        // the exact value (or to the exact square for a square root).
        fn choose(self, upper: u16, value: f64, midpoint_value: impl Fn(f64) -> f64) -> u16 {
            if upper == 0 {
                return 0;
            }
            let lower = upper - 1;
            let midpoint = (self.decode(lower) + self.decode(upper)) * 0.5;
            let threshold = midpoint_value(midpoint);
            if value < threshold || (value == threshold && lower & 1 == 0) {
                lower
            } else {
                upper
            }
        }

        fn encode(self, value: f64) -> u16 {
            if value.is_nan() {
                return self.canonical_nan();
            }
            let sign = if value.is_sign_negative() {
                self.sign_bit()
            } else {
                0
            };
            let magnitude = value.abs();
            let maximum = self.max_finite();
            let largest = self.decode(maximum);
            if magnitude > largest {
                let midpoint = largest + (largest - self.decode(maximum - 1)) * 0.5;
                if magnitude < midpoint || (magnitude == midpoint && maximum & 1 == 0) {
                    return sign | maximum;
                }
                return if self.finite_only {
                    self.canonical_nan()
                } else {
                    sign | (maximum + 1)
                };
            }
            let upper = self.lower_bound(|candidate| candidate < magnitude);
            sign | self.choose(upper, magnitude, |midpoint| midpoint)
        }

        fn round_integral(self, bits: u16, rounding: Rounding) -> u16 {
            let value = self.decode(bits);
            if !value.is_finite() {
                return bits;
            }
            let magnitude = value.abs();
            // Every finite value in the supported formats has magnitude below 2^16.
            let integral = magnitude as u32;
            let remainder = magnitude - f64::from(integral);
            let negative = value.is_sign_negative();
            let increment = match rounding {
                Rounding::Trunc => false,
                Rounding::Floor => negative && remainder != 0.0,
                Rounding::Ceil => !negative && remainder != 0.0,
                Rounding::NearestEven => remainder > 0.5 || (remainder == 0.5 && integral & 1 != 0),
            };
            let rounded = f64::from(integral + u32::from(increment));
            self.encode(if negative { -rounded } else { rounded })
        }

        fn sqrt(self, bits: u16) -> u16 {
            let value = self.decode(bits);
            if value.is_nan() || value < 0.0 {
                return self.canonical_nan();
            }
            if value == 0.0 || !value.is_finite() {
                return bits;
            }
            // The endpoints and their midpoints have at most 12 significant bits.
            // Their squares are exact in binary64, including for small subnormals.
            let upper = self.lower_bound(|candidate| candidate * candidate < value);
            self.choose(upper, value, |midpoint| midpoint * midpoint)
        }
    }

    macro_rules! binary_operation {
        ($type:ident, $trait:ident, $method:ident, $operator:tt) => {
            impl $trait for $type {
                type Output = Self;
                fn $method(self, other: Self) -> Self {
                    Self::from_f64(self.to_f64() $operator other.to_f64())
                }
            }
        };
    }

    macro_rules! small_float {
        ($type:ident, $storage:ty, $exponent:literal, $fraction:literal, $finite_only:literal) => {
            #[derive(Clone, Copy, Debug)]
            #[repr(transparent)]
            pub struct $type($storage);

            impl $type {
                const FORMAT: Format = Format {
                    exponent_bits: $exponent,
                    fraction_bits: $fraction,
                    finite_only: $finite_only,
                };

                pub const fn from_bits(bits: $storage) -> Self {
                    Self(bits)
                }

                pub const fn to_bits(self) -> $storage {
                    self.0
                }

                pub fn from_f64(value: f64) -> Self {
                    Self(Self::FORMAT.encode(value) as $storage)
                }

                pub fn from_f32(value: f32) -> Self {
                    Self::from_f64(f64::from(value))
                }

                pub fn to_f64(self) -> f64 {
                    Self::FORMAT.decode(u16::from(self.0))
                }

                pub fn to_f32(self) -> f32 {
                    self.to_f64() as f32
                }

                pub fn abs(self) -> Self {
                    Self(self.0 & !(Self::FORMAT.sign_bit() as $storage))
                }

                pub fn copysign(self, sign: Self) -> Self {
                    Self(self.abs().0 | (sign.0 & Self::FORMAT.sign_bit() as $storage))
                }

                pub fn trunc(self) -> Self {
                    self.round_integral(Rounding::Trunc)
                }

                pub fn floor(self) -> Self {
                    self.round_integral(Rounding::Floor)
                }

                pub fn ceil(self) -> Self {
                    self.round_integral(Rounding::Ceil)
                }

                pub fn round_ties_even(self) -> Self {
                    self.round_integral(Rounding::NearestEven)
                }

                fn round_integral(self, rounding: Rounding) -> Self {
                    Self(Self::FORMAT.round_integral(u16::from(self.0), rounding) as $storage)
                }

                pub fn sqrt(self) -> Self {
                    Self(Self::FORMAT.sqrt(u16::from(self.0)) as $storage)
                }
            }

            impl PartialEq for $type {
                fn eq(&self, other: &Self) -> bool {
                    self.to_f64() == other.to_f64()
                }
            }

            impl PartialOrd for $type {
                fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                    self.to_f64().partial_cmp(&other.to_f64())
                }
            }

            impl Neg for $type {
                type Output = Self;
                fn neg(self) -> Self {
                    Self(self.0 ^ Self::FORMAT.sign_bit() as $storage)
                }
            }

            // All finite sums, differences and products fit exactly in binary64.
            // A quotient on a destination midpoint is exact in binary64. Otherwise
            // the input significands have at most 11 bits, so binary64 rounding
            // cannot cross a destination midpoint.
            binary_operation!($type, Add, add, +);
            binary_operation!($type, Sub, sub, -);
            binary_operation!($type, Mul, mul, *);
            binary_operation!($type, Div, div, /);
        };
    }

    small_float!(F16, u16, 5, 10, false);
    small_float!(F8E4M3FN, u8, 4, 3, true);
    small_float!(F8E5M2, u8, 5, 2, false);
}

#[allow(unused_imports)]
pub use llmlang_small_float::{F16, F8E4M3FN, F8E5M2};

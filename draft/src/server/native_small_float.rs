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

        fn encode(self, value: f64) -> u16 {
            const FRACTION_BITS: u32 = 52;
            const FRACTION_MASK: u64 = (1 << FRACTION_BITS) - 1;
            let bits = value.to_bits();
            let sign = ((bits >> 63) as u16) * self.sign_bit();
            let exponent = ((bits >> FRACTION_BITS) & 0x7ff) as i32;
            let fraction = bits & FRACTION_MASK;
            let limit = self.max_finite() + 1;
            let overflow = if self.finite_only { limit } else { sign | limit };
            if exponent == 0x7ff {
                return if fraction == 0 { overflow } else { self.canonical_nan() };
            }
            // Binary64 subnormals are below half of the smallest target subnormal.
            if exponent == 0 {
                return sign;
            }

            let biased = exponent - 1023 + self.exponent_bias();
            let shift = FRACTION_BITS - self.fraction_bits + (1 - biased).max(0) as u32;
            if shift > FRACTION_BITS + 1 {
                return sign;
            }

            let significand = (1 << FRACTION_BITS) | fraction;
            let retained = significand >> shift;
            let midpoint = 1u64 << (shift - 1);
            let discarded = significand & ((1u64 << shift) - 1);
            let rounded = retained
                + u64::from(discarded > midpoint || (discarded == midpoint && retained & 1 != 0));
            // Adding the implicit bit encodes the low exponent bit and lets a
            // significand carry promote a subnormal or advance a normal exponent.
            let encoded = (((biased - 1).max(0) as u64) << self.fraction_bits) + rounded;
            if encoded >= u64::from(limit) {
                overflow
            } else {
                sign | encoded as u16
            }
        }

        fn sqrt(self, bits: u16) -> u16 {
            let magnitude = bits & (self.sign_bit() - 1);
            if magnitude == 0 {
                return bits;
            }
            if bits != magnitude || magnitude > self.max_finite() {
                let infinity = self.exponent_mask() << self.fraction_bits;
                return if !self.finite_only && bits == infinity {
                    bits
                } else {
                    self.canonical_nan()
                };
            }

            let exponent = i32::from(magnitude >> self.fraction_bits);
            let fraction = u32::from(magnitude & self.fraction_mask());
            let (significand, exponent) = if exponent == 0 {
                let shift = self.fraction_bits - fraction.ilog2();
                (fraction << shift, 1 - self.exponent_bias() - shift as i32)
            } else {
                ((1 << self.fraction_bits) | fraction, exponent - self.exponent_bias())
            };

            // All finite positive square roots in the three formats are normal.
            // Account for an odd exponent before taking the integer root at
            // destination significand scale. The radicand fits in 22 bits.
            let radicand = significand << (self.fraction_bits + (exponent & 1) as u32);
            let root = radicand.isqrt();
            // The midpoint squared is root² + root + 1/4. An integer
            // radicand lies above it exactly when the remainder exceeds root.
            let rounded = root + u32::from(radicand - root * root > root);
            let biased = (exponent >> 1) + self.exponent_bias();
            ((((biased - 1) as u32) << self.fraction_bits) + rounded) as u16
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

                pub fn to_f64(self) -> f64 {
                    Self::FORMAT.decode(u16::from(self.0))
                }

                pub fn abs(self) -> Self {
                    Self(self.0 & !(Self::FORMAT.sign_bit() as $storage))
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

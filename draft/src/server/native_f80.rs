// Generated Rust runtime for the LLMLang x87 extended format.

#[repr(transparent)]
#[derive(Clone, Copy, Debug)]
pub struct F80([u8; 10]);

impl F80 {
    fn from_words(sign_exponent: u16, significand: u64) -> Self {
        let mut bytes = [0; 10];
        bytes[..8].copy_from_slice(&significand.to_le_bytes());
        bytes[8..].copy_from_slice(&sign_exponent.to_le_bytes());
        Self(bytes)
    }

    fn words(self) -> (u16, u64) {
        let exponent = u16::from_le_bytes(self.0[8..].try_into().unwrap());
        let significand = u64::from_le_bytes(self.0[..8].try_into().unwrap());
        (exponent, significand)
    }

    fn sign_exponent(self) -> u16 {
        self.words().0
    }

    fn significand(self) -> u64 {
        self.words().1
    }

    fn from_canonical_words(sign_exponent: u16, significand: u64) -> Self {
        let exponent_nonzero = sign_exponent & 0x7fff != 0;
        let integer_bit = significand & (1 << 63) != 0;
        if exponent_nonzero == integer_bit {
            Self::from_words(sign_exponent, significand)
        } else {
            Self::from_words(0x7fff, 0xc000_0000_0000_0000)
        }
    }

    fn is_nan(self) -> bool {
        let (sign_exponent, significand) = self.words();
        sign_exponent & 0x7fff == 0x7fff && significand & 0x7fff_ffff_ffff_ffff != 0
    }
}

macro_rules! f80_binary {
    ($trait:ident, $method:ident, $instruction:literal) => {
        impl core::ops::$trait for F80 {
            type Output = Self;

            fn $method(self, rhs: Self) -> Self {
                let mut saved = core::mem::MaybeUninit::<[u8; 108]>::uninit();
                let mut result = Self([0; 10]);
                // FNSAVE saves the entire x87 state and initializes it to
                // extended precision, nearest-even rounding, and masked
                // exceptions. Both loads and the store use ten-byte x87 values.
                unsafe {
                    core::arch::asm!(
                        "fnsave [{saved}]",
                        "fld tbyte ptr [{left}]",
                        "fld tbyte ptr [{right}]",
                        $instruction,
                        "fstp tbyte ptr [{result}]",
                        "frstor [{saved}]",
                        saved = in(reg) saved.as_mut_ptr(),
                        left = in(reg) self.0.as_ptr(),
                        right = in(reg) rhs.0.as_ptr(),
                        result = in(reg) result.0.as_mut_ptr(),
                        options(nostack, preserves_flags),
                    );
                }
                if result.is_nan() {
                    Self::from_words(0x7fff, 0xc000_0000_0000_0000)
                } else {
                    result
                }
            }
        }
    };
}

f80_binary!(Add, add, "faddp st(1), st(0)");
f80_binary!(Sub, sub, "fsubp st(1), st(0)");
f80_binary!(Mul, mul, "fmulp st(1), st(0)");
f80_binary!(Div, div, "fdivp st(1), st(0)");

impl core::ops::Neg for F80 {
    type Output = Self;

    fn neg(mut self) -> Self {
        self.0[9] ^= 0x80;
        self
    }
}

impl PartialEq for F80 {
    fn eq(&self, rhs: &Self) -> bool {
        self.partial_cmp(rhs) == Some(core::cmp::Ordering::Equal)
    }
}

impl PartialOrd for F80 {
    fn partial_cmp(&self, rhs: &Self) -> Option<core::cmp::Ordering> {
        use core::cmp::Ordering;
        if self.is_nan() || rhs.is_nan() {
            return None;
        }
        let (left, left_significand) = self.words();
        let (right, right_significand) = rhs.words();
        let left_magnitude = (left & 0x7fff, left_significand);
        let right_magnitude = (right & 0x7fff, right_significand);
        if left_magnitude == (0, 0) && right_magnitude == (0, 0) {
            return Some(Ordering::Equal);
        }
        let order = match (left >> 15, right >> 15) {
            (0, 0) => left_magnitude.cmp(&right_magnitude),
            (1, 1) => right_magnitude.cmp(&left_magnitude),
            (0, 1) => Ordering::Greater,
            _ => Ordering::Less,
        };
        Some(order)
    }
}

impl F80 {
    fn is_finite(self) -> bool {
        self.words().0 & 0x7fff != 0x7fff
    }

    fn x87_unary(self, control: u16, square_root: bool) -> Self {
        macro_rules! evaluate {
            ($instruction:literal) => {{
                let mut saved = core::mem::MaybeUninit::<[u8; 108]>::uninit();
                let mut result = Self([0; 10]);
                // Preserve the host's x87 registers, control and status words.
                unsafe {
                    core::arch::asm!(
                        "fnsave [{saved}]",
                        "fldcw [{control}]",
                        "fld tbyte ptr [{operand}]",
                        $instruction,
                        "fstp tbyte ptr [{result}]",
                        "frstor [{saved}]",
                        saved = in(reg) saved.as_mut_ptr(),
                        control = in(reg) &control,
                        operand = in(reg) self.0.as_ptr(),
                        result = in(reg) result.0.as_mut_ptr(),
                        options(nostack, preserves_flags),
                    );
                }
                result
            }};
        }
        if square_root {
            evaluate!("fsqrt")
        } else {
            evaluate!("frndint")
        }
    }

    fn sqrt(self) -> Self {
        let result = self.x87_unary(0x037f, true);
        if result.is_nan() {
            Self::from_words(0x7fff, 0xc000_0000_0000_0000)
        } else {
            result
        }
    }

    fn round_integral(self, mode: u16) -> Self {
        if self.is_finite() {
            self.x87_unary(0x037f | mode << 10, false)
        } else {
            self
        }
    }

    fn round_ties_even(self) -> Self {
        self.round_integral(0)
    }

    fn floor(self) -> Self {
        self.round_integral(1)
    }

    fn ceil(self) -> Self {
        self.round_integral(2)
    }

    fn trunc(self) -> Self {
        self.round_integral(3)
    }

    fn from_f64(value: f64) -> Self {
        Self::widen(value.to_bits(), 11, 52)
    }

    fn from_f32(value: f32) -> Self {
        Self::widen(u64::from(value.to_bits()), 8, 23)
    }

    fn widen(raw: u64, exponent_bits: u32, fraction_bits: u32) -> Self {
        let sign = ((raw >> (exponent_bits + fraction_bits)) as u16) << 15;
        let exponent_mask = (1 << exponent_bits) - 1;
        let exponent = (raw >> fraction_bits) & exponent_mask;
        let fraction = raw & ((1 << fraction_bits) - 1);
        let bias_difference = 16383 - (exponent_mask / 2) as u16;
        if exponent == exponent_mask {
            return if fraction == 0 {
                Self::from_words(sign | 0x7fff, 1 << 63)
            } else {
                Self::from_words(0x7fff, 0xc000_0000_0000_0000)
            };
        }
        if exponent == 0 {
            if fraction == 0 {
                return Self::from_words(sign, 0);
            }
            let shift = fraction.leading_zeros();
            let exponent = u32::from(bias_difference) + 64 - fraction_bits - shift;
            return Self::from_words(sign | exponent as u16, fraction << shift);
        }
        Self::from_words(
            sign | (exponent as u16 + bias_difference),
            (1 << 63) | (fraction << (63 - fraction_bits)),
        )
    }

    fn from_f16(value: F16) -> Self {
        Self::from_f64(value.to_f64())
    }

    fn from_e4m3fn(value: F8E4M3FN) -> Self {
        Self::from_f64(value.to_f64())
    }

    fn from_e5m2(value: F8E5M2) -> Self {
        Self::from_f64(value.to_f64())
    }

    fn to_f64(self) -> f64 {
        f64::from_bits(self.narrow(11, 52, false))
    }

    fn to_f32(self) -> f32 {
        f32::from_bits(self.narrow(8, 23, false) as u32)
    }

    fn to_f16(self) -> F16 {
        F16::from_bits(self.narrow(5, 10, false) as u16)
    }

    fn to_e4m3fn(self) -> F8E4M3FN {
        F8E4M3FN::from_bits(self.narrow(4, 3, true) as u8)
    }

    fn to_e5m2(self) -> F8E5M2 {
        F8E5M2::from_bits(self.narrow(5, 2, false) as u8)
    }

    fn narrow(self, exponent_bits: u32, fraction_bits: u32, finite_only: bool) -> u64 {
        let (sign_exponent, significand) = self.words();
        let exponent = i32::from(sign_exponent & 0x7fff);
        let sign = u64::from(sign_exponent >> 15) << (exponent_bits + fraction_bits);
        let exponent_mask = (1u64 << exponent_bits) - 1;
        let infinity = exponent_mask << fraction_bits;
        let fraction_mask = (1u64 << fraction_bits) - 1;
        let nan = if finite_only {
            infinity | fraction_mask
        } else {
            infinity | (1 << (fraction_bits - 1))
        };
        let overflow = if finite_only { nan } else { sign | infinity };
        if self.is_nan() {
            return nan;
        }
        if exponent == 0x7fff {
            return overflow;
        }
        if significand == 0 {
            return sign;
        }

        let leading_zeros = significand.leading_zeros();
        let normalized = significand << leading_zeros;
        let exponent = exponent.max(1) - 16383 - leading_zeros as i32;
        let biased = exponent + (exponent_mask / 2) as i32;
        // Subnormals round at the spacing of the smallest normal.
        let shift = 63 - fraction_bits + (1 - biased).max(0) as u32;
        let rounded = match shift {
            1..=63 => {
                let truncated = normalized >> shift;
                let midpoint = 1u64 << (shift - 1);
                let remainder = normalized & ((1u64 << shift) - 1);
                truncated
                    + u64::from(remainder > midpoint || remainder == midpoint && truncated & 1 != 0)
            }
            64 => u64::from(normalized > 1 << 63),
            _ => 0,
        };
        // Adding the rounded implicit bit supplies the low exponent bit
        // and automatically carries a rounding overflow into the exponent.
        let encoded = ((biased - 1).max(0) as u64) << fraction_bits;
        let encoded = encoded + rounded;
        let limit = if finite_only { nan } else { infinity };
        if encoded >= limit {
            overflow
        } else {
            sign | encoded
        }
    }
}

impl F80 {
    fn from_integer(negative: bool, magnitude: u64) -> Self {
        if magnitude == 0 {
            return Self::from_words(0, 0);
        }
        let zeros = magnitude.leading_zeros();
        let exponent = (16383 + 63 - zeros) as u16;
        Self::from_words(exponent | (u16::from(negative) << 15), magnitude << zeros)
    }

    fn integer_parts(self) -> (bool, i32, u64) {
        let (sign_exponent, significand) = self.words();
        (
            sign_exponent & 0x8000 != 0,
            i32::from(sign_exponent & 0x7fff) - 16383,
            significand,
        )
    }

    fn proven_integer(self) -> i128 {
        let (negative, exponent, significand) = self.integer_parts();
        // The caller proves the value is integral and in range. Decode zero
        // and the magnitude without a range check or a trapping instruction.
        let magnitude = significand.wrapping_shr((63 - exponent) as u32)
            & 0u64.wrapping_sub(u64::from(exponent >= 0));
        let sign = 1 - 2 * i128::from(negative);
        sign * i128::from(magnitude)
    }

    fn checked_integer(self) -> Option<i128> {
        let (_, exponent, significand) = self.integer_parts();
        if significand == 0 {
            return Some(0);
        }
        if !(0..=63).contains(&exponent) || significand.trailing_zeros() < (63 - exponent) as u32 {
            return None;
        }
        Some(self.proven_integer())
    }
}

macro_rules! f80_integer_conversions {
    ($($kind:ty, $widen:ident, $narrow:ident, $checked:ident);+ $(;)?) => {
        impl F80 {
            $(
                fn $widen(value: $kind) -> Self {
                    let value = i128::from(value);
                    Self::from_integer(value < 0, value.unsigned_abs() as u64)
                }
                fn $narrow(self) -> $kind {
                    self.proven_integer() as $kind
                }
                fn $checked(self) -> Option<$kind> {
                    <$kind>::try_from(self.checked_integer()?).ok()
                }
            )+
        }
    };
}

f80_integer_conversions! {
    i8, from_i8, to_i8, try_to_i8;
    i16, from_i16, to_i16, try_to_i16;
    i32, from_i32, to_i32, try_to_i32;
    i64, from_i64, to_i64, try_to_i64;
    u8, from_u8, to_u8, try_to_u8;
    u16, from_u16, to_u16, try_to_u16;
    u32, from_u32, to_u32, try_to_u32;
    u64, from_u64, to_u64, try_to_u64;
}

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

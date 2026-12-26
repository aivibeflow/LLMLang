// Included as source in the temporary translation unit.
#![allow(dead_code, non_camel_case_types)]

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use core::arch::asm;

trait LlmlangChecked: Sized {
    type Integer;
    fn read_value(&self) -> Self::Integer;
    fn checked_add(&self, rhs: Self::Integer) -> Option<Self::Integer>;
    fn checked_sub(&self, rhs: Self::Integer) -> Option<Self::Integer>;
    fn checked_mul(&self, rhs: Self::Integer) -> Option<Self::Integer>;
}

macro_rules! llmlang_checked {
    ($($kind:ty),+) => {$(
        impl LlmlangChecked for $kind {
            type Integer = Self;
            fn read_value(&self) -> Self { *self }
            fn checked_add(&self, rhs: Self) -> Option<Self> { <$kind>::checked_add(*self, rhs) }
            fn checked_sub(&self, rhs: Self) -> Option<Self> { <$kind>::checked_sub(*self, rhs) }
            fn checked_mul(&self, rhs: Self) -> Option<Self> { <$kind>::checked_mul(*self, rhs) }
        }
    )+};
}

llmlang_checked!(i8, i16, i32, i64, u8, u16, u32, u64);

impl<T: LlmlangChecked> LlmlangChecked for &mut T {
    type Integer = T::Integer;
    fn read_value(&self) -> Self::Integer {
        (**self).read_value()
    }
    fn checked_add(&self, rhs: Self::Integer) -> Option<Self::Integer> {
        (**self).checked_add(rhs)
    }
    fn checked_sub(&self, rhs: Self::Integer) -> Option<Self::Integer> {
        (**self).checked_sub(rhs)
    }
    fn checked_mul(&self, rhs: Self::Integer) -> Option<Self::Integer> {
        (**self).checked_mul(rhs)
    }
}

type ExitStatus = i32;
type I32 = i32;
type AbiResult = isize;
type IoResult = Result<(), I32>;
type Utf8<'a> = &'a str;
type U32 = u32;
type Usize = usize;
type MutPtr<T> = *mut T;
type sockaddr = u8;

const EINTR: isize = 4;
const AT_FDCWD: i32 = -100;
const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_EXCL: i32 = 0o200;
const O_CLOEXEC: i32 = 0o2000000;
const POLLIN: i16 = 1;
const AF_INET: i32 = 2;
const SOCK_STREAM: i32 = 1;
const SOCK_CLOEXEC: i32 = O_CLOEXEC;

#[repr(C)]
struct pollfd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn invoke_syscall(number: Usize, words: [Usize; 6]) -> AbiResult {
    if matches!(number, 15 | 58 | 335) {
        return -38; // ENOSYS: these calls need dedicated continuation profiles.
    }
    unsafe { raw_syscall(number, words) }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn raw_syscall(number: usize, args: [usize; 6]) -> isize {
    let mut result = number as isize;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") result,
            in("rdi") args[0], in("rsi") args[1], in("rdx") args[2],
            in("r10") args[3], in("r8") args[4], in("r9") args[5],
            lateout("rcx") _, lateout("r11") _, options(nostack),
        );
    }
    result
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn llmlang_write_fd(fd: I32, bytes: &[u8]) -> AbiResult {
    // The slice keeps its initialized bytes readable for this synchronous syscall.
    unsafe { raw_syscall(1, [fd as usize, bytes.as_ptr() as usize, bytes.len(), 0, 0, 0]) }
}
// Included in SIMD-enabled Rust translation units. This module owns the x86 boundary.

mod llmlang_simd {
    use core::arch::x86_64::*;
    use core::sync::atomic::{AtomicU8, Ordering};

    #[repr(transparent)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Vector<T, const N: usize>([T; N]);

    pub type ReadBlock<'a, T, const N: usize> = &'a [T; N];
    pub type WriteBlock<'a, T, const N: usize> = &'a mut [T; N];

    pub trait VectorLanes {}
    impl VectorLanes for [u8; 16] {}
    impl VectorLanes for [i16; 8] {}
    impl VectorLanes for [i32; 4] {}

    impl<T, const N: usize> Vector<T, N>
    where
        [T; N]: VectorLanes,
    {
        #[inline]
        pub(super) fn from_array(lanes: [T; N]) -> Self {
            Self(lanes)
        }

        #[inline]
        pub(super) fn to_array(self) -> [T; N] {
            self.0
        }
    }

    // Linux x86-64 preserves XMM state. These features are independently
    // enumerated, so no SSE generation or vendor implies another feature.
    pub(super) const SSE3: u8 = 1 << 1;
    pub(super) const SSSE3: u8 = 1 << 2;
    pub(super) const SSE41: u8 = 1 << 3;
    pub(super) const SSE42: u8 = 1 << 4;
    pub(super) const SSE4A: u8 = 1 << 5;
    pub(super) const F16C: u8 = 1 << 6;
    const READY: u8 = 1 << 7;

    #[cold]
    fn detect() -> u8 {
        let mut result = READY;
        // CPUID and SSE2 are baseline facilities on x86-64.
        unsafe {
            if __cpuid(0).eax >= 1 {
                let ecx = __cpuid(1).ecx;
                for (bit, feature) in [(0, SSE3), (9, SSSE3), (19, SSE41), (20, SSE42)] {
                    if ecx & (1 << bit) != 0 {
                        result |= feature;
                    }
                }
                // F16C uses VEX encodings and requires OS-enabled XMM and YMM state.
                const AVX_F16C: u32 = (1 << 26) | (1 << 27) | (1 << 28) | (1 << 29);
                if ecx & AVX_F16C == AVX_F16C && _xgetbv(0) & 6 == 6 {
                    result |= F16C;
                }
            }
            if __cpuid(0x8000_0000).eax >= 0x8000_0001 && __cpuid(0x8000_0001).ecx & (1 << 6) != 0 {
                result |= SSE4A;
            }
        }
        result
    }

    static FEATURES: AtomicU8 = AtomicU8::new(0);

    #[inline]
    fn features() -> u8 {
        let current = FEATURES.load(Ordering::Acquire);
        if current & READY != 0 {
            current
        } else {
            initialize_features()
        }
    }

    #[cold]
    fn initialize_features() -> u8 {
        loop {
            let current = FEATURES.load(Ordering::Acquire);
            if current & READY != 0 {
                return current;
            }
            if current == 0
                && FEATURES
                    .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
                    .is_ok()
            {
                let current = detect();
                FEATURES.store(current, Ordering::Release);
                return current;
            }
            core::hint::spin_loop();
        }
    }

    #[inline]
    pub(super) fn cpu_supports(feature: u8) -> bool {
        features() & feature != 0
    }
}

pub use llmlang_simd::{ReadBlock, Vector, WriteBlock};
pub struct LlmlangAtomicComparison<T> {
    pub observed: T,
    pub success: bool,
}

fn llmlang_atomic_comparison<T>(result: Result<T, T>) -> LlmlangAtomicComparison<T> {
    match result {
        Ok(observed) => LlmlangAtomicComparison {
            observed,
            success: true,
        },
        Err(observed) => LlmlangAtomicComparison {
            observed,
            success: false,
        },
    }
}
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

}
use std::ffi::CString;

type LaunchArgs = Vec<Vec<u8>>;

mod allocation {
    pub struct Allocation<T> {
        initialized: Vec<T>,
        capacity: usize,
    }

    pub struct ByteAllocation(Allocation<u8>);

    pub(super) fn llmlang_allocate_values<T>(capacity: usize) -> Option<Allocation<T>> {
        let mut initialized = Vec::new();
        initialized.try_reserve_exact(capacity).ok()?;
        Some(Allocation { initialized, capacity })
    }

    pub(super) fn llmlang_allocate_values_or_abort<T>(capacity: usize) -> Allocation<T> {
        Allocation { initialized: Vec::with_capacity(capacity), capacity }
    }

    pub(super) fn llmlang_allocation_push<T>(owner: &mut Allocation<T>, value: T) -> Result<(), T> {
        if owner.initialized.len() == owner.capacity {
            return Err(value);
        }
        owner.initialized.push(value);
        Ok(())
    }

    pub(super) fn llmlang_allocation_pop<T>(owner: &mut Allocation<T>) -> Option<T> {
        owner.initialized.pop()
    }

    pub(super) fn llmlang_allocation_len<T>(owner: &Allocation<T>) -> usize {
        owner.initialized.len()
    }

    pub(super) fn llmlang_allocation_capacity<T>(owner: &Allocation<T>) -> usize {
        owner.capacity
    }

    pub(super) fn llmlang_allocation_prefix<T>(owner: &Allocation<T>) -> &[T] {
        &owner.initialized
    }

    pub(super) fn llmlang_allocation_into_values<T>(owner: Allocation<T>) -> Vec<T> {
        owner.initialized
    }

    pub(super) fn llmlang_allocation_into_utf8(
        owner: Allocation<u8>,
    ) -> Result<String, Allocation<u8>> {
        let Allocation { initialized, capacity } = owner;
        String::from_utf8(initialized).map_err(|error| Allocation {
            initialized: error.into_bytes(),
            capacity,
        })
    }

    pub(super) fn llmlang_allocation_reserve<T>(owner: &mut Allocation<T>, additional: usize) {
        owner.initialized.reserve(additional);
        owner.capacity = owner.initialized.capacity();
    }

    pub(super) fn llmlang_text_bytes(text: &str) -> &[u8] {
        text.as_bytes()
    }

    pub(super) fn llmlang_text_encode_scalar(value: char, bytes: &mut [u8; 4]) -> &str {
        value.encode_utf8(bytes)
    }

    pub(super) fn llmlang_text_take_bytes(text: &mut String) -> Allocation<u8> {
        let initialized = std::mem::take(text).into_bytes();
        let capacity = initialized.capacity();
        Allocation { initialized, capacity }
    }

    pub(super) fn llmlang_allocate_bytes(capacity: usize) -> Option<ByteAllocation> {
        let mut bytes = llmlang_allocate_values(capacity)?;
        bytes.initialized.resize(capacity, 0);
        Some(ByteAllocation(bytes))
    }

    pub(super) fn llmlang_allocation_bytes_mut(allocation: &mut ByteAllocation) -> &mut [u8] {
        &mut allocation.0.initialized
    }
}

pub use allocation::{Allocation, ByteAllocation};
use allocation::{
    llmlang_allocate_bytes, llmlang_allocate_values, llmlang_allocate_values_or_abort,
    llmlang_allocation_bytes_mut,
    llmlang_allocation_capacity, llmlang_allocation_into_utf8, llmlang_allocation_into_values,
    llmlang_allocation_len, llmlang_allocation_pop,
    llmlang_allocation_prefix, llmlang_allocation_push, llmlang_allocation_reserve,
    llmlang_text_bytes, llmlang_text_encode_scalar, llmlang_text_take_bytes,
};

fn llmlang_c_string_from_terminated(owner: Allocation<u8>) -> Result<CString, std::ffi::NulError> {
    let bytes = llmlang_allocation_into_values(owner);
    Ok(CString::from_vec_with_nul(bytes).expect("C-string buffer must have exactly one final NUL"))
}

fn llmlang_c_string_nul_error(owner: Allocation<u8>, position: usize) -> Result<CString, std::ffi::NulError> {
    let bytes = llmlang_allocation_into_values(owner);
    // NulError has private fields. Pass ownership of the original bytes to its
    // public constructor, then check the position established by package code.
    let error = CString::new(bytes).expect_err("C-string error buffer must contain a NUL");
    assert_eq!(error.nul_position(), position, "C-string error must identify the first NUL");
    Err(error)
}
# [deny (unsafe_op_in_unsafe_fn)] pub unsafe fn llmlang_source_150f84082ac629836961d53d2900a82342940926f1f6c5d0c3866aa5d1df36ea (a : u32 , b : u32 , enabled : u32 , callback : Option < unsafe extern "C" fn (u32) -> () > , slot : * mut u32) -> u32 { unsafe { let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , a ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; let value = if enabled == 0u32 { b } else { let wide = (a as i32 as i64) + (b as i32 as i64) ; if wide < - 2147483648i64 || wide > 2147483647i64 { return 1u32 ; } wide as u32 } ; let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , value ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; * slot = value ; 0u32 } } # [deny (unsafe_op_in_unsafe_fn)] pub unsafe fn llmlang_source_26e71d32572b65ef4457e70712a9eb128791695a137fe303a318811944f89cbd (a : u32 , b : u32 , enabled : u32 , callback : Option < unsafe extern "C" fn (u32) -> () > , slot : * mut u32) -> u32 { unsafe { let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , a ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; let value = if enabled == 0u32 { b } else { let wide = (a as i32 as i64) + (b as i32 as i64) ; if wide < - 2147483648i64 || wide > 2147483647i64 { * slot = 0u32 ; return 1u32 ; } wide as u32 } ; let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , value ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; * slot = value ; 0u32 } } # [deny (unsafe_op_in_unsafe_fn)] pub unsafe fn llmlang_source_5692c849cdfc86b007decbc870f461231044874e7f56524049c6e8937fb41b54 (a : u32 , b : u32 , enabled : u32 , callback : Option < unsafe extern "C" fn (u32) -> () > , slot : * mut u32) -> u32 { unsafe { let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , a ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; let value = if enabled == 0u32 { b } else { let wide = (a as i32 as i64) + (b as i32 as i64) ; wide as u32 } ; let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , value ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; * slot = value ; 0u32 } } # [deny (unsafe_op_in_unsafe_fn)] pub unsafe fn llmlang_source_a145e86f07672ed5c42ccc17c80bb70bac68df1dc3ac5cc59f82973593d2cf80 (a : u32 , b : u32 , enabled : u32 , callback : Option < unsafe extern "C" fn (u32) -> () > , slot : * mut u32) -> u32 { unsafe { let value = if enabled == 0u32 { b } else { let wide = (a as i32 as i64) + (b as i32 as i64) ; if wide < - 2147483648i64 || wide > 2147483647i64 { let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , a ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; return 1u32 ; } wide as u32 } ; let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , value ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , a ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; * slot = value ; 0u32 } } # [deny (unsafe_op_in_unsafe_fn)] pub unsafe fn llmlang_source_cfb65d0b870203f009323ffb7274f737b6b6650b0278b1441a928e1048f0d0eb (a : u32 , b : u32 , enabled : u32 , callback : Option < unsafe extern "C" fn (u32) -> () > , slot : * mut u32) -> u32 { unsafe { let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , a ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; let value = if enabled == 0u32 { b } else { let wide = (a as i32 as i64) + (b as i32 as i64) ; if wide < - 2147483648i64 || wide > 2147483647i64 { return 1u32 ; } wide as u32 } ; * slot = value ; let _ = { let (function , arg_0 ,) : (Option < unsafe extern "C" fn (_) -> _ > , _ ,) = (callback , value ,) ; function . map (| entry | unsafe { entry (arg_0) }) } ; 0u32 } }# [export_name = "llmlang_c_drop_overflow_guard"] pub unsafe extern "C" fn llmlang_c_adapter_0 (arg_0 : u32 , arg_1 : u32 , arg_2 : u32 , arg_3 : Option < unsafe extern "C" fn (u32) -> () > , arg_4 : * mut u32) -> u32 { unsafe { llmlang_source_5692c849cdfc86b007decbc870f461231044874e7f56524049c6e8937fb41b54 (arg_0 , arg_1 , arg_2 , arg_3 , arg_4) } }# [export_name = "llmlang_c_preserving"] pub unsafe extern "C" fn llmlang_c_adapter_1 (arg_0 : u32 , arg_1 : u32 , arg_2 : u32 , arg_3 : Option < unsafe extern "C" fn (u32) -> () > , arg_4 : * mut u32) -> u32 { unsafe { llmlang_source_150f84082ac629836961d53d2900a82342940926f1f6c5d0c3866aa5d1df36ea (arg_0 , arg_1 , arg_2 , arg_3 , arg_4) } }# [export_name = "llmlang_c_reverse_effects"] pub unsafe extern "C" fn llmlang_c_adapter_2 (arg_0 : u32 , arg_1 : u32 , arg_2 : u32 , arg_3 : Option < unsafe extern "C" fn (u32) -> () > , arg_4 : * mut u32) -> u32 { unsafe { llmlang_source_a145e86f07672ed5c42ccc17c80bb70bac68df1dc3ac5cc59f82973593d2cf80 (arg_0 , arg_1 , arg_2 , arg_3 , arg_4) } }# [export_name = "llmlang_c_store_before_final_callback"] pub unsafe extern "C" fn llmlang_c_adapter_3 (arg_0 : u32 , arg_1 : u32 , arg_2 : u32 , arg_3 : Option < unsafe extern "C" fn (u32) -> () > , arg_4 : * mut u32) -> u32 { unsafe { llmlang_source_cfb65d0b870203f009323ffb7274f737b6b6650b0278b1441a928e1048f0d0eb (arg_0 , arg_1 , arg_2 , arg_3 , arg_4) } }# [export_name = "llmlang_c_store_on_overflow"] pub unsafe extern "C" fn llmlang_c_adapter_4 (arg_0 : u32 , arg_1 : u32 , arg_2 : u32 , arg_3 : Option < unsafe extern "C" fn (u32) -> () > , arg_4 : * mut u32) -> u32 { unsafe { llmlang_source_26e71d32572b65ef4457e70712a9eb128791695a137fe303a318811944f89cbd (arg_0 , arg_1 , arg_2 , arg_3 , arg_4) } }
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

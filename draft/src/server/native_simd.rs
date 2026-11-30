// Included in SIMD-enabled Rust translation units. This module owns the x86 boundary.

mod llmlang_simd {
    use core::arch::x86_64::*;
    use core::sync::atomic::{AtomicU8, Ordering};

    #[repr(transparent)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Vector<T, const N: usize>([T; N]);

    pub type ReadBlock<'a, T, const N: usize> = &'a [T; N];
    pub type WriteBlock<'a, T, const N: usize> = &'a mut [T; N];

    type U8x16 = Vector<u8, 16>;
    type I16x8 = Vector<i16, 8>;
    type I32x4 = Vector<i32, 4>;

    // The three admitted vector shapes contain exactly 16 bytes. These conversions
    // copy their scalar values without borrowing caller storage or assuming XMM alignment.
    macro_rules! shape {
        ($scalar:ty, $lanes:expr, $splat:ident, $add:ident, $load:ident, $store:ident,
         $set:ident, $sum:ident) => {
            #[inline]
            pub fn $splat(value: $scalar) -> Vector<$scalar, $lanes> {
                Vector(unsafe { core::mem::transmute($set(value as _)) })
            }

            #[inline]
            pub fn $add(
                a: Vector<$scalar, $lanes>,
                b: Vector<$scalar, $lanes>,
            ) -> Vector<$scalar, $lanes> {
                Vector(unsafe {
                    core::mem::transmute($sum(core::mem::transmute(a.0), core::mem::transmute(b.0)))
                })
            }

            #[inline]
            pub fn $load(source: ReadBlock<'_, $scalar, $lanes>) -> Vector<$scalar, $lanes> {
                Vector(unsafe { core::mem::transmute(_mm_loadu_si128(source.as_ptr().cast())) })
            }

            #[inline]
            pub fn $store(
                destination: WriteBlock<'_, $scalar, $lanes>,
                value: Vector<$scalar, $lanes>,
            ) {
                unsafe {
                    _mm_storeu_si128(
                        destination.as_mut_ptr().cast(),
                        core::mem::transmute(value.0),
                    )
                };
            }
        };
    }

    shape!(
        u8,
        16,
        simd_splat_u8x16,
        simd_add_wrap_u8x16,
        simd_load_u8x16,
        simd_store_u8x16,
        _mm_set1_epi8,
        _mm_add_epi8
    );
    shape!(
        i16,
        8,
        simd_splat_i16x8,
        simd_add_wrap_i16x8,
        simd_load_i16x8,
        simd_store_i16x8,
        _mm_set1_epi16,
        _mm_add_epi16
    );
    shape!(
        i32,
        4,
        simd_splat_i32x4,
        simd_add_wrap_i32x4,
        simd_load_i32x4,
        simd_store_i32x4,
        _mm_set1_epi32,
        _mm_add_epi32
    );

    #[inline]
    pub fn simd_add_sat_u8x16(a: U8x16, b: U8x16) -> U8x16 {
        Vector(unsafe {
            core::mem::transmute(_mm_adds_epu8(
                core::mem::transmute(a.0),
                core::mem::transmute(b.0),
            ))
        })
    }

    #[inline]
    pub fn simd_add_sat_i16x8(a: I16x8, b: I16x8) -> I16x8 {
        Vector(unsafe {
            core::mem::transmute(_mm_adds_epi16(
                core::mem::transmute(a.0),
                core::mem::transmute(b.0),
            ))
        })
    }

    fn index(control: u8, lane: usize) -> usize {
        usize::from((control >> (lane * 2)) & 3)
    }

    #[inline]
    pub fn simd_shuffle_i32x4(value: I32x4, control: u8) -> I32x4 {
        Vector(core::array::from_fn(|i| value.0[index(control, i)]))
    }

    #[inline]
    pub fn simd_shuffle_i32x4_const<const CONTROL: i32>(value: I32x4) -> I32x4 {
        Vector(unsafe {
            core::mem::transmute(_mm_shuffle_epi32::<CONTROL>(core::mem::transmute(value.0)))
        })
    }

    #[inline]
    pub fn simd_shufps_bits_i32x4(a: I32x4, b: I32x4, control: u8) -> I32x4 {
        Vector(core::array::from_fn(
            |i| if i < 2 { a.0 } else { b.0 }[index(control, i)],
        ))
    }

    #[inline]
    pub fn simd_shufps_bits_i32x4_const<const CONTROL: i32>(a: I32x4, b: I32x4) -> I32x4 {
        Vector(unsafe {
            core::mem::transmute(_mm_shuffle_ps::<CONTROL>(
                core::mem::transmute(a.0),
                core::mem::transmute(b.0),
            ))
        })
    }

    // Linux x86-64 preserves XMM state. These features are independently
    // enumerated, so no SSE generation or vendor implies another feature.
    const SSE3: u8 = 1 << 1;
    const SSSE3: u8 = 1 << 2;
    const SSE41: u8 = 1 << 3;
    const SSE42: u8 = 1 << 4;
    const SSE4A: u8 = 1 << 5;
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
            }
            if __cpuid(0x8000_0000).eax >= 0x8000_0001 && __cpuid(0x8000_0001).ecx & (1 << 6) != 0 {
                result |= SSE4A;
            }
        }
        result
    }

    fn features() -> u8 {
        static FEATURES: AtomicU8 = AtomicU8::new(0);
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

    // I32x4 transports two binary64 bit patterns, with the low word first.
    // Mask exceptions, disable FTZ/DAZ, round to nearest-even, and restore MXCSR
    // in the same asm block. Neither path exposes host exception flags.
    macro_rules! packed_binary64_add {
        ($opcode:literal, $left:expr, $right:expr) => {{
            let mut left: __m128d = $left;
            let right: __m128d = $right;
            let mut saved = 0u32;
            let control = 0x1f80u32;
            unsafe {
                core::arch::asm!(
                    "stmxcsr [{saved}]",
                    "ldmxcsr [{control}]",
                    concat!($opcode, " {left}, {right}"),
                    "ldmxcsr [{saved}]",
                    left = inout(xmm_reg) left,
                    right = in(xmm_reg) right,
                    saved = in(reg) &mut saved,
                    control = in(reg) &control,
                    options(nostack, preserves_flags),
                );
            }
            left
        }};
    }

    #[target_feature(enable = "sse3")]
    unsafe fn haddpd_native(a: __m128d, b: __m128d) -> __m128d {
        packed_binary64_add!("haddpd", a, b)
    }

    #[inline]
    pub fn simd_haddpd_bits_i32x4(a: I32x4, b: I32x4) -> I32x4 {
        haddpd(a, b, features())
    }

    fn haddpd(a: I32x4, b: I32x4, features: u8) -> I32x4 {
        let (a, b): (__m128d, __m128d) =
            unsafe { (core::mem::transmute(a.0), core::mem::transmute(b.0)) };
        let result = if features & SSE3 != 0 {
            unsafe { haddpd_native(a, b) }
        } else {
            let (low, high) = unsafe { (_mm_unpacklo_pd(a, b), _mm_unpackhi_pd(a, b)) };
            packed_binary64_add!("addpd", low, high)
        };
        let bits: [u64; 2] = unsafe { core::mem::transmute(result) };
        let bits = bits.map(|word| {
            if word & 0x7fff_ffff_ffff_ffff > 0x7ff0_0000_0000_0000 {
                0x7ff8_0000_0000_0000
            } else {
                word
            }
        });
        Vector(unsafe { core::mem::transmute(bits) })
    }

    #[target_feature(enable = "ssse3")]
    unsafe fn pshufb_native(value: U8x16, control: U8x16) -> U8x16 {
        Vector(unsafe {
            core::mem::transmute(_mm_shuffle_epi8(
                core::mem::transmute(value.0),
                core::mem::transmute(control.0),
            ))
        })
    }

    #[inline]
    pub fn simd_pshufb_u8x16(value: U8x16, control: U8x16) -> U8x16 {
        pshufb(value, control, features())
    }

    fn pshufb(value: U8x16, control: U8x16, features: u8) -> U8x16 {
        if features & SSSE3 != 0 {
            unsafe { pshufb_native(value, control) }
        } else {
            Vector(control.0.map(|selector| {
                if selector & 0x80 == 0 {
                    value.0[usize::from(selector & 15)]
                } else {
                    0
                }
            }))
        }
    }

    #[target_feature(enable = "sse4.1")]
    unsafe fn pmulld_native(a: I32x4, b: I32x4) -> I32x4 {
        Vector(unsafe {
            core::mem::transmute(_mm_mullo_epi32(
                core::mem::transmute(a.0),
                core::mem::transmute(b.0),
            ))
        })
    }

    #[inline]
    pub fn simd_mul_wrap_i32x4(a: I32x4, b: I32x4) -> I32x4 {
        pmulld(a, b, features())
    }

    fn pmulld(a: I32x4, b: I32x4, features: u8) -> I32x4 {
        if features & SSE41 != 0 {
            unsafe { pmulld_native(a, b) }
        } else {
            Vector(core::array::from_fn(|i| a.0[i].wrapping_mul(b.0[i])))
        }
    }

    #[target_feature(enable = "sse4.2")]
    unsafe fn crc32c_native(accumulator: u32, word: u32) -> u32 {
        _mm_crc32_u32(accumulator, word)
    }

    #[inline]
    pub fn simd_crc32c_u32(accumulator: u32, word: u32) -> u32 {
        crc32c(accumulator, word, features())
    }

    fn crc32c(accumulator: u32, word: u32, features: u8) -> u32 {
        if features & SSE42 != 0 {
            unsafe { crc32c_native(accumulator, word) }
        } else {
            let mut crc = accumulator ^ word;
            for _ in 0..32 {
                crc = (crc >> 1) ^ (0x82f6_3b78 & 0u32.wrapping_sub(crc & 1));
            }
            crc
        }
    }

    #[inline(never)]
    unsafe fn extrq_native(word: u64, index: u8, width: u8) -> u64 {
        let mut operand: __m128i = unsafe { core::mem::transmute([word, 0u64]) };
        let control: __m128i = unsafe {
            core::mem::transmute([u64::from(width & 63) | (u64::from(index) << 8), 0u64])
        };
        unsafe {
            core::arch::asm!(
                "extrq {operand}, {control}",
                operand = inout(xmm_reg) operand,
                control = in(xmm_reg) control,
                options(nomem, nostack, preserves_flags),
            );
        }
        let words: [u64; 2] = unsafe { core::mem::transmute(operand) };
        words[0]
    }

    #[inline]
    pub fn simd_extrq_u64(word: u64, index: u8, length: u8) -> u64 {
        extrq(word, index, length, features())
    }

    fn extrq(word: u64, index: u8, length: u8, features: u8) -> u64 {
        let index = index & 63;
        let length = length & 63;
        let width = if length == 0 { 64 } else { length }.min(64 - index);
        if features & SSE4A != 0 {
            unsafe { extrq_native(word, index, width) }
        } else {
            (word >> index) & (u64::MAX >> (64 - width))
        }
    }
}

pub use llmlang_simd::{ReadBlock, Vector, WriteBlock};

    pub(super) fn verify() {
        for x in 0..=u8::MAX {
            for y in 0..=u8::MAX {
                let a = Vector(core::array::from_fn(|i| x.wrapping_add(i as u8)));
                let b = Vector(core::array::from_fn(|i| y.wrapping_sub(3 * i as u8)));
                let sum: [u16; 16] = core::array::from_fn(|i| u16::from(a.0[i]) + u16::from(b.0[i]));
                assert_eq!(simd_add_wrap_u8x16(a, b).0, sum.map(|value| value as u8));
                assert_eq!(simd_add_sat_u8x16(a, b).0, sum.map(|value| value.min(255) as u8));
            }
        }
        for x in [i16::MIN, -32767, -1, 0, 1, 32766, i16::MAX] {
            for y in [i16::MIN, -32767, -1, 0, 1, 32766, i16::MAX] {
                let sum = i32::from(x) + i32::from(y);
                let a = simd_splat_i16x8(x);
                let b = simd_splat_i16x8(y);
                assert_eq!(simd_add_wrap_i16x8(a, b).0, [sum as i16; 8]);
                assert_eq!(simd_add_sat_i16x8(a, b).0, [sum.clamp(-32768, 32767) as i16; 8]);
            }
        }

        let a = Vector([i32::MIN, i32::MAX, 0x33333333, -1]);
        let b = Vector([1, -1, 3, 42]);
        assert_eq!(simd_add_wrap_i32x4(a, b).0, core::array::from_fn(|i| {
            (i64::from(a.0[i]) + i64::from(b.0[i])) as i32
        }));
        for control in 0..=u8::MAX {
            let lane = |i| usize::from((control / 4u8.pow(i as u32)) % 4);
            assert_eq!(simd_shuffle_i32x4(a, control).0, core::array::from_fn(|i| a.0[lane(i)]));
            assert_eq!(simd_shufps_bits_i32x4(a, b, control).0, [
                a.0[lane(0)], a.0[lane(1)], b.0[lane(2)], b.0[lane(3)],
            ]);
        }
        assert_eq!(simd_shuffle_i32x4_const::<0x1b>(a).0, [a.0[3], a.0[2], a.0[1], a.0[0]]);
        assert_eq!(simd_shufps_bits_i32x4_const::<0x1b>(a, b).0, [a.0[3], a.0[2], b.0[1], b.0[0]]);

        let actual = features();
        if let Ok(expected) = std::env::var("LLMLANG_TEST_SSE_FEATURES") {
            assert_eq!(actual & !READY, expected.parse::<u8>().unwrap());
        }
        for selected in [0, actual] {
            let product = core::array::from_fn(|i| (i64::from(a.0[i]) * i64::from(b.0[i])) as i32);
            assert_eq!(pmulld(a, b, selected).0, product);
            assert_eq!(crc32c(0, 0x12345678, selected), 0xfa745634);
            assert_eq!(!crc32c(!0, u32::from_le_bytes(*b"1234"), selected), 0xf63af4ee);
            let source = Vector(core::array::from_fn(|i| i as u8 + 10));
            for mask in 0..=u8::MAX {
                let control = Vector(core::array::from_fn(|i| mask.wrapping_add(i as u8 * 7)));
                let expected = control.0.map(|byte| if byte >= 128 { 0 } else { 10 + byte % 16 });
                assert_eq!(pshufb(source, control, selected).0, expected);
            }
            for index in 0..64 {
                for width in 0..64 {
                    let word = 0x7654_32ff_1200_ffea;
                    let wanted = if width == 0 { 64 } else { width };
                    let mut expected = 0;
                    for bit in 0..wanted.min(64 - index) {
                        expected |= ((word >> (index + bit)) & 1) << bit;
                    }
                    assert_eq!(extrq(word, index, width, selected), expected);
                }
            }
            let transport = |words: [u64; 2]| Vector(core::array::from_fn(|i| {
                (words[i / 2] >> ((i % 2) * 32)) as i32
            }));
            for (x, y, expected) in [
                ([1.0f64.to_bits(), 2.0f64.to_bits()], [3.0f64.to_bits(), 4.0f64.to_bits()],
                 [3.0f64.to_bits(), 7.0f64.to_bits()]),
                ([(-0.0f64).to_bits(); 2], [1, 1], [(-0.0f64).to_bits(), 2]),
                ([f64::INFINITY.to_bits(), f64::NEG_INFINITY.to_bits()], [0xfff0_0000_0000_0001, 0],
                 [0x7ff8_0000_0000_0000; 2]),
            ] {
                assert_eq!(haddpd(transport(x), transport(y), selected), transport(expected));
            }
            let mut original = 0u32;
            let mut observed = 0u32;
            // Host context with FTZ/DAZ, downward rounding and a sticky flag.
            let host = 0xbfc1u32;
            unsafe {
                core::arch::asm!("stmxcsr [{}]", in(reg) &mut original);
                core::arch::asm!("ldmxcsr [{}]", in(reg) &host);
            }
            let sum = haddpd(transport([1, 1]), transport([1, 1]), selected);
            unsafe {
                core::arch::asm!("stmxcsr [{}]", in(reg) &mut observed);
                core::arch::asm!("ldmxcsr [{}]", in(reg) &original);
            }
            assert_eq!(observed, host);
            assert_eq!(sum, transport([2, 2]));
        }
        verify_blocks();
        println!("SIMD results verified with optional CPU flags {:#04x}", actual & !READY);
    }

    fn simd_buffer(source: &[u8], output: &mut [u8]) {
        assert_eq!(source.len(), output.len());
        let full = source.len() / 16 * 16;
        let increment = simd_splat_u8x16(10);
        for (input, destination) in source[..full].chunks_exact(16).zip(output[..full].chunks_exact_mut(16)) {
            let input = simd_load_u8x16(input.try_into().unwrap());
            simd_store_u8x16(destination.try_into().unwrap(), simd_add_sat_u8x16(input, increment));
        }
        for (input, destination) in source[full..].iter().zip(&mut output[full..]) {
            *destination = input.saturating_add(10);
        }
    }

    fn verify_blocks() {
        for offset in 0..16 {
            for length in [0, 1, 15, 16, 17, 114] {
                let source = [250u8; 160];
                let mut output = [77u8; 160];
                simd_buffer(&source[offset..offset + length], &mut output[offset..offset + length]);
                assert!(output[..offset].iter().all(|byte| *byte == 77));
                assert!(output[offset..offset + length].iter().all(|byte| *byte == 255));
                assert!(output[offset + length..].iter().all(|byte| *byte == 77));
            }
        }
        for offset in 0..8 {
            let source = [i16::MIN; 16];
            let mut destination = [10i16; 16];
            simd_store_i16x8((&mut destination[offset..offset+8]).try_into().unwrap(),
                             simd_load_i16x8(source[offset..offset+8].try_into().unwrap()));
            assert!(destination[offset..offset+8].iter().all(|&lane| lane == i16::MIN));
        }
        for offset in 0..4 {
            let source = [i32::MAX; 8];
            let mut destination = [0i32; 8];
            simd_store_i32x4((&mut destination[offset..offset+4]).try_into().unwrap(),
                             simd_load_i32x4(source[offset..offset+4].try_into().unwrap()));
            assert!(destination[offset..offset+4].iter().all(|&lane| lane == i32::MAX));
        }
        guard_pages();
    }

    fn guard_pages() {
        use core::ffi::c_void;
        unsafe extern "C" {
            fn getpagesize() -> i32;
            fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, offset: isize) -> *mut c_void;
            fn mprotect(addr: *mut c_void, len: usize, prot: i32) -> i32;
            fn munmap(addr: *mut c_void, len: usize) -> i32;
        }
        unsafe {
            let size = getpagesize() as usize;
            let page = mmap(core::ptr::null_mut(), size * 3, 0, 0x22, -1, 0).cast::<u8>();
            assert_ne!(page as usize, usize::MAX);
            let writable = page.add(size);
            assert_eq!(mprotect(writable.cast(), size, 3), 0);
            for start in [writable, writable.add(size - 16)] {
                let block = &mut *start.cast::<[u8; 16]>();
                simd_store_u8x16(block, simd_splat_u8x16(250));
                let input = simd_load_u8x16(block);
                simd_store_u8x16(block, simd_add_sat_u8x16(input, simd_splat_u8x16(10)));
                assert_eq!(*block, [255; 16]);
            }
            assert_eq!(munmap(page.cast(), size * 3), 0);
        }
    }

    pub(super) fn benchmark() {
        use std::{hint::black_box, time::Instant};
        fn scalar(input: &[u8], output: &mut [u8]) {
            for (a, b) in input.iter().zip(output) {
                *b = a.saturating_add(10);
            }
        }
        #[repr(align(16))]
        struct Buffer([u8; 4113]);
        let source = Buffer([243; 4113]);
        let mut output = Buffer([0; 4113]);
        for length in [15, 17, 127, 4096] {
            for offset in [0, 1] {
                for (name, kernel) in [("simd", simd_buffer as fn(&[u8], &mut [u8])), ("scalar", scalar)] {
                    let mut samples = [0f64; 5];
                    for sample in &mut samples {
                        let start = Instant::now();
                        for _ in 0..10_000 {
                            kernel(black_box(&source.0[offset..offset+length]),
                                   black_box(&mut output.0[offset..offset+length]));
                        }
                        *sample = start.elapsed().as_nanos() as f64 / 10_000.0;
                    }
                    samples.sort_by(f64::total_cmp);
                    println!("{name},{length},{offset},{:.1},{:.1},{:.1}", samples[0], samples[2], samples[4]);
                }
            }
        }
    }

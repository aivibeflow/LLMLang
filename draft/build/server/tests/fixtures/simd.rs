    pub(super) fn verify() {
        let actual = features();
        if let Ok(expected) = std::env::var("LLMLANG_TEST_SSE_FEATURES") {
            assert_eq!(actual & !READY, expected.parse::<u8>().unwrap());
        }
        verify_blocks();
        println!("SIMD results verified with optional CPU flags {:#04x}", actual & !READY);
    }

    #[inline]
    fn reference_paddusb(a: Vector<u8, 16>, b: Vector<u8, 16>) -> Vector<u8, 16> {
        Vector(unsafe {
            core::mem::transmute(_mm_adds_epu8(
                core::mem::transmute(a.0), core::mem::transmute(b.0),
            ))
        })
    }

    fn simd_buffer(source: &[u8], output: &mut [u8]) {
        assert_eq!(source.len(), output.len());
        let full = source.len() / 16 * 16;
        let increment = Vector::from_array([10u8; 16]);
        for (input, destination) in source[..full].chunks_exact(16).zip(output[..full].chunks_exact_mut(16)) {
            let input = Vector::from_array(*<&[u8; 16]>::try_from(input).unwrap());
            destination.copy_from_slice(&reference_paddusb(input, increment).to_array());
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
            let block = Vector::from_array(*<&[i16; 8]>::try_from(&source[offset..offset+8]).unwrap());
            destination[offset..offset+8].copy_from_slice(&block.to_array());
            assert!(destination[offset..offset+8].iter().all(|&lane| lane == i16::MIN));
        }
        for offset in 0..4 {
            let source = [i32::MAX; 8];
            let mut destination = [0i32; 8];
            let block = Vector::from_array(*<&[i32; 4]>::try_from(&source[offset..offset+4]).unwrap());
            destination[offset..offset+4].copy_from_slice(&block.to_array());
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
                *block = [250; 16];
                let input = Vector::from_array(*block);
                *block = reference_paddusb(input, Vector::from_array([10u8; 16])).to_array();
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

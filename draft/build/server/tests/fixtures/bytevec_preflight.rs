// Test-only composition over MCP-built exports. No public error conventions.
use llmlang_native::{
    __append_symbol as append, __convert_symbol as convert, __descriptor_symbol as descriptor,
    __fits_symbol as fits, __material_symbol as material, __measure_symbol as measure,
    __reserve_symbol as reserve, __word_symbol as word,
};

#[derive(Debug, PartialEq)]
enum Refusal {
    Malformed,
    Overflow,
    Short,
    Denied(u8),
}

fn decode(bytes: &[u8]) -> u32 {
    word(bytes[0], bytes[1], bytes[2], bytes[3]).unwrap()
}

// References keep the same immutable descriptors and byte ranges alive across
// both passes. The fixed table is test stack storage, not an LLMLang ABI.
fn frame(
    record: &[u8],
    fields: &[u8],
    count: u8,
    used: u64,
    capacity: u64,
    error: u8,
) -> Result<Vec<u8>, Refusal> {
    let mut plan = [(&[][..], &[][..]); 255];
    let mut total = 0;
    for i in 0..count {
        if !descriptor(i, fields.len() as u64).unwrap() {
            return Err(Refusal::Malformed);
        }
        let base = usize::from(i) * 8;
        let header = &fields[base + 4..base + 8];
        let start = decode(&fields[base..base + 4]);
        let length = decode(header);
        total = measure(total, start, length, record.len() as u64).unwrap();
        if total == 0 {
            return Err(Refusal::Malformed);
        }
        let offset = start as usize;
        plan[usize::from(i)] = (header, &record[offset..offset + length as usize]);
    }
    if !fits(used, total, capacity).unwrap() {
        return Err(Refusal::Short);
    }
    let mut scratch = reserve(total, error).unwrap().map_err(Refusal::Denied)?;
    for &(header, payload) in &plan[..usize::from(count)] {
        assert!(append(&mut scratch, header).unwrap());
        assert!(append(&mut scratch, payload).unwrap());
    }
    let staged = convert(scratch).unwrap();
    assert_eq!(staged.len() as u64, total);
    Ok(staged)
}

fn compare(
    content: &[u8],
    domain: &[u8],
    expected: &[u8],
    error: u8,
    predicate: impl FnOnce(&[u8], &[u8]) -> bool,
) -> Result<bool, Refusal> {
    if expected.len() != 64 {
        return Ok(false);
    }
    let size = material(content.len() as u64, domain.len() as u64).unwrap();
    if size == 0 {
        return Err(Refusal::Overflow);
    }
    let mut scratch = reserve(size, error).unwrap().map_err(Refusal::Denied)?;
    for span in [
        __HEADER.as_slice(),
        content,
        __KEY.as_slice(),
        domain,
        __END.as_slice(),
    ] {
        assert!(append(&mut scratch, span).unwrap());
    }
    let ready = convert(scratch).unwrap();
    assert_eq!(ready.len() as u64, size);
    Ok(predicate(expected, &ready))
}

fn observe<T>(mode: usize, expected: (usize, usize, usize), action: impl FnOnce() -> T) -> T {
    MODE.store(mode, Relaxed);
    let result = action();
    MODE.store(0, Relaxed);
    let actual = (
        ALLOCATIONS.swap(0, Relaxed),
        DENIED.swap(0, Relaxed),
        RELEASES.swap(0, Relaxed),
    );
    assert_eq!(actual, expected);
    result
}

fn main() {
    const NONE: (usize, usize, usize) = (0, 0, 0);
    const OWNED: (usize, usize, usize) = (1, 0, 1);
    const REFUSED: (usize, usize, usize) = (1, 1, 0);
    // Arithmetic success, target layout admissibility and grant are different.
    assert_eq!(material(u64::MAX - 44, 0).unwrap(), u64::MAX);
    assert_eq!(material(u64::MAX - 43, 0).unwrap(), 0);
    assert_eq!(material(1, u64::MAX - 44).unwrap(), 0);
    assert_eq!(measure(u64::MAX - 5, 0, 1, 1).unwrap(), u64::MAX);
    assert_eq!(measure(u64::MAX - 4, 0, 1, 1).unwrap(), 0);
    assert!(!fits(u64::MAX, 1, u64::MAX).unwrap());
    assert!(!fits(1, 0, 0).unwrap());
    let layout_limit = isize::MAX as u64;
    assert_eq!(material(layout_limit - 43, 0).unwrap(), layout_limit + 1);
    observe(2, NONE, || {
        assert!(matches!(reserve(layout_limit + 1, ERROR), Ok(Err(ERROR))));
    });
    for byte in 0..=255u8 {
        for shift in 0..4 {
            let mut input = [0; 4];
            input[shift] = byte;
            assert_eq!(decode(&input), u32::from_le_bytes(input));
        }
        let high = (u64::from(byte) + 1) * 8;
        assert!(descriptor(byte, high).unwrap());
        assert!(!descriptor(byte, high - 1).unwrap());
    }
    let record = b"abc";
    let fields = [
        1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0,
    ];
    let prefix = b"pre";
    let expected = b"\x02\0\0\0bc\x03\0\0\0abc\x00\0\0\0";
    let capacity = (prefix.len() + expected.len()) as u64;
    let mut bad = fields;
    bad[20] = 1;
    for (input, count, cap, refusal) in [
        (&bad[..], 3, capacity, Refusal::Malformed),
        (&fields[..23], 3, capacity, Refusal::Malformed),
        (&[255; 8][..], 1, capacity, Refusal::Malformed),
        (&fields[..], 3, capacity - 1, Refusal::Short),
    ] {
        observe(1, NONE, || {
            assert_eq!(frame(record, input, count, 3, cap, ERROR), Err(refusal))
        });
    }
    observe(2, NONE, || {
        assert_eq!(frame(record, &[], 0, 3, 3, 0), Ok(Vec::new()))
    });
    observe(2, OWNED, || {
        assert_eq!(
            frame(record, &fields, 3, 3, capacity, ERROR).unwrap(),
            expected
        )
    });
    let repeated = [0; 255 * 8];
    observe(2, OWNED, || {
        assert_eq!(
            frame(&[], &repeated, 255, 0, 1020, ERROR).unwrap(),
            [0; 1020]
        )
    });

    // No scratch is requested until every descriptor is present and valid.
    observe(1, NONE, || {
        for end in 0..repeated.len() {
            assert_eq!(
                frame(&[], &repeated[..end], 255, 0, 1020, ERROR),
                Err(Refusal::Malformed)
            );
        }
        for field in 0..255 {
            let mut malformed = repeated;
            malformed[field * 8 + 4] = 1;
            assert_eq!(
                frame(&[], &malformed, 255, 0, 1020, ERROR),
                Err(Refusal::Malformed)
            );
        }
    });
    let data = [42u8; PAIR_BOUND - 4];
    let mut descriptor = [0; 8];
    descriptor[4..].copy_from_slice(&(data.len() as u32).to_le_bytes());
    let room = 3 + PAIR_BOUND as u64;
    let mut destination = reserve(room, ERROR).unwrap().ok().unwrap();
    assert!(append(&mut destination, prefix).unwrap());
    let mut cursor = 3u64;
    let mut commit = |fields: &[u8], error| {
        let staged = frame(&data, fields, 1, cursor, room, error)?;
        assert!(append(&mut destination, &staged).unwrap());
        cursor += staged.len() as u64;
        Ok(cursor)
    };
    observe(1, NONE, || {
        assert_eq!(commit(&descriptor[..7], 0), Err(Refusal::Malformed))
    });
    let mut too_long = descriptor;
    too_long[4..].copy_from_slice(&((data.len() + 1) as u32).to_le_bytes());
    observe(1, NONE, || {
        assert_eq!(commit(&too_long, 0), Err(Refusal::Malformed))
    });
    for error in [0, ERROR, 255] {
        observe(1, REFUSED, || {
            assert_eq!(commit(&descriptor, error), Err(Refusal::Denied(error)))
        });
    }
    observe(2, OWNED, || {
        assert_eq!(commit(&descriptor, ERROR), Ok(room))
    });
    assert_eq!(cursor, room);
    let actual = convert(destination).unwrap();
    assert_eq!(&actual[..3], prefix);
    assert_eq!(&actual[3..7], &descriptor[4..]);
    assert_eq!(&actual[7..], &data);
    observe(2, (0, 0, 1), || drop(actual));

    let mut short = reserve(room - 1, ERROR).unwrap().ok().unwrap();
    assert!(append(&mut short, prefix).unwrap());
    observe(1, NONE, || {
        assert_eq!(
            frame(&data, &descriptor, 1, 3, room - 1, ERROR),
            Err(Refusal::Short)
        );
        assert!(!append(&mut short, &[0; PAIR_BOUND]).unwrap());
    });
    assert_eq!(convert(short).unwrap(), prefix);

    let domain = b"llmlang-server-rule-v1";
    let body = &data[..PAIR_BOUND - 44 - domain.len()];
    let mut calls = 0;
    let mut check = |key: &[u8], bytes: &[u8]| {
        calls += 1;
        assert_eq!(bytes.len(), PAIR_BOUND);
        assert_eq!(&bytes[..34], __HEADER);
        assert_eq!(&bytes[34..34 + body.len()], body);
        assert_eq!(
            &bytes[34 + body.len()..],
            b",\"key\":\"llmlang-server-rule-v1\"}"
        );
        key == __MATCH
    };
    observe(1, NONE, || {
        assert_eq!(compare(body, domain, b"", 0, &mut check), Ok(false))
    });
    observe(1, REFUSED, || {
        assert_eq!(
            compare(body, domain, __MATCH, 0, &mut check),
            Err(Refusal::Denied(0))
        )
    });
    observe(2, OWNED, || {
        assert_eq!(compare(body, domain, &[b'0'; 64], 0, &mut check), Ok(false))
    });
    observe(2, OWNED, || {
        assert_eq!(compare(body, domain, __MATCH, 0, &mut check), Ok(true))
    });
    assert_eq!(calls, 2);
}

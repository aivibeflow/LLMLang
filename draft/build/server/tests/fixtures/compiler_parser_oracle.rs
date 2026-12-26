// Appended only to the eight digest-checked members in current_compiler_parser.py.
fn main() {
    let mut cases = 0;
    macro_rules! check {
        ($got:expr,$want:expr) => {{
            assert_eq!($got, Ok($want));
            cases += 1;
        }};
    }
    for count in [0u32, 1, 2, 255, 256, 65536, 1 << 24, u32::MAX] {
        let mut data = [0u8; 264];
        data[2..6].copy_from_slice(&count.to_le_bytes());
        for len in 0..=data.len() {
            for start in [0, 1, 2, 3, 264, u64::MAX] {
                let expected = data[..len]
                    .get(start as usize..)
                    .and_then(|s| {
                        let (size, rest) = s.split_at_checked(4)?;
                        let width = u32::from_le_bytes(size.try_into().unwrap()) as usize;
                        rest.get(..width).map(|_| start + 4 + width as u64)
                    })
                    .unwrap_or(len as u64 + 1);
                check!(owned_field_end(&data[..len], start), expected);
            }
        }
    }
    for a in 0..=255u8 {
        let op = if b"+-*".contains(&a) { a } else { 0 };
        check!(owned_operator(&[b' ', a], 0), op);
        let mut body = b"{return left+right;}".to_vec();
        body[12] = a;
        check!(owned_binary(&body), op);
        body.push(b'!');
        check!(owned_binary(&body), 0);
        for b in 0..=255u8 {
            let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
            let skipped = |c: u8| b" \t\n\r".contains(&c);
            let blocked = word(a) && (word(b) || !b.is_ascii());
            check!(
                owned_scan(&[a, b], 0, &[a]),
                if skipped(a) || blocked { 3 } else { 1 }
            );
        }
    }
    check!(owned_scan(b" \r\t\n", 0, b""), 4);
    check!(owned_scan(b"ab", u64::MAX, b""), 3);
    let key = "a".repeat(64);
    let contract = "b".repeat(64);
    for n in [0, 63, 64, 65] {
        let token = format!(" \"{}\"", "a".repeat(n));
        check!(
            owned_quoted_pin(token.as_bytes(), 0, key.as_bytes()),
            if n == 64 { 67 } else { token.len() as u64 + 1 }
        );
    }
    // The missing-close case has the same arithmetic end as the
    // sentinel. It must return normally without attempting the read.
    let truncated = format!("\"{key}");
    check!(
        owned_quoted_pin(truncated.as_bytes(), 0, key.as_bytes()),
        66
    );
    let nonhex = format!("\"{}\"", "z".repeat(64));
    check!(owned_quoted_pin(nonhex.as_bytes(), 0, &[b'z'; 64]), 66);
    check!(owned_quoted_pin(nonhex.as_bytes(), 0, &[b'z'; 63]), 67);
    check!(owned_quoted_pin(nonhex.as_bytes(), 0, &[b'z'; 65]), 67);
    let mut untouched = [77; 4];
    check!(owned_read_decimal(b"0_i32", u64::MAX, &mut untouched), 6);
    assert_eq!(untouched, [77; 4]);
    check!(owned_operand_guard(b"", &mut untouched), false);
    assert_eq!(untouched, [1; 4]);
    for text in [
        "0",
        "1",
        "-1",
        "00",
        "01",
        "2147483647",
        "2147483648",
        "0000000000000000000",
        "256",
        "65535",
        "16909060",
        "18446744073709551616",
        "",
    ] {
        for suffix in ["_i32", "_i32;", " _i32", "_i32x", "_i32_", ""] {
            let input = format!("  {text}{suffix}");
            for width in 3..=5 {
                let mut out = vec![90; width];
                let good = text.parse::<i32>().ok().filter(|x| {
                    *x >= 0
                        && x.to_string() == text
                        && matches!(suffix, "_i32" | "_i32;")
                        && width == 4
                });
                check!(
                    owned_read_decimal(input.as_bytes(), 0, &mut out),
                    if good.is_some() {
                        text.len() as u64 + 6
                    } else {
                        input.len() as u64 + 1
                    }
                );
                assert_eq!(
                    out,
                    good.map(|x| x.to_be_bytes().to_vec())
                        .unwrap_or_else(|| vec![90; width])
                );
            }
        }
    }
    for mask in 0..16 {
        let bits = [mask & 1, (mask >> 1) & 1, (mask >> 2) & 1, (mask >> 3) & 1];
        let name = |b| if b == 0 { "length" } else { "capacity" };
        for (open, close, suffix) in [("", "", "_i32"), ("(", ")", "i32")] {
            let mut input = format!(
                "{{ if {open}{} < {}{close} {{return {}{suffix};}}return {}{suffix};}}",
                name(bits[0]),
                name(bits[1]),
                bits[2],
                bits[3]
            );
            for ok in [true, false] {
                let mut out = [99; 4];
                check!(owned_operand_guard(input.as_bytes(), &mut out), ok);
                assert_eq!(out, bits);
                input.push('!');
            }
        }
    }
    for (x, a) in ["left", "right"].into_iter().enumerate() {
        for (y, b) in ["left", "right"].into_iter().enumerate() {
            for op in ['+', '-', '*', '/'] {
                let text = format!(
                    "{{let delta=call(\"{key}\",\"{contract}\",{a},{b});return delta{op}1_i32;}}"
                );
                let mut out = [99; 3];
                check!(
                    owned_call_operands(
                        text.as_bytes(),
                        key.as_bytes(),
                        contract.as_bytes(),
                        &mut out
                    ),
                    op != '/'
                );
                assert_eq!(
                    out,
                    [x as u8, y as u8, if op == '/' { 0 } else { op as u8 }]
                );
                check!(
                    owned_call_operands(
                        text.as_bytes(),
                        contract.as_bytes(),
                        key.as_bytes(),
                        &mut out
                    ),
                    false
                );
                assert_eq!(out, [1, 1, 0]);
            }
        }
    }
    let mut short = [42; 2];
    check!(owned_operand_guard(b"", &mut short), false);
    check!(owned_call_operands(b"", b"", b"", &mut short), false);
    assert_eq!(short, [42; 2]);
    println!("{cases} parser comparisons passed");
}
